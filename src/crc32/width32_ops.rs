// Copyright 2025 Don MacAskill. Licensed under MIT or Apache-2.0.

//! Shared operations for CRC widths that operate in 32-bit space (CRC-16, CRC-32).
//!
//! CRC-16 computation scales 16-bit values to 32-bit space, uses these operations,
//! then scales results back to 16 bits. CRC-32 uses these operations directly.
//!
//! This module eliminates code duplication between the CRC-16 and CRC-32 implementations,
//! which share nearly identical SIMD operations for folding, Barrett reduction, and
//! small input processing.

#![cfg(any(
    crc_turbo_arch = "x86",
    crc_turbo_arch = "x86_64",
    crc_turbo_arch = "aarch64",
    all(target_arch = "wasm32", target_feature = "simd128")
))]

use crate::algorithm;
use crate::consts::CRC_CHUNK_SIZE;
use crate::crc32::consts::{PSHUFB_SHF_TABLE_FORWARD, PSHUFB_SHF_TABLE_REVERSE, SIMD_CONSTANTS};
use crate::enums::Reflector;
use crate::structs::CrcState;
use crate::traits::{ArchOps, EnhancedCrcWidth};

/// SIMD constants for reflected 32-bit-space CRC operations
pub const WIDTH32_CONSTANTS_REFLECTED: [[u64; 2]; 4] = [
    [0x08090a0b0c0d0e0f, 0x0001020304050607], // smask
    [0x8080808080808080, 0x8080808080808080], // mask1
    [0xFFFFFFFF00000000, 0xFFFFFFFFFFFFFFFF], // mask2 reverse
    [0x0000000000000000, 0x0000000000000000], // unused
];

/// SIMD constants for forward (non-reflected) 32-bit-space CRC operations
pub const WIDTH32_CONSTANTS_FORWARD: [[u64; 2]; 4] = [
    [0x08090a0b0c0d0e0f, 0x0001020304050607], // smask
    [0x8080808080808080, 0x8080808080808080], // mask1
    [0xffffffffffffffff, 0x00000000ffffffff], // mask2 forward
    [0x0000000000000000, 0x0000000000000000], // unused
];

/// Load SIMD constants for 32-bit-space CRC operations
#[inline(always)]
pub fn load_constants(reflected: bool) -> [[u64; 2]; 4] {
    if reflected {
        WIDTH32_CONSTANTS_REFLECTED
    } else {
        WIDTH32_CONSTANTS_FORWARD
    }
}

/// Fold 16 bytes for 32-bit-space CRC operations (used by CRC-16 and CRC-32)
#[inline(always)]
pub unsafe fn fold_16<T: ArchOps>(
    state: &mut CrcState<T::Vector>,
    coeff: T::Vector,
    data_to_xor: T::Vector,
    ops: &T,
) where
    T::Vector: Copy,
{
    let (h, l) = if state.reflected {
        (
            ops.carryless_mul_10(state.value, coeff),
            ops.carryless_mul_01(state.value, coeff),
        )
    } else {
        (
            ops.carryless_mul_00(state.value, coeff),
            ops.carryless_mul_11(state.value, coeff),
        )
    };
    state.value = ops.xor3_vectors(h, l, data_to_xor);
}

/// Fold to width for 32-bit-space CRC operations (used by CRC-16 and CRC-32)
#[inline(always)]
pub unsafe fn fold_width<T: ArchOps>(state: &mut CrcState<T::Vector>, high: u64, low: u64, ops: &T)
where
    T::Vector: Copy,
{
    let coeff_vector_low = ops.create_vector_from_u64_pair_non_reflected(0, low);
    let coeff_vector_high = ops.create_vector_from_u64_pair_non_reflected(high, 0);

    state.value = if state.reflected {
        ops.xor_vectors(
            ops.carryless_mul_00(state.value, coeff_vector_low),
            ops.shift_right_8(state.value),
        )
    } else {
        ops.xor_vectors(
            ops.carryless_mul_01(state.value, coeff_vector_low),
            ops.shift_left_8(state.value),
        )
    };

    let (clmul, masked) = if state.reflected {
        let mask2 = ops.load_aligned(&[0xFFFFFFFF00000000, 0xFFFFFFFFFFFFFFFF]);
        let masked = ops.and_vectors(state.value, mask2);
        let shifted = ops.shift_left_12(state.value);
        let clmul = ops.carryless_mul_11(shifted, coeff_vector_high);
        (clmul, masked)
    } else {
        let mask2 = ops.load_aligned(&[0xFFFFFFFFFFFFFFFF, 0x00000000FFFFFFFF]);
        let masked = ops.and_vectors(state.value, mask2);
        let shifted = ops.shift_right_12(state.value);
        let clmul = ops.carryless_mul_10(shifted, coeff_vector_high);
        (clmul, masked)
    };

    state.value = ops.xor_vectors(clmul, masked);
}

