// Copyright 2025 Don MacAskill. Licensed under MIT or Apache-2.0 and Zlib.

//! This module provides the CRC-5 algorithm implementations.
//!
//! CRC-5 computation is performed by scaling 5-bit values to 32-bit space,
//! using the shared width32_ops module, and then scaling the result back to 5 bits.
//! For the reflected CRC-5/USB variant, no scaling is needed (state in low bits).
//! For forward variants, values are shifted left by 27 (32-5).

#![cfg(any(
    target_arch = "x86",
    target_arch = "x86_64",
    target_arch = "aarch64",
    all(target_arch = "wasm32", target_feature = "simd128")
))]

use crate::enums::Reflector;
use crate::structs::CrcState;
use crate::traits::{ArchOps, EnhancedCrcWidth};

crate::crc32::width32_ops::impl_scaled_width32!(crate::structs::Width5, 0x1fu32, 27);

/// Process inputs smaller than 16 bytes for CRC-5
#[inline(always)]
pub(crate) unsafe fn process_0_to_15<T: ArchOps, W: EnhancedCrcWidth>(
    data: &[u8],
    state: &mut CrcState<T::Vector>,
    reflector: &Reflector<T::Vector>,
    keys: &[u64; 23],
    ops: &T,
) -> W::Value
where
    T::Vector: Copy,
{
    crate::crc32::width32_ops::process_0_to_15::<T, W>(data, state, reflector, keys, ops)
}