/// Barrett reduction for 32-bit-space CRC operations (used by CRC-16 and CRC-32)
///
/// Returns the raw u64 values from the vector; caller extracts appropriate bits:
/// - CRC-32: extracts 32 bits
/// - CRC-16: extracts 16 bits (after scaling back from 32-bit space)
#[inline(always)]
pub unsafe fn barrett_reduction<T: ArchOps>(
    state: &CrcState<T::Vector>,
    poly: u64,
    mu: u64,
    ops: &T,
) -> [u64; 2]
where
    T::Vector: Copy,
{
    let x = state.value;
    let mu_poly = ops.create_vector_from_u64_pair_non_reflected(poly, mu);

    if state.reflected {
        let clmul1 = ops.carryless_mul_00(x, mu_poly);
        let clmul2 = ops.carryless_mul_10(clmul1, mu_poly);
        let xorred = ops.xor_vectors(x, clmul2);
        ops.extract_u64s(xorred)
    } else {
        let clmul1 = ops.shift_left_4(ops.carryless_mul_01(x, mu_poly));
        let clmul2_shifted = ops.shift_left_4(ops.carryless_mul_11(clmul1, mu_poly));
        let final_xor = ops.xor_vectors(clmul2_shifted, x);
        ops.extract_u64s(final_xor)
    }
}

/// Create coefficient vector for 32-bit-space CRC operations (used by CRC-16 and CRC-32)
#[inline(always)]
pub unsafe fn create_coefficient<T: ArchOps>(high: u64, low: u64, ops: &T) -> T::Vector
where
    T::Vector: Copy,
{
    ops.create_vector_from_u64_pair_non_reflected(high, low)
}

/// Get shuffle table pointer for 32-bit-space CRC operations (used by CRC-16 and CRC-32)
#[inline(always)]
pub fn get_last_bytes_table_ptr(reflected: bool, remaining_len: usize) -> (*const u8, usize) {
    if reflected {
        let base_ptr = &PSHUFB_SHF_TABLE_REVERSE as *const _ as *const u8;
        (base_ptr, remaining_len)
    } else {
        let base_ptr = &PSHUFB_SHF_TABLE_FORWARD as *const _ as *const u8;
        (base_ptr, 16 - remaining_len)
    }
}

/// Perform final reduction for 32-bit-space CRC operations (used by CRC-16 and CRC-32)
///
/// Returns the raw u64 values; caller extracts appropriate bits.
#[inline(always)]
pub unsafe fn perform_final_reduction<T: ArchOps>(
    state: T::Vector,
    reflected: bool,
    keys: &[u64; 23],
    ops: &T,
) -> [u64; 2]
where
    T::Vector: Copy,
{
    // Three multiplies where the path below makes four: the high 64 bits are folded onto the
    // low by x^96 mod P(x), which leaves 96 bits, and those are reduced by a Barrett step whose
    // quotient is 64 bits wide (`keys[0]`, see `generate::barrett_quotient_96`). The Linux
    // kernel's CRC template and libdeflate end the same way. Key tables from before that
    // constant hold 0 in its slot and take the path below.
    if keys[0] != 0 {
        let fold = ops.create_vector_from_u64_pair_non_reflected(0, keys[5]);
        if reflected {
            // The 96 bits are the low 96; the result is the third 32-bit word.
            let folded =
                ops.xor_vectors(ops.carryless_mul_00(state, fold), ops.shift_right_8(state));
            let barrett = ops.create_vector_from_u64_pair_non_reflected(keys[8], keys[0]);
            let quotient = ops.carryless_mul_00(folded, barrett);
            let product = ops.carryless_mul_10(quotient, barrett);
            return ops.extract_u64s(ops.xor_vectors(folded, product));
        }
        // The 96 bits are the high 96, so the high 64 are the top of the dividend. Its quotient
        // is the high half of their product with the constant, plus themselves for the
        // constant's x^64 term; the result is the second 32-bit word.
        let folded = ops.xor_vectors(ops.carryless_mul_01(state, fold), ops.shift_left_8(state));
        let barrett = ops.create_vector_from_u64_pair_non_reflected(keys[0], keys[8]);
        let quotient = ops.xor_vectors(ops.carryless_mul_11(folded, barrett), folded);
        let product = ops.carryless_mul_01(quotient, barrett);
        return ops.extract_u64s(ops.xor_vectors(folded, ops.shift_left_4(product)));
    }

    let mut crc_state = CrcState {
        value: state,
        reflected,
    };

    // Fold 16 bytes into 8 bytes, then 8 bytes into 4 bytes
    fold_width(&mut crc_state, keys[6], keys[5], ops);

    // Perform Barrett reduction to finalize
    barrett_reduction(&crc_state, keys[8], keys[7], ops)
}

/// Process inputs smaller than 16 bytes for 32-bit-space CRC operations (used by CRC-16 and CRC-32)
#[inline(always)]
pub unsafe fn process_0_to_15<T: ArchOps, W: EnhancedCrcWidth>(
    data: &[u8],
    state: &mut CrcState<T::Vector>,
    reflector: &Reflector<T::Vector>,
    keys: &[u64; 23],
    ops: &T,
) -> W::Value
where
    T::Vector: Copy,
{
    let buffer = crate::algorithm::short_block(
        data,
        if state.reflected {
            CRC_CHUNK_SIZE - data.len()
        } else {
            0
        },
    );

    let len = data.len() as i32;
    let base = &PSHUFB_SHF_TABLE_REVERSE as *const _ as *const u8;

    let xmm7 = if state.reflected {
        let data = ops.load_bytes(buffer.as_ptr());
        let mask1 = ops.load_aligned(&SIMD_CONSTANTS[1]);

        let ptr = base.add(if len < 4 {
            8 + len as usize
        } else {
            len as usize
        });
        let mask = ops.load_bytes(ptr);
        let modified_mask = ops.xor_vectors(mask, mask1);
        let shuffled_crc = ops.shuffle_bytes(state.value, modified_mask);

        ops.xor_vectors(
            if len < 4 {
                ops.shift_right_8(data)
            } else {
                data
            },
            shuffled_crc,
        )
    } else {
        let data_arr = ops.load_bytes(buffer.as_ptr());
        let reflected_data = algorithm::reflect_bytes(reflector, data_arr, ops);
        let data_with_crc = ops.xor_vectors(reflected_data, state.value);

        if len < 4 {
            let result = match len {
                3 => ops.shift_right_5(data_with_crc),
                2 => ops.shift_right_6(data_with_crc),
                1 => ops.shift_right_7(data_with_crc),
                _ => data_with_crc,
            };

            return W::barrett_reduction(
                &CrcState {
                    value: result,
                    reflected: false,
                },
                keys[8],
                keys[7],
                ops,
            );
        }

        let base = &PSHUFB_SHF_TABLE_FORWARD as *const _ as *const u8;
        let ptr = base.add(16 - len as usize);
        let x0 = ops.load_bytes(ptr);
        let mask1 = ops.load_aligned(&SIMD_CONSTANTS[1]);
        let x0 = ops.xor_vectors(x0, mask1);

        if len < 8 {
            ops.shuffle_bytes(data_with_crc, x0)
        } else {
            let mut xmm7 = ops.load_bytes(buffer.as_ptr());
            if let Reflector::ForwardReflector { smask } = reflector {
                xmm7 = ops.shuffle_bytes(xmm7, *smask);
            }
            xmm7 = ops.xor_vectors(xmm7, state.value);
            let ptr = base.add(16 - len as usize);
            let x0 = ops.load_bytes(ptr);
            let xmm0 = ops.xor_vectors(x0, mask1);

            ops.shuffle_bytes(xmm7, xmm0)
        }
    };

    if len >= 4 {
        return W::perform_final_reduction(xmm7, state.reflected, keys, ops);
    }

    let final_state = CrcState {
        value: xmm7,
        reflected: state.reflected,
    };

    W::barrett_reduction(&final_state, keys[8], keys[7], ops)
}

/// Generate `EnhancedCrcWidth` for a sub-or-equal-32-bit width computed in
/// 32-bit space. Single source for the `Width5/8/16/31/32` impls that only
/// differ by mask/shift (`0x1f/27`, `0xff/24`, `0xffff/16`, `0x7fffffff/1`,
/// `u32::MAX/0`).
macro_rules! impl_scaled_width32 {
    ($Width:ty, $mask:expr, $shift:expr) => {
        impl $crate::traits::EnhancedCrcWidth for $Width {
            #[inline(always)]
            fn load_constants(reflected: bool) -> [[u64; 2]; 4] {
                $crate::crc32::width32_ops::load_constants(reflected)
            }

            #[inline(always)]
            unsafe fn create_state<T: $crate::traits::ArchOps>(
                value: Self::Value,
                reflected: bool,
                ops: &T,
            ) -> $crate::structs::CrcState<T::Vector>
            where
                T::Vector: Copy,
            {
                let v32 = (value as u32) & $mask;
                let vector = if reflected {
                    ops.create_vector_from_u32(v32, false)
                } else {
                    ops.create_vector_from_u32(v32 << $shift, true)
                };
                $crate::structs::CrcState {
                    value: vector,
                    reflected,
                }
            }

            #[inline(always)]
            unsafe fn extract_result<T: $crate::traits::ArchOps>(
                vector: T::Vector,
                reflected: bool,
                ops: &T,
            ) -> Self::Value
            where
                T::Vector: Copy,
            {
                let u64s = ops.extract_u64s(vector);
                if reflected {
                    ((u64s[0] as u32) & $mask) as Self::Value
                } else {
                    ((((u64s[1] >> 32) >> $shift) as u32) & $mask) as Self::Value
                }
            }

            #[inline(always)]
            unsafe fn fold_16<T: $crate::traits::ArchOps>(
                state: &mut $crate::structs::CrcState<T::Vector>,
                coeff: T::Vector,
                data_to_xor: T::Vector,
                ops: &T,
            ) where
                T::Vector: Copy,
            {
                $crate::crc32::width32_ops::fold_16(state, coeff, data_to_xor, ops)
            }

            #[inline(always)]
            unsafe fn fold_width<T: $crate::traits::ArchOps>(
                state: &mut $crate::structs::CrcState<T::Vector>,
                high: u64,
                low: u64,
                ops: &T,
            ) where
                T::Vector: Copy,
            {
                $crate::crc32::width32_ops::fold_width(state, high, low, ops)
            }

            #[inline(always)]
            unsafe fn barrett_reduction<T: $crate::traits::ArchOps>(
                state: &$crate::structs::CrcState<T::Vector>,
                poly: u64,
                mu: u64,
                ops: &T,
            ) -> Self::Value
            where
                T::Vector: Copy,
            {
                let u64s = $crate::crc32::width32_ops::barrett_reduction(state, poly, mu, ops);
                if state.reflected {
                    ((u64s[1] as u32) & $mask) as Self::Value
                } else {
                    ((((u64s[0] >> 32) >> $shift) as u32) & $mask) as Self::Value
                }
            }

            #[inline(always)]
            unsafe fn create_coefficient<T: $crate::traits::ArchOps>(
                high: u64,
                low: u64,
                _reflected: bool,
                ops: &T,
            ) -> T::Vector
            where
                T::Vector: Copy,
            {
                $crate::crc32::width32_ops::create_coefficient(high, low, ops)
            }

            #[inline(always)]
            unsafe fn perform_final_reduction<T: $crate::traits::ArchOps>(
                state: T::Vector,
                reflected: bool,
                keys: &[u64; 23],
                ops: &T,
            ) -> Self::Value
            where
                T::Vector: Copy,
            {
                let u64s = $crate::crc32::width32_ops::perform_final_reduction(
                    state, reflected, keys, ops,
                );
                if reflected {
                    ((u64s[1] as u32) & $mask) as Self::Value
                } else {
                    ((((u64s[0] >> 32) >> $shift) as u32) & $mask) as Self::Value
                }
            }

            #[inline(always)]
            fn get_last_bytes_table_ptr(
                reflected: bool,
                remaining_len: usize,
            ) -> (*const u8, usize) {
                $crate::crc32::width32_ops::get_last_bytes_table_ptr(reflected, remaining_len)
            }
        }
    };
}

pub(crate) use impl_scaled_width32;
