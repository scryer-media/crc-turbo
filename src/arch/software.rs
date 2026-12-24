// Copyright 2025 Don MacAskill. Licensed under MIT or Apache-2.0.

//! This module contains a software fallback for unsupported architectures.

#[cfg(not(feature = "generated-tables"))]
use crate::tables;
#[cfg(feature = "alloc")]
extern crate alloc;

#[cfg(any(test, target_family = "wasm"))]
use crate::arch::sparse;
#[cfg(all(target_family = "wasm", target_feature = "simd128"))]
use crate::arch::wide;
use crate::CrcAlgorithm;
use crate::CrcParams;

// ============================================================================
// Native Table Generation Functions
// ============================================================================

/// Computes a single CRC-16 value for table generation.
const fn crc16_single(poly: u16, reflect: bool, mut value: u16) -> u16 {
    if reflect {
        let mut i = 0;
        while i < 8 {
            value = (value >> 1) ^ ((value & 1) * poly);
            i += 1;
        }
    } else {
        value <<= 8;
        let mut i = 0;
        while i < 8 {
            value = (value << 1) ^ (((value >> 15) & 1) * poly);
            i += 1;
        }
    }
    value
}

/// Computes a single CRC-32 value for table generation.
const fn crc32_single(poly: u32, reflect: bool, mut value: u32) -> u32 {
    if reflect {
        let mut i = 0;
        while i < 8 {
            value = (value >> 1) ^ ((value & 1) * poly);
            i += 1;
        }
    } else {
        value <<= 24;
        let mut i = 0;
        while i < 8 {
            value = (value << 1) ^ (((value >> 31) & 1) * poly);
            i += 1;
        }
    }
    value
}

/// Computes a single CRC-64 value for table generation.
const fn crc64_single(poly: u64, reflect: bool, mut value: u64) -> u64 {
    if reflect {
        let mut i = 0;
        while i < 8 {
            value = (value >> 1) ^ ((value & 1) * poly);
            i += 1;
        }
    } else {
        value <<= 56;
        let mut i = 0;
        while i < 8 {
            value = (value << 1) ^ (((value >> 63) & 1) * poly);
            i += 1;
        }
    }
    value
}

/// Generates a 16-lane lookup table for CRC-16 calculations.
///
/// This function creates a table compatible with the `crc` crate's `Table<16>` format,
/// enabling processing of 16 bytes at a time for improved performance.
///
/// # Panics
///
/// If `width` is 0 or greater than 16, in every build profile, and at compile time when
/// evaluated in a constant.
pub const fn generate_table_u16(width: u8, poly: u16, reflect: bool) -> [[u16; 256]; 16] {
    assert!(
        width >= 1 && width <= 16,
        "generate_table_u16: width must be between 1 and 16"
    );
    let mut table = [[0u16; 256]; 16];
    fill_table_u16(&mut table, width, poly, reflect);
    table
}

/// Fills a 16-lane CRC-16 lookup table in place, so a heap table never passes through the
/// stack.
const fn fill_table_u16(table: &mut [[u16; 256]; 16], width: u8, poly: u16, reflect: bool) {
    let poly = if reflect {
        let poly = poly.reverse_bits();
        poly >> (16u8 - width)
    } else {
        poly << (16u8 - width)
    };

    // Generate first table (lane 0) directly
    let mut i = 0;
    while i < 256 {
        table[0][i] = crc16_single(poly, reflect, i as u16);
        i += 1;
    }

    // Generate subsequent lanes based on lane 0
    let mut i = 0;
    while i < 256 {
        let mut e = 1;
        while e < 16 {
            let one_lower = table[e - 1][i];
            if reflect {
                table[e][i] = (one_lower >> 8) ^ table[0][(one_lower & 0xFF) as usize];
            } else {
                table[e][i] = (one_lower << 8) ^ table[0][((one_lower >> 8) & 0xFF) as usize];
            }
            e += 1;
        }
        i += 1;
    }
}

/// A CRC-16 lookup table built on the heap.
#[cfg(feature = "alloc")]
fn boxed_table_u16(width: u8, poly: u16, reflect: bool) -> alloc::boxed::Box<[[u16; 256]; 16]> {
    let mut table: alloc::boxed::Box<[[u16; 256]; 16]> = alloc::vec![[0u16; 256]; 16]
        .into_boxed_slice()
        .try_into()
        .expect("sixteen lanes");
    fill_table_u16(&mut table, width, poly, reflect);
    table
}

/// Generates a 16-lane lookup table for CRC-32 calculations.
///
/// This function creates a table compatible with the `crc` crate's `Table<16>` format,
/// enabling processing of 16 bytes at a time for improved performance.
///
/// # Panics
///
/// If `width` is 0 or greater than 32, in every build profile, and at compile time when
/// evaluated in a constant.
pub const fn generate_table_u32(width: u8, poly: u32, reflect: bool) -> [[u32; 256]; 16] {
    assert!(
        width >= 1 && width <= 32,
        "generate_table_u32: width must be between 1 and 32"
    );
    let mut table = [[0u32; 256]; 16];
    fill_table_u32(&mut table, width, poly, reflect);
    table
}

/// Fills a 16-lane CRC-32 lookup table in place, so a heap table never passes through the
/// stack.
const fn fill_table_u32(table: &mut [[u32; 256]; 16], width: u8, poly: u32, reflect: bool) {
    let poly = if reflect {
        let poly = poly.reverse_bits();
        poly >> (32u8 - width)
    } else {
        poly << (32u8 - width)
    };

    // Generate first table (lane 0) directly
    let mut i = 0;
    while i < 256 {
        table[0][i] = crc32_single(poly, reflect, i as u32);
        i += 1;
    }

    // Generate subsequent lanes based on lane 0
    let mut i = 0;
    while i < 256 {
        let mut e = 1;
        while e < 16 {
            let one_lower = table[e - 1][i];
            if reflect {
                table[e][i] = (one_lower >> 8) ^ table[0][(one_lower & 0xFF) as usize];
            } else {
                table[e][i] = (one_lower << 8) ^ table[0][((one_lower >> 24) & 0xFF) as usize];
            }
            e += 1;
        }
        i += 1;
    }
}

/// A CRC-32 lookup table built on the heap.
#[cfg(feature = "alloc")]
fn boxed_table_u32(width: u8, poly: u32, reflect: bool) -> alloc::boxed::Box<[[u32; 256]; 16]> {
    let mut table: alloc::boxed::Box<[[u32; 256]; 16]> = alloc::vec![[0u32; 256]; 16]
        .into_boxed_slice()
        .try_into()
        .expect("sixteen lanes");
    fill_table_u32(&mut table, width, poly, reflect);
    table
}

/// Generates a 16-lane lookup table for CRC-64 calculations.
///
/// This function creates a table compatible with the `crc` crate's `Table<16>` format,
/// enabling processing of 16 bytes at a time for improved performance.
///
/// # Panics
///
/// If `width` is 0 or greater than 64, in every build profile, and at compile time when
/// evaluated in a constant.
pub const fn generate_table_u64(width: u8, poly: u64, reflect: bool) -> [[u64; 256]; 16] {
    assert!(
        width >= 1 && width <= 64,
        "generate_table_u64: width must be between 1 and 64"
    );
    let mut table = [[0u64; 256]; 16];
    fill_table_u64(&mut table, width, poly, reflect);
    table
}

/// Fills a 16-lane CRC-64 lookup table in place, so a heap table never passes through the
/// stack.
const fn fill_table_u64(table: &mut [[u64; 256]; 16], width: u8, poly: u64, reflect: bool) {
    let poly = if reflect {
        let poly = poly.reverse_bits();
        poly >> (64u8 - width)
    } else {
        poly << (64u8 - width)
    };

    // Generate first table (lane 0) directly
    let mut i = 0;
    while i < 256 {
        table[0][i] = crc64_single(poly, reflect, i as u64);
        i += 1;
    }

    // Generate subsequent lanes based on lane 0
    let mut i = 0;
    while i < 256 {
        let mut e = 1;
        while e < 16 {
            let one_lower = table[e - 1][i];
            if reflect {
                table[e][i] = (one_lower >> 8) ^ table[0][(one_lower & 0xFF) as usize];
            } else {
                table[e][i] = (one_lower << 8) ^ table[0][((one_lower >> 56) & 0xFF) as usize];
            }
            e += 1;
        }
        i += 1;
    }
}

/// A CRC-64 lookup table built on the heap.
#[cfg(feature = "alloc")]
fn boxed_table_u64(width: u8, poly: u64, reflect: bool) -> alloc::boxed::Box<[[u64; 256]; 16]> {
    let mut table: alloc::boxed::Box<[[u64; 256]; 16]> = alloc::vec![[0u64; 256]; 16]
        .into_boxed_slice()
        .try_into()
        .expect("sixteen lanes");
    fill_table_u64(&mut table, width, poly, reflect);
    table
}

// ============================================================================
// Caching for custom CRC algorithms
// ============================================================================

#[cfg(feature = "alloc")]
#[cfg(feature = "std")]
use std::collections::HashMap;
#[cfg(feature = "alloc")]
#[cfg(feature = "std")]
use std::sync::{Mutex, OnceLock};

#[cfg(feature = "alloc")]
#[cfg(all(not(feature = "std"), feature = "cache"))]
use hashbrown::HashMap;
#[cfg(feature = "alloc")]
#[cfg(all(not(feature = "std"), feature = "cache"))]
use spin::{Mutex, Once};

// Cache keys: the fields that determine a table, which are the polynomial and the bit order
// (each cache holds one width). `init`, `xorout` and `check` do not change the table and are not
// part of the key.
#[cfg(feature = "alloc")]
#[cfg(any(feature = "std", feature = "cache"))]
type Crc16Key = (u16, bool);
#[cfg(feature = "alloc")]
#[cfg(any(feature = "std", feature = "cache"))]
type Crc32Key = (u32, bool);
#[cfg(feature = "alloc")]
#[cfg(any(feature = "std", feature = "cache"))]
type Crc64Key = (u64, bool);

/// The most custom tables each width's cache holds: 64, which is at most 512 KiB of CRC-16,
/// 1 MiB of CRC-32 or 2 MiB of CRC-64 tables. Parameters beyond that get a table built for the
/// call and freed when it returns, so a program that varies its parameters without end does not
/// grow the cache without bound.
#[cfg(feature = "alloc")]
#[cfg(any(feature = "std", feature = "cache"))]
pub(crate) const MAX_CACHED_CUSTOM_TABLES: usize = 64;

// Cache value types for custom algorithms - stores the generated table
#[cfg(feature = "alloc")]
#[cfg(any(feature = "std", feature = "cache"))]
type Crc16CacheValue = &'static [[u16; 256]; 16];
#[cfg(feature = "alloc")]
#[cfg(any(feature = "std", feature = "cache"))]
type Crc32CacheValue = &'static [[u32; 256]; 16];
#[cfg(feature = "alloc")]
#[cfg(any(feature = "std", feature = "cache"))]
type Crc64CacheValue = &'static [[u64; 256]; 16];

// Global caches for custom algorithms (std version)
#[cfg(feature = "alloc")]
#[cfg(feature = "std")]
static CUSTOM_CRC16_CACHE: OnceLock<Mutex<HashMap<Crc16Key, Crc16CacheValue>>> = OnceLock::new();
#[cfg(feature = "alloc")]
#[cfg(feature = "std")]
static CUSTOM_CRC32_CACHE: OnceLock<Mutex<HashMap<Crc32Key, Crc32CacheValue>>> = OnceLock::new();
#[cfg(feature = "alloc")]
#[cfg(feature = "std")]
static CUSTOM_CRC64_CACHE: OnceLock<Mutex<HashMap<Crc64Key, Crc64CacheValue>>> = OnceLock::new();

// Global caches for custom algorithms (no_std + cache version)
#[cfg(feature = "alloc")]
#[cfg(all(not(feature = "std"), feature = "cache"))]
static CUSTOM_CRC16_CACHE: Once<Mutex<HashMap<Crc16Key, Crc16CacheValue>>> = Once::new();
#[cfg(feature = "alloc")]
#[cfg(all(not(feature = "std"), feature = "cache"))]
static CUSTOM_CRC32_CACHE: Once<Mutex<HashMap<Crc32Key, Crc32CacheValue>>> = Once::new();
#[cfg(feature = "alloc")]
#[cfg(all(not(feature = "std"), feature = "cache"))]
static CUSTOM_CRC64_CACHE: Once<Mutex<HashMap<Crc64Key, Crc64CacheValue>>> = Once::new();

// Cache key for the narrow widths computed in 32-bit space (CRC-5, CRC-8, CRC-31):
// the width, polynomial and bit order determine the table.
#[cfg(feature = "narrow-widths")]
#[cfg(feature = "alloc")]
#[cfg(any(feature = "std", feature = "cache"))]
type CrcScaledKey = (u8, u32, bool);
#[cfg(feature = "narrow-widths")]
#[cfg(feature = "alloc")]
#[cfg(any(feature = "std", feature = "cache"))]
type CrcScaledCacheValue = &'static [[u32; 256]; 16];

#[cfg(feature = "narrow-widths")]
#[cfg(feature = "alloc")]
#[cfg(feature = "std")]
static CUSTOM_SCALED_CACHE: OnceLock<Mutex<HashMap<CrcScaledKey, CrcScaledCacheValue>>> =
    OnceLock::new();
#[cfg(feature = "narrow-widths")]
#[cfg(feature = "alloc")]
#[cfg(all(not(feature = "std"), feature = "cache"))]
static CUSTOM_SCALED_CACHE: Once<Mutex<HashMap<CrcScaledKey, CrcScaledCacheValue>>> = Once::new();

// ============================================================================
// Main dispatch function
// ============================================================================

#[allow(unused)]
#[allow(deprecated)]
pub(crate) fn update(state: u64, data: &[u8], params: &CrcParams) -> u64 {
    match params.width {
        #[cfg(feature = "narrow-widths")]
        5 | 8 | 31 => update_scaled(state as u32, data, params) as u64,
        16 => update_crc16(state as u16, data, params) as u64,
        32 => update_crc32(state as u32, data, params) as u64,
        64 => update_crc64(state, data, params),
        _ => panic!("Unsupported CRC width: {}", params.width),
    }
}

#[cfg(feature = "narrow-widths")]
/// Update a width below 32 bits through a table computed in 32-bit space: reflected
/// registers live in the low bits, forward registers are shifted to the top before the
/// update and shifted back after it. On WebAssembly with `simd128` the reductions in 16-byte
/// vectors come first, on the register as it is.
#[inline(always)]
fn scaled_u32_update(
    state: u32,
    table: &[[u32; 256]; 16],
    refin: bool,
    data: &[u8],
    width: u8,
    kernels: Kernels,
) -> u32 {
    let mask = u32::MAX >> (32 - width);
    let shift = 32 - width;
    #[cfg(all(target_family = "wasm", target_feature = "simd128"))]
    let mut wide_tail = wide::Tail::new();
    #[cfg(all(target_family = "wasm", target_feature = "simd128"))]
    let (state, data) =
        match (kernels.wide).reduce((state & mask) as u64, width, refin, data, &mut wide_tail) {
            Some(left) => (0, left),
            None => (state, data),
        };
    let _ = kernels;
    let crc = if refin {
        state & mask
    } else {
        (state & mask) << shift
    };
    let crc = native_update_u32(crc, table, refin, data);
    if refin {
        crc & mask
    } else {
        (crc >> shift) & mask
    }
}

#[cfg(feature = "narrow-widths")]
/// The table update for CRC-5, CRC-8 and CRC-31.
fn update_scaled(state: u32, data: &[u8], params: &CrcParams) -> u32 {
    match builtin_table_u32(params.algorithm) {
        Some((table, refin)) => scaled_u32_update(
            state,
            table,
            refin,
            data,
            params.width,
            runtime_kernels(params.width, params, refin, data.len()),
        ),
        None => update_scaled_custom(state, data, params),
    }
}

#[cfg(feature = "narrow-widths")]
#[cfg(feature = "alloc")]
fn update_scaled_custom(state: u32, data: &[u8], params: &CrcParams) -> u32 {
    let width = params.width;
    let refin = params.refin;

    #[cfg(any(feature = "std", feature = "cache"))]
    let table: &'static [[u32; 256]; 16] = {
        let key: CrcScaledKey = (width, params.poly as u32, refin);

        #[cfg(feature = "std")]
        let cache_guard = CUSTOM_SCALED_CACHE
            .get_or_init(|| Mutex::new(HashMap::new()))
            .lock()
            .unwrap();
        #[cfg(all(not(feature = "std"), feature = "cache"))]
        let cache_guard = CUSTOM_SCALED_CACHE
            .call_once(|| Mutex::new(HashMap::new()))
            .lock();

        match cache_guard.get(&key) {
            Some(&table) => table,
            None => {
                drop(cache_guard);
                return update_scaled_custom_miss(state, data, params);
            }
        }
    };

    #[cfg(not(any(feature = "std", feature = "cache")))]
    let owned = boxed_table_u32(width, params.poly as u32, refin);
    #[cfg(not(any(feature = "std", feature = "cache")))]
    let table: &[[u32; 256]; 16] = &owned;

    scaled_u32_update(
        state,
        table,
        refin,
        data,
        width,
        runtime_kernels(width, params, refin, data.len()),
    )
}

#[cfg(feature = "narrow-widths")]
#[cfg(feature = "alloc")]
#[cfg(any(feature = "std", feature = "cache"))]
#[cold]
#[inline(never)]
fn update_scaled_custom_miss(state: u32, data: &[u8], params: &CrcParams) -> u32 {
    use alloc::boxed::Box;

    let width = params.width;
    let refin = params.refin;
    let key: CrcScaledKey = (width, params.poly as u32, refin);
    let kernels = runtime_kernels(width, params, refin, data.len());

    #[cfg(feature = "std")]
    let mut cache_guard = CUSTOM_SCALED_CACHE
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .unwrap();
    #[cfg(all(not(feature = "std"), feature = "cache"))]
    let mut cache_guard = CUSTOM_SCALED_CACHE
        .call_once(|| Mutex::new(HashMap::new()))
        .lock();

    if !cache_guard.contains_key(&key) && cache_guard.len() >= MAX_CACHED_CUSTOM_TABLES {
        drop(cache_guard);
        let owned = boxed_table_u32(width, params.poly as u32, refin);
        return scaled_u32_update(state, &owned, refin, data, width, kernels);
    }
    let table: &'static [[u32; 256]; 16] = cache_guard
        .entry(key)
        .or_insert_with(|| Box::leak(boxed_table_u32(width, params.poly as u32, refin)));
    drop(cache_guard);
    scaled_u32_update(state, table, refin, data, width, kernels)
}

#[cfg(feature = "narrow-widths")]
#[cfg(not(feature = "alloc"))]
#[inline(never)]
fn update_scaled_custom(state: u32, data: &[u8], params: &CrcParams) -> u32 {
    nibble_scaled_u32(state, params.width, params.poly as u32, params.refin, data)
}

/// The table path with, on WebAssembly, the sparse-multiple reductions in front of it for inputs
/// long enough: with `simd128` those in 16-byte vectors, then the one in 64-bit words on the input
/// or on what the first left of it. Built-in algorithms pass their kernels as a constant, so one
/// without a kernel compiles to the table loop alone.
macro_rules! table_update {
    ($name:ident, $native:ident, $t:ty, $width:literal) => {
        #[inline(always)]
        fn $name(
            state: $t,
            table: &[[$t; 256]; 16],
            refin: bool,
            data: &[u8],
            kernels: Kernels,
        ) -> $t {
            #[cfg(all(target_family = "wasm", target_feature = "simd128"))]
            let mut wide_tail = wide::Tail::new();
            #[cfg(all(target_family = "wasm", target_feature = "simd128"))]
            let (state, data) =
                match (kernels.wide).reduce(state as u64, $width, refin, data, &mut wide_tail) {
                    Some(left) => (0, left),
                    None => (state, data),
                };
            #[cfg(target_family = "wasm")]
            if let Some(kernel) = kernels.sparse {
                if data.len() >= kernel.min_len {
                    let mut tail = [0u8; sparse::TAIL_MAX];
                    let len = (kernel.reduce)(state as u64, $width, refin, data, &mut tail);
                    return $native(0, table, refin, &tail[..len]);
                }
            }
            #[cfg(not(target_family = "wasm"))]
            let _ = kernels;
            $native(state, table, refin, data)
        }
    };
}
table_update!(table_update_u16, native_update_u16, u16, 16);
table_update!(table_update_u32, native_update_u32, u32, 32);
table_update!(table_update_u64, native_update_u64, u64, 64);

/// The reductions `table_update` takes for one generator and bit order: the sparse kernel on
/// WebAssembly and the wide tiers where it has `simd128`, nothing elsewhere.
#[derive(Clone, Copy)]
struct Kernels {
    #[cfg(target_family = "wasm")]
    sparse: Option<sparse::Kernel>,
    #[cfg(all(target_family = "wasm", target_feature = "simd128"))]
    wide: wide::Tiers,
}

impl Kernels {
    /// The kernels for parameters known at compile time.
    const fn new(width: u8, poly: u64, refin: bool) -> Self {
        #[cfg(not(target_family = "wasm"))]
        let _ = (width, poly, refin);
        Self {
            #[cfg(target_family = "wasm")]
            sparse: sparse::dispatch(width, poly, refin),
            #[cfg(all(target_family = "wasm", target_feature = "simd128"))]
            wide: wide::dispatch(width, poly),
        }
    }
}

/// The kernels for parameters known only at run time. The length is checked first so short inputs
/// skip the lookups.
#[inline(always)]
fn runtime_kernels(width: u8, params: &CrcParams, refin: bool, len: usize) -> Kernels {
    #[cfg(not(target_family = "wasm"))]
    let _ = (width, params, refin, len);
    Kernels {
        #[cfg(target_family = "wasm")]
        sparse: if len >= sparse::MIN_LEN {
            sparse::dispatch(width, params.poly, refin)
        } else {
            None
        },
        #[cfg(all(target_family = "wasm", target_feature = "simd128"))]
        wide: if len >= wide::MIN_LEN {
            wide::dispatch(width, params.poly)
        } else {
            wide::Tiers::NONE
        },
    }
}

/// The kernels for a built-in algorithm, as a constant.
macro_rules! const_kernels {
    ($width:literal, $params:expr) => {{
        const KERNELS: Kernels = Kernels::new($width, $params.poly, $params.refin);
        KERNELS
    }};
}

/// One calculator per built-in algorithm, for the targets without an accelerated path. Each names
/// its algorithm's table and kernel as constants, so a program that uses one algorithm links one
/// table rather than every algorithm's. Calling [`update`] with a
/// built-in algorithm's parameters links every table, since the algorithm is a run-time value
/// there.
///
/// Taken from Andres J Ruiz Torres's crc-fast pull request 67.
#[allow(non_snake_case)]
#[cfg_attr(
    any(
        crc_turbo_arch = "x86",
        crc_turbo_arch = "x86_64",
        crc_turbo_arch = "aarch64",
        crc_turbo_arm_kernels
    ),
    allow(dead_code)
)]
pub(crate) mod calc {
    #[cfg(feature = "narrow-widths")]
    use super::scaled_u32_update;
    use super::{
        builtin_table_u16, builtin_table_u32, builtin_table_u64, table_update_u16,
        table_update_u32, table_update_u64, Kernels,
    };
    use crate::{crc16, crc32, crc64, CrcAlgorithm, CrcParams};
    #[cfg(feature = "narrow-widths")]
    use crate::{crc31, crc5, crc8};

    macro_rules! calculators {
        ($($(#[$meta:meta])* $alg:ident: $width:tt $params:path;)+) => {
            $(
                $(#[$meta])*
                #[doc = concat!("The `", stringify!($alg), "` calculator.")]
                pub(crate) fn $alg(state: u64, data: &[u8], _params: &CrcParams) -> u64 {
                    calculators!(@update $width, $alg, $params, state, data)
                }
            )+

            /// Every calculator and its algorithm, for the tests.
            #[cfg(test)]
            pub(crate) const ALL: &[(CrcAlgorithm, crate::CalculatorFn)] =
                &[$($(#[$meta])* (CrcAlgorithm::$alg, $alg as crate::CalculatorFn)),+];
        };
        (@update 16, $alg:ident, $params:path, $state:ident, $data:ident) => {{
            let (table, refin) = builtin(builtin_table_u16(CrcAlgorithm::$alg));
            table_update_u16($state as u16, table, refin, $data, const_kernels!(16, $params)) as u64
        }};
        (@update 32, $alg:ident, $params:path, $state:ident, $data:ident) => {{
            let (table, refin) = builtin(builtin_table_u32(CrcAlgorithm::$alg));
            table_update_u32($state as u32, table, refin, $data, const_kernels!(32, $params)) as u64
        }};
        (@update 64, $alg:ident, $params:path, $state:ident, $data:ident) => {{
            let (table, refin) = builtin(builtin_table_u64(CrcAlgorithm::$alg));
            table_update_u64($state, table, refin, $data, const_kernels!(64, $params))
        }};
        (@update scaled, $alg:ident, $params:path, $state:ident, $data:ident) => {{
            let (table, refin) = builtin(builtin_table_u32(CrcAlgorithm::$alg));
            const KERNELS: Kernels = Kernels::new($params.width, $params.poly, $params.refin);
            scaled_u32_update($state as u32, table, refin, $data, $params.width, KERNELS) as u64
        }};
    }

    #[inline(always)]
    fn builtin<T>(table: Option<T>) -> T {
        match table {
            Some(table) => table,
            None => unreachable!("every built-in algorithm has a table"),
        }
    }

    calculators! {
        Crc16Arc: 16 crc16::consts::CRC16_ARC;
        Crc16Cdma2000: 16 crc16::consts::CRC16_CDMA2000;
        Crc16Cms: 16 crc16::consts::CRC16_CMS;
        Crc16Dds110: 16 crc16::consts::CRC16_DDS_110;
        Crc16DectR: 16 crc16::consts::CRC16_DECT_R;
        Crc16DectX: 16 crc16::consts::CRC16_DECT_X;
        Crc16Dnp: 16 crc16::consts::CRC16_DNP;
        Crc16En13757: 16 crc16::consts::CRC16_EN_13757;
        Crc16Genibus: 16 crc16::consts::CRC16_GENIBUS;
        Crc16Gsm: 16 crc16::consts::CRC16_GSM;
        Crc16Ibm3740: 16 crc16::consts::CRC16_IBM_3740;
        Crc16IbmSdlc: 16 crc16::consts::CRC16_IBM_SDLC;
        Crc16IsoIec144433A: 16 crc16::consts::CRC16_ISO_IEC_14443_3_A;
        Crc16Kermit: 16 crc16::consts::CRC16_KERMIT;
        Crc16Lj1200: 16 crc16::consts::CRC16_LJ1200;
        Crc16M17: 16 crc16::consts::CRC16_M17;
        Crc16MaximDow: 16 crc16::consts::CRC16_MAXIM_DOW;
        Crc16Mcrf4xx: 16 crc16::consts::CRC16_MCRF4XX;
        Crc16Modbus: 16 crc16::consts::CRC16_MODBUS;
        Crc16Nrsc5: 16 crc16::consts::CRC16_NRSC_5;
        Crc16OpensafetyA: 16 crc16::consts::CRC16_OPENSAFETY_A;
        Crc16OpensafetyB: 16 crc16::consts::CRC16_OPENSAFETY_B;
        Crc16Profibus: 16 crc16::consts::CRC16_PROFIBUS;
        Crc16Riello: 16 crc16::consts::CRC16_RIELLO;
        Crc16SpiFujitsu: 16 crc16::consts::CRC16_SPI_FUJITSU;
        Crc16T10Dif: 16 crc16::consts::CRC16_T10_DIF;
        Crc16Teledisk: 16 crc16::consts::CRC16_TELEDISK;
        Crc16Tms37157: 16 crc16::consts::CRC16_TMS37157;
        Crc16Umts: 16 crc16::consts::CRC16_UMTS;
        Crc16Usb: 16 crc16::consts::CRC16_USB;
        Crc16Xmodem: 16 crc16::consts::CRC16_XMODEM;
        #[cfg(feature = "narrow-widths")]
        Crc5Usb: scaled crc5::consts::CRC5_USB;
        #[cfg(feature = "narrow-widths")]
        Crc5EpcC1G2: scaled crc5::consts::CRC5_EPC_C1G2;
        #[cfg(feature = "narrow-widths")]
        Crc5G704: scaled crc5::consts::CRC5_G_704;
        #[cfg(feature = "narrow-widths")]
        Crc8Smbus: scaled crc8::consts::CRC8_SMBUS;
        #[cfg(feature = "narrow-widths")]
        Crc8I4321: scaled crc8::consts::CRC8_I_432_1;
        #[cfg(feature = "narrow-widths")]
        Crc8Rohc: scaled crc8::consts::CRC8_ROHC;
        #[cfg(feature = "narrow-widths")]
        Crc8GsmA: scaled crc8::consts::CRC8_GSM_A;
        #[cfg(feature = "narrow-widths")]
        Crc8MifareMad: scaled crc8::consts::CRC8_MIFARE_MAD;
        #[cfg(feature = "narrow-widths")]
        Crc8ICode: scaled crc8::consts::CRC8_I_CODE;
        #[cfg(feature = "narrow-widths")]
        Crc8Hitag: scaled crc8::consts::CRC8_HITAG;
        #[cfg(feature = "narrow-widths")]
        Crc8SaeJ1850: scaled crc8::consts::CRC8_SAE_J1850;
        #[cfg(feature = "narrow-widths")]
        Crc8Tech3250: scaled crc8::consts::CRC8_TECH_3250;
        #[cfg(feature = "narrow-widths")]
        Crc8Opensafety: scaled crc8::consts::CRC8_OPENSAFETY;
        #[cfg(feature = "narrow-widths")]
        Crc8Autosar: scaled crc8::consts::CRC8_AUTOSAR;
        #[cfg(feature = "narrow-widths")]
        Crc8MaximDow: scaled crc8::consts::CRC8_MAXIM_DOW;
        #[cfg(feature = "narrow-widths")]
        Crc8Nrsc5: scaled crc8::consts::CRC8_NRSC_5;
        #[cfg(feature = "narrow-widths")]
        Crc8Darc: scaled crc8::consts::CRC8_DARC;
        #[cfg(feature = "narrow-widths")]
        Crc8GsmB: scaled crc8::consts::CRC8_GSM_B;
        #[cfg(feature = "narrow-widths")]
        Crc8Lte: scaled crc8::consts::CRC8_LTE;
        #[cfg(feature = "narrow-widths")]
        Crc8Wcdma: scaled crc8::consts::CRC8_WCDMA;
        #[cfg(feature = "narrow-widths")]
        Crc8Cdma2000: scaled crc8::consts::CRC8_CDMA2000;
        #[cfg(feature = "narrow-widths")]
        Crc8Bluetooth: scaled crc8::consts::CRC8_BLUETOOTH;
        #[cfg(feature = "narrow-widths")]
        Crc8DvbS2: scaled crc8::consts::CRC8_DVB_S2;
        #[cfg(feature = "narrow-widths")]
        Crc31Philips: scaled crc31::consts::CRC31_PHILIPS;
        Crc32Aixm: 32 crc32::consts::CRC32_AIXM;
        Crc32Autosar: 32 crc32::consts::CRC32_AUTOSAR;
        Crc32Base91D: 32 crc32::consts::CRC32_BASE91_D;
        Crc32Bzip2: 32 crc32::consts::CRC32_BZIP2;
        Crc32CdRomEdc: 32 crc32::consts::CRC32_CD_ROM_EDC;
        Crc32Cksum: 32 crc32::consts::CRC32_CKSUM;
        Crc32Iscsi: 32 crc32::consts::CRC32_ISCSI;
        Crc32IsoHdlc: 32 crc32::consts::CRC32_ISO_HDLC;
        Crc32Jamcrc: 32 crc32::consts::CRC32_JAMCRC;
        Crc32Mef: 32 crc32::consts::CRC32_MEF;
        Crc32Mpeg2: 32 crc32::consts::CRC32_MPEG_2;
        Crc32Xfer: 32 crc32::consts::CRC32_XFER;
        Crc64Ecma182: 64 crc64::consts::CRC64_ECMA_182;
        Crc64GoIso: 64 crc64::consts::CRC64_GO_ISO;
        Crc64Ms: 64 crc64::consts::CRC64_MS;
        Crc64Nvme: 64 crc64::consts::CRC64_NVME;
        Crc64Redis: 64 crc64::consts::CRC64_REDIS;
        Crc64We: 64 crc64::consts::CRC64_WE;
        Crc64Xz: 64 crc64::consts::CRC64_XZ;
    }
}

/// Reduces `data` by a sparse multiple whatever the target, then finishes the pending words through
/// the tables: the kernels' path, forced on, for the tests. `data` must be longer than the kernel's
/// pending words.
#[cfg(test)]
pub(crate) fn update_sparse(
    state: u64,
    data: &[u8],
    params: &CrcParams,
    kernel: sparse::Kernel,
) -> u64 {
    let mut tail = [0u8; sparse::TAIL_MAX];
    let len = (kernel.reduce)(state, params.width, params.refin, data, &mut tail);
    update(0, &tail[..len], params)
}

/// The number of tables the CRC-16, CRC-32 and CRC-64 custom-table caches hold. The cache of the
/// narrow widths, CRC-5, CRC-8 and CRC-31, is not counted.
#[cfg(all(test, any(feature = "std", feature = "cache")))]
fn cached_custom_tables() -> [usize; 3] {
    #[cfg(feature = "std")]
    fn len<K, V>(cache: &OnceLock<Mutex<HashMap<K, V>>>) -> usize {
        cache
            .get()
            .map_or(0, |cache| cache.lock().map_or(0, |cache| cache.len()))
    }
    #[cfg(not(feature = "std"))]
    fn len<K, V>(cache: &Once<Mutex<HashMap<K, V>>>) -> usize {
        cache.get().map_or(0, |cache| cache.lock().len())
    }
    [
        len(&CUSTOM_CRC16_CACHE),
        len(&CUSTOM_CRC32_CACHE),
        len(&CUSTOM_CRC64_CACHE),
    ]
}

/// A CRC update through a 16-entry table built for the call, for custom parameters where no
/// heap is available: 32, 64 or 128 bytes of stack and two lookups per byte. The state is held
/// as the 256-entry table path holds it, so results match that path.
macro_rules! nibble_update {
    ($name:ident, $t:ty, $bits:literal) => {
        #[cfg(any(test, not(feature = "alloc")))]
        fn $name(mut crc: $t, poly: $t, reflect: bool, data: &[u8]) -> $t {
            let mut table = [0 as $t; 16];
            if reflect {
                let poly = poly.reverse_bits();
                let mut i = 0;
                while i < 16 {
                    let mut value = i as $t;
                    let mut bit = 0;
                    while bit < 4 {
                        value = (value >> 1) ^ ((value & 1) * poly);
                        bit += 1;
                    }
                    table[i] = value;
                    i += 1;
                }
                for &byte in data {
                    crc ^= byte as $t;
                    crc = (crc >> 4) ^ table[(crc & 0xf) as usize];
                    crc = (crc >> 4) ^ table[(crc & 0xf) as usize];
                }
            } else {
                let mut i = 0;
                while i < 16 {
                    let mut value = (i as $t) << ($bits - 4);
                    let mut bit = 0;
                    while bit < 4 {
                        value = (value << 1) ^ (((value >> ($bits - 1)) & 1) * poly);
                        bit += 1;
                    }
                    table[i] = value;
                    i += 1;
                }
                for &byte in data {
                    crc ^= (byte as $t) << ($bits - 8);
                    crc = (crc << 4) ^ table[(crc >> ($bits - 4)) as usize];
                    crc = (crc << 4) ^ table[(crc >> ($bits - 4)) as usize];
                }
            }
            crc
        }
    };
}
nibble_update!(nibble_update_u16, u16, 16);
nibble_update!(nibble_update_u32, u32, 32);
nibble_update!(nibble_update_u64, u64, 64);

#[cfg(feature = "narrow-widths")]
/// Custom CRC-5, CRC-8 and CRC-31 without the `alloc` feature, scaled to 32-bit space
/// around the nibble update.
#[cfg(any(test, not(feature = "alloc")))]
fn nibble_scaled_u32(state: u32, width: u8, poly: u32, refin: bool, data: &[u8]) -> u32 {
    let mask = u32::MAX >> (32 - width);
    let shift = 32 - width;
    let poly = poly << shift;
    if refin {
        nibble_update_u32(state & mask, poly, true, data) & mask
    } else {
        (nibble_update_u32((state & mask) << shift, poly, false, data) >> shift) & mask
    }
}

// ============================================================================
// CRC-16 dispatch
// ============================================================================

fn update_crc16(state: u16, data: &[u8], params: &CrcParams) -> u16 {
    match builtin_table_u16(params.algorithm) {
        Some((table, refin)) => table_update_u16(
            state,
            table,
            refin,
            data,
            runtime_kernels(16, params, refin, data.len()),
        ),
        None => update_crc16_custom(state, data, params),
    }
}

/// The stored table of a built-in CRC-16 algorithm and whether it is reflected, or `None` for
/// custom parameters.
#[cfg(not(feature = "generated-tables"))]
#[inline(always)]
fn builtin_table_u16(algorithm: CrcAlgorithm) -> Option<(&'static [[u16; 256]; 16], bool)> {
    Some(match algorithm {
        CrcAlgorithm::Crc16Arc => (&tables::crc16::CRC16_ARC_TABLE, true),
        CrcAlgorithm::Crc16Cdma2000 => (&tables::crc16::CRC16_CDMA2000_TABLE, false),
        CrcAlgorithm::Crc16Cms => (&tables::crc16::CRC16_CMS_TABLE, false),
        CrcAlgorithm::Crc16Dds110 => (&tables::crc16::CRC16_DDS_110_TABLE, false),
        CrcAlgorithm::Crc16DectR => (&tables::crc16::CRC16_DECT_R_TABLE, false),
        CrcAlgorithm::Crc16DectX => (&tables::crc16::CRC16_DECT_X_TABLE, false),
        CrcAlgorithm::Crc16Dnp => (&tables::crc16::CRC16_DNP_TABLE, true),
        CrcAlgorithm::Crc16En13757 => (&tables::crc16::CRC16_EN_13757_TABLE, false),
        CrcAlgorithm::Crc16Genibus => (&tables::crc16::CRC16_GENIBUS_TABLE, false),
        CrcAlgorithm::Crc16Gsm => (&tables::crc16::CRC16_GSM_TABLE, false),
        CrcAlgorithm::Crc16Ibm3740 => (&tables::crc16::CRC16_IBM_3740_TABLE, false),
        CrcAlgorithm::Crc16IbmSdlc => (&tables::crc16::CRC16_IBM_SDLC_TABLE, true),
        CrcAlgorithm::Crc16IsoIec144433A => (&tables::crc16::CRC16_ISO_IEC_14443_3_A_TABLE, true),
        CrcAlgorithm::Crc16Kermit => (&tables::crc16::CRC16_KERMIT_TABLE, true),
        CrcAlgorithm::Crc16Lj1200 => (&tables::crc16::CRC16_LJ1200_TABLE, false),
        CrcAlgorithm::Crc16M17 => (&tables::crc16::CRC16_M17_TABLE, false),
        CrcAlgorithm::Crc16MaximDow => (&tables::crc16::CRC16_MAXIM_DOW_TABLE, true),
        CrcAlgorithm::Crc16Mcrf4xx => (&tables::crc16::CRC16_MCRF4XX_TABLE, true),
        CrcAlgorithm::Crc16Modbus => (&tables::crc16::CRC16_MODBUS_TABLE, true),
        CrcAlgorithm::Crc16Nrsc5 => (&tables::crc16::CRC16_NRSC_5_TABLE, true),
        CrcAlgorithm::Crc16OpensafetyA => (&tables::crc16::CRC16_OPENSAFETY_A_TABLE, false),
        CrcAlgorithm::Crc16OpensafetyB => (&tables::crc16::CRC16_OPENSAFETY_B_TABLE, false),
        CrcAlgorithm::Crc16Profibus => (&tables::crc16::CRC16_PROFIBUS_TABLE, false),
        CrcAlgorithm::Crc16Riello => (&tables::crc16::CRC16_RIELLO_TABLE, true),
        CrcAlgorithm::Crc16SpiFujitsu => (&tables::crc16::CRC16_SPI_FUJITSU_TABLE, false),
        CrcAlgorithm::Crc16T10Dif => (&tables::crc16::CRC16_T10_DIF_TABLE, false),
        CrcAlgorithm::Crc16Teledisk => (&tables::crc16::CRC16_TELEDISK_TABLE, false),
        CrcAlgorithm::Crc16Tms37157 => (&tables::crc16::CRC16_TMS37157_TABLE, true),
        CrcAlgorithm::Crc16Umts => (&tables::crc16::CRC16_UMTS_TABLE, false),
        CrcAlgorithm::Crc16Usb => (&tables::crc16::CRC16_USB_TABLE, true),
        CrcAlgorithm::Crc16Xmodem => (&tables::crc16::CRC16_XMODEM_TABLE, false),
        CrcAlgorithm::CrcCustom => return None,
        _ => panic!("Invalid algorithm for u16 CRC"),
    })
}

#[cfg(feature = "alloc")]
fn update_crc16_custom(state: u16, data: &[u8], params: &CrcParams) -> u16 {
    let refin = params.refin;

    #[cfg(any(feature = "std", feature = "cache"))]
    let table: &'static [[u16; 256]; 16] = {
        let key: Crc16Key = (params.poly as u16, params.refin);

        #[cfg(feature = "std")]
        let cache_guard = CUSTOM_CRC16_CACHE
            .get_or_init(|| Mutex::new(HashMap::new()))
            .lock()
            .unwrap();
        #[cfg(all(not(feature = "std"), feature = "cache"))]
        let cache_guard = CUSTOM_CRC16_CACHE
            .call_once(|| Mutex::new(HashMap::new()))
            .lock();

        match cache_guard.get(&key) {
            Some(&table) => table,
            None => {
                drop(cache_guard);
                return update_crc16_custom_miss(state, data, params);
            }
        }
    };

    // Without a cache the table belongs to this call and is freed when it returns.
    #[cfg(not(any(feature = "std", feature = "cache")))]
    let owned = boxed_table_u16(params.width, params.poly as u16, refin);
    #[cfg(not(any(feature = "std", feature = "cache")))]
    let table: &[[u16; 256]; 16] = &owned;

    table_update_u16(
        state,
        table,
        refin,
        data,
        runtime_kernels(16, params, refin, data.len()),
    )
}

/// A custom table that is not cached yet: built and cached while the cache has room, and past
/// its cap built for the call and freed when it returns. Out of line, so the cached path holds
/// only the lookup.
#[cfg(feature = "alloc")]
#[cfg(any(feature = "std", feature = "cache"))]
#[cold]
#[inline(never)]
fn update_crc16_custom_miss(state: u16, data: &[u8], params: &CrcParams) -> u16 {
    use alloc::boxed::Box;

    let refin = params.refin;
    let key: Crc16Key = (params.poly as u16, refin);
    let kernels = runtime_kernels(16, params, refin, data.len());

    #[cfg(feature = "std")]
    let mut cache_guard = CUSTOM_CRC16_CACHE
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .unwrap();
    #[cfg(all(not(feature = "std"), feature = "cache"))]
    let mut cache_guard = CUSTOM_CRC16_CACHE
        .call_once(|| Mutex::new(HashMap::new()))
        .lock();

    if !cache_guard.contains_key(&key) && cache_guard.len() >= MAX_CACHED_CUSTOM_TABLES {
        drop(cache_guard);
        let owned = boxed_table_u16(params.width, params.poly as u16, refin);
        return table_update_u16(state, &owned, refin, data, kernels);
    }
    let table: &'static [[u16; 256]; 16] = cache_guard
        .entry(key)
        .or_insert_with(|| Box::leak(boxed_table_u16(params.width, params.poly as u16, refin)));
    drop(cache_guard);
    table_update_u16(state, table, refin, data, kernels)
}

/// Custom parameters without the `alloc` feature: a 16-entry table built on the stack for the
/// call, two lookups per byte. Out of line, as the panic it replaces was, so the built-in path
/// through `update` is unchanged.
#[cfg(not(feature = "alloc"))]
#[inline(never)]
fn update_crc16_custom(state: u16, data: &[u8], params: &CrcParams) -> u16 {
    nibble_update_u16(state, params.poly as u16, params.refin, data)
}

// ============================================================================
// CRC-32 dispatch
// ============================================================================

fn update_crc32(state: u32, data: &[u8], params: &CrcParams) -> u32 {
    match builtin_table_u32(params.algorithm) {
        Some((table, refin)) => table_update_u32(
            state,
            table,
            refin,
            data,
            runtime_kernels(32, params, refin, data.len()),
        ),
        None => update_crc32_custom(state, data, params),
    }
}

/// The stored table of a built-in CRC-32 algorithm and whether it is reflected, or `None` for
/// custom parameters.
#[cfg(not(feature = "generated-tables"))]
#[inline(always)]
fn builtin_table_u32(algorithm: CrcAlgorithm) -> Option<(&'static [[u32; 256]; 16], bool)> {
    Some(match algorithm {
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc5Usb => (&tables::crc5::CRC5_USB_TABLE, true),
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc5EpcC1G2 => (&tables::crc5::CRC5_EPC_C1G2_TABLE, false),
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc5G704 => (&tables::crc5::CRC5_G_704_TABLE, true),
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8Smbus => (&tables::crc8::CRC8_SMBUS_TABLE, false),
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8I4321 => (&tables::crc8::CRC8_I_432_1_TABLE, false),
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8Rohc => (&tables::crc8::CRC8_ROHC_TABLE, true),
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8GsmA => (&tables::crc8::CRC8_GSM_A_TABLE, false),
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8MifareMad => (&tables::crc8::CRC8_MIFARE_MAD_TABLE, false),
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8ICode => (&tables::crc8::CRC8_I_CODE_TABLE, false),
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8Hitag => (&tables::crc8::CRC8_HITAG_TABLE, false),
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8SaeJ1850 => (&tables::crc8::CRC8_SAE_J1850_TABLE, false),
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8Tech3250 => (&tables::crc8::CRC8_TECH_3250_TABLE, true),
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8Opensafety => (&tables::crc8::CRC8_OPENSAFETY_TABLE, false),
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8Autosar => (&tables::crc8::CRC8_AUTOSAR_TABLE, false),
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8MaximDow => (&tables::crc8::CRC8_MAXIM_DOW_TABLE, true),
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8Nrsc5 => (&tables::crc8::CRC8_NRSC_5_TABLE, false),
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8Darc => (&tables::crc8::CRC8_DARC_TABLE, true),
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8GsmB => (&tables::crc8::CRC8_GSM_B_TABLE, false),
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8Lte => (&tables::crc8::CRC8_LTE_TABLE, false),
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8Wcdma => (&tables::crc8::CRC8_WCDMA_TABLE, true),
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8Cdma2000 => (&tables::crc8::CRC8_CDMA2000_TABLE, false),
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8Bluetooth => (&tables::crc8::CRC8_BLUETOOTH_TABLE, true),
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8DvbS2 => (&tables::crc8::CRC8_DVB_S2_TABLE, false),
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc31Philips => (&tables::crc31::CRC31_PHILIPS_TABLE, false),
        CrcAlgorithm::Crc32Aixm => (&tables::crc32::CRC32_AIXM_TABLE, false),
        CrcAlgorithm::Crc32Autosar => (&tables::crc32::CRC32_AUTOSAR_TABLE, true),
        CrcAlgorithm::Crc32Base91D => (&tables::crc32::CRC32_BASE91_D_TABLE, true),
        CrcAlgorithm::Crc32Bzip2 => (&tables::crc32::CRC32_BZIP2_TABLE, false),
        CrcAlgorithm::Crc32CdRomEdc => (&tables::crc32::CRC32_CD_ROM_EDC_TABLE, true),
        CrcAlgorithm::Crc32Cksum => (&tables::crc32::CRC32_CKSUM_TABLE, false),
        CrcAlgorithm::Crc32Iscsi => (&tables::crc32::CRC32_ISCSI_TABLE, true),
        CrcAlgorithm::Crc32IsoHdlc => (&tables::crc32::CRC32_ISO_HDLC_TABLE, true),
        CrcAlgorithm::Crc32Jamcrc => (&tables::crc32::CRC32_JAMCRC_TABLE, true),
        CrcAlgorithm::Crc32Mef => (&tables::crc32::CRC32_MEF_TABLE, true),
        CrcAlgorithm::Crc32Mpeg2 => (&tables::crc32::CRC32_MPEG_2_TABLE, false),
        CrcAlgorithm::Crc32Xfer => (&tables::crc32::CRC32_XFER_TABLE, false),
        #[allow(deprecated)]
        CrcAlgorithm::Crc32Custom | CrcAlgorithm::CrcCustom => return None,
        _ => panic!("Invalid algorithm for u32 CRC"),
    })
}

#[cfg(feature = "alloc")]
fn update_crc32_custom(state: u32, data: &[u8], params: &CrcParams) -> u32 {
    let refin = params.refin;

    #[cfg(any(feature = "std", feature = "cache"))]
    let table: &'static [[u32; 256]; 16] = {
        let key: Crc32Key = (params.poly as u32, params.refin);

        #[cfg(feature = "std")]
        let cache_guard = CUSTOM_CRC32_CACHE
            .get_or_init(|| Mutex::new(HashMap::new()))
            .lock()
            .unwrap();
        #[cfg(all(not(feature = "std"), feature = "cache"))]
        let cache_guard = CUSTOM_CRC32_CACHE
            .call_once(|| Mutex::new(HashMap::new()))
            .lock();

        match cache_guard.get(&key) {
            Some(&table) => table,
            None => {
                drop(cache_guard);
                return update_crc32_custom_miss(state, data, params);
            }
        }
    };

    // Without a cache the table belongs to this call and is freed when it returns.
    #[cfg(not(any(feature = "std", feature = "cache")))]
    let owned = boxed_table_u32(params.width, params.poly as u32, refin);
    #[cfg(not(any(feature = "std", feature = "cache")))]
    let table: &[[u32; 256]; 16] = &owned;

    table_update_u32(
        state,
        table,
        refin,
        data,
        runtime_kernels(32, params, refin, data.len()),
    )
}

/// A custom table that is not cached yet: built and cached while the cache has room, and past
/// its cap built for the call and freed when it returns. Out of line, so the cached path holds
/// only the lookup.
#[cfg(feature = "alloc")]
#[cfg(any(feature = "std", feature = "cache"))]
#[cold]
#[inline(never)]
fn update_crc32_custom_miss(state: u32, data: &[u8], params: &CrcParams) -> u32 {
    use alloc::boxed::Box;

    let refin = params.refin;
    let key: Crc32Key = (params.poly as u32, refin);
    let kernels = runtime_kernels(32, params, refin, data.len());

    #[cfg(feature = "std")]
    let mut cache_guard = CUSTOM_CRC32_CACHE
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .unwrap();
    #[cfg(all(not(feature = "std"), feature = "cache"))]
    let mut cache_guard = CUSTOM_CRC32_CACHE
        .call_once(|| Mutex::new(HashMap::new()))
        .lock();

    if !cache_guard.contains_key(&key) && cache_guard.len() >= MAX_CACHED_CUSTOM_TABLES {
        drop(cache_guard);
        let owned = boxed_table_u32(params.width, params.poly as u32, refin);
        return table_update_u32(state, &owned, refin, data, kernels);
    }
    let table: &'static [[u32; 256]; 16] = cache_guard
        .entry(key)
        .or_insert_with(|| Box::leak(boxed_table_u32(params.width, params.poly as u32, refin)));
    drop(cache_guard);
    table_update_u32(state, table, refin, data, kernels)
}

/// Custom parameters without the `alloc` feature: a 16-entry table built on the stack for the
/// call, two lookups per byte. Out of line, as the panic it replaces was, so the built-in path
/// through `update` is unchanged.
#[cfg(not(feature = "alloc"))]
#[inline(never)]
fn update_crc32_custom(state: u32, data: &[u8], params: &CrcParams) -> u32 {
    nibble_update_u32(state, params.poly as u32, params.refin, data)
}

// ============================================================================
// CRC-64 dispatch
// ============================================================================

fn update_crc64(state: u64, data: &[u8], params: &CrcParams) -> u64 {
    match builtin_table_u64(params.algorithm) {
        Some((table, refin)) => table_update_u64(
            state,
            table,
            refin,
            data,
            runtime_kernels(64, params, refin, data.len()),
        ),
        None => update_crc64_custom(state, data, params),
    }
}

/// The stored table of a built-in CRC-64 algorithm and whether it is reflected, or `None` for
/// custom parameters.
#[cfg(not(feature = "generated-tables"))]
#[inline(always)]
fn builtin_table_u64(algorithm: CrcAlgorithm) -> Option<(&'static [[u64; 256]; 16], bool)> {
    Some(match algorithm {
        CrcAlgorithm::Crc64Ecma182 => (&tables::crc64::CRC64_ECMA_182_TABLE, false),
        CrcAlgorithm::Crc64GoIso => (&tables::crc64::CRC64_GO_ISO_TABLE, true),
        CrcAlgorithm::Crc64Ms => (&tables::crc64::CRC64_MS_TABLE, true),
        CrcAlgorithm::Crc64Nvme => (&tables::crc64::CRC64_NVME_TABLE, true),
        CrcAlgorithm::Crc64Redis => (&tables::crc64::CRC64_REDIS_TABLE, true),
        CrcAlgorithm::Crc64We => (&tables::crc64::CRC64_WE_TABLE, false),
        CrcAlgorithm::Crc64Xz => (&tables::crc64::CRC64_XZ_TABLE, true),
        #[allow(deprecated)]
        CrcAlgorithm::Crc64Custom | CrcAlgorithm::CrcCustom => return None,
        _ => panic!("Invalid algorithm for u64 CRC"),
    })
}

#[cfg(feature = "alloc")]
fn update_crc64_custom(state: u64, data: &[u8], params: &CrcParams) -> u64 {
    let refin = params.refin;

    #[cfg(any(feature = "std", feature = "cache"))]
    let table: &'static [[u64; 256]; 16] = {
        let key: Crc64Key = (params.poly, params.refin);

        #[cfg(feature = "std")]
        let cache_guard = CUSTOM_CRC64_CACHE
            .get_or_init(|| Mutex::new(HashMap::new()))
            .lock()
            .unwrap();
        #[cfg(all(not(feature = "std"), feature = "cache"))]
        let cache_guard = CUSTOM_CRC64_CACHE
            .call_once(|| Mutex::new(HashMap::new()))
            .lock();

        match cache_guard.get(&key) {
            Some(&table) => table,
            None => {
                drop(cache_guard);
                return update_crc64_custom_miss(state, data, params);
            }
        }
    };

    // Without a cache the table belongs to this call and is freed when it returns.
    #[cfg(not(any(feature = "std", feature = "cache")))]
    let owned = boxed_table_u64(params.width, params.poly, refin);
    #[cfg(not(any(feature = "std", feature = "cache")))]
    let table: &[[u64; 256]; 16] = &owned;

    table_update_u64(
        state,
        table,
        refin,
        data,
        runtime_kernels(64, params, refin, data.len()),
    )
}

/// A custom table that is not cached yet: built and cached while the cache has room, and past
/// its cap built for the call and freed when it returns. Out of line, so the cached path holds
/// only the lookup.
#[cfg(feature = "alloc")]
#[cfg(any(feature = "std", feature = "cache"))]
#[cold]
#[inline(never)]
fn update_crc64_custom_miss(state: u64, data: &[u8], params: &CrcParams) -> u64 {
    use alloc::boxed::Box;

    let refin = params.refin;
    let key: Crc64Key = (params.poly, refin);
    let kernels = runtime_kernels(64, params, refin, data.len());

    #[cfg(feature = "std")]
    let mut cache_guard = CUSTOM_CRC64_CACHE
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .unwrap();
    #[cfg(all(not(feature = "std"), feature = "cache"))]
    let mut cache_guard = CUSTOM_CRC64_CACHE
        .call_once(|| Mutex::new(HashMap::new()))
        .lock();

    if !cache_guard.contains_key(&key) && cache_guard.len() >= MAX_CACHED_CUSTOM_TABLES {
        drop(cache_guard);
        let owned = boxed_table_u64(params.width, params.poly, refin);
        return table_update_u64(state, &owned, refin, data, kernels);
    }
    let table: &'static [[u64; 256]; 16] = cache_guard
        .entry(key)
        .or_insert_with(|| Box::leak(boxed_table_u64(params.width, params.poly, refin)));
    drop(cache_guard);
    table_update_u64(state, table, refin, data, kernels)
}

/// Custom parameters without the `alloc` feature: a 16-entry table built on the stack for the
/// call, two lookups per byte. Out of line, as the panic it replaces was, so the built-in path
/// through `update` is unchanged.
#[cfg(not(feature = "alloc"))]
#[inline(never)]
fn update_crc64_custom(state: u64, data: &[u8], params: &CrcParams) -> u64 {
    nibble_update_u64(state, params.poly, params.refin, data)
}

/// The built-in algorithms' tables, generated on first use rather than stored, under the
/// `generated-tables` feature. Each slot is filled once, from the algorithm's catalogued
/// parameters by the generator that produced the stored tables, so the tables are identical.
#[cfg(feature = "generated-tables")]
mod generated {
    use super::{boxed_table_u16, boxed_table_u32, boxed_table_u64};
    use crate::{CrcAlgorithm, CrcParams};
    #[cfg(not(feature = "std"))]
    use alloc::boxed::Box;

    /// One slot per `CrcAlgorithm` discriminant. Boxed, so an unused slot costs a pointer.
    const SLOTS: usize = 96;

    #[cfg(feature = "std")]
    type Slot<T> = std::sync::OnceLock<Box<T>>;
    #[cfg(not(feature = "std"))]
    type Slot<T> = spin::Once<Box<T>>;

    static U16: [Slot<[[u16; 256]; 16]>; SLOTS] = [const { Slot::new() }; SLOTS];
    static U32: [Slot<[[u32; 256]; 16]>; SLOTS] = [const { Slot::new() }; SLOTS];
    static U64: [Slot<[[u64; 256]; 16]>; SLOTS] = [const { Slot::new() }; SLOTS];

    /// The catalogued parameters of a built-in algorithm, checked against the width the caller
    /// dispatched on.
    fn params(algorithm: CrcAlgorithm, width: u8) -> CrcParams {
        let params = crate::get_calculator_params(algorithm).1;
        assert!(params.width == width, "Invalid algorithm for u{width} CRC");
        params
    }

    fn slot<T>(slots: &'static [Slot<T>; SLOTS], algorithm: CrcAlgorithm) -> &'static Slot<T> {
        slots
            .get(algorithm as usize)
            .expect("every CrcAlgorithm has a table slot")
    }

    /// The slot's table, built in place on the heap the first time: a table is up to 32 KiB,
    /// more than a small target's stack should hold as a temporary.
    fn fill<T>(slot: &'static Slot<T>, init: impl FnOnce() -> Box<T>) -> &'static T {
        #[cfg(feature = "std")]
        let table = slot.get_or_init(init);
        #[cfg(not(feature = "std"))]
        let table = slot.call_once(init);
        table
    }

    pub(super) fn u16(algorithm: CrcAlgorithm) -> (&'static [[u16; 256]; 16], bool) {
        let params = params(algorithm, 16);
        let table = fill(slot(&U16, algorithm), || {
            boxed_table_u16(16, params.poly as u16, params.refin)
        });
        (table, params.refin)
    }

    pub(super) fn u32(algorithm: CrcAlgorithm) -> (&'static [[u32; 256]; 16], bool) {
        let params = crate::get_calculator_params(algorithm).1;
        assert!(
            matches!(params.width, 5 | 8 | 31 | 32),
            "Invalid algorithm for u32 CRC"
        );
        let table = fill(slot(&U32, algorithm), || {
            boxed_table_u32(params.width, params.poly as u32, params.refin)
        });
        (table, params.refin)
    }

    pub(super) fn u64(algorithm: CrcAlgorithm) -> (&'static [[u64; 256]; 16], bool) {
        let params = params(algorithm, 64);
        let table = fill(slot(&U64, algorithm), || {
            boxed_table_u64(64, params.poly, params.refin)
        });
        (table, params.refin)
    }
}

/// The table of a built-in CRC-16 algorithm, generated on first use, and whether it is
/// reflected, or `None` for custom parameters.
#[cfg(feature = "generated-tables")]
#[inline(always)]
fn builtin_table_u16(algorithm: CrcAlgorithm) -> Option<(&'static [[u16; 256]; 16], bool)> {
    (algorithm != CrcAlgorithm::CrcCustom).then(|| generated::u16(algorithm))
}

/// The table of a built-in CRC-32 algorithm, generated on first use, and whether it is
/// reflected, or `None` for custom parameters.
#[cfg(feature = "generated-tables")]
#[allow(deprecated)]
#[inline(always)]
fn builtin_table_u32(algorithm: CrcAlgorithm) -> Option<(&'static [[u32; 256]; 16], bool)> {
    (!matches!(
        algorithm,
        CrcAlgorithm::Crc32Custom | CrcAlgorithm::CrcCustom
    ))
    .then(|| generated::u32(algorithm))
}

/// The table of a built-in CRC-64 algorithm, generated on first use, and whether it is
/// reflected, or `None` for custom parameters.
#[cfg(feature = "generated-tables")]
#[allow(deprecated)]
#[inline(always)]
fn builtin_table_u64(algorithm: CrcAlgorithm) -> Option<(&'static [[u64; 256]; 16], bool)> {
    (!matches!(
        algorithm,
        CrcAlgorithm::Crc64Custom | CrcAlgorithm::CrcCustom
    ))
    .then(|| generated::u64(algorithm))
}

// ============================================================================
// Native CRC Update Functions (Table<16> equivalent)
// ============================================================================

/// Native CRC-16 update function using 16-lane lookup tables.
///
/// Processes 16 bytes at a time for improved performance, then handles
/// remaining bytes with single-byte lookups.
#[allow(dead_code)]
pub(crate) fn native_update_u16(
    mut crc: u16,
    table: &[[u16; 256]; 16],
    reflect: bool,
    bytes: &[u8],
) -> u16 {
    let len = bytes.len();
    let mut i = 0;

    // Process 16 bytes at a time
    while i + 16 <= len {
        if reflect {
            let current0 = bytes[i] ^ (crc as u8);
            let current1 = bytes[i + 1] ^ ((crc >> 8) as u8);

            crc = table[0][bytes[i + 15] as usize]
                ^ table[1][bytes[i + 14] as usize]
                ^ table[2][bytes[i + 13] as usize]
                ^ table[3][bytes[i + 12] as usize]
                ^ table[4][bytes[i + 11] as usize]
                ^ table[5][bytes[i + 10] as usize]
                ^ table[6][bytes[i + 9] as usize]
                ^ table[7][bytes[i + 8] as usize]
                ^ table[8][bytes[i + 7] as usize]
                ^ table[9][bytes[i + 6] as usize]
                ^ table[10][bytes[i + 5] as usize]
                ^ table[11][bytes[i + 4] as usize]
                ^ table[12][bytes[i + 3] as usize]
                ^ table[13][bytes[i + 2] as usize]
                ^ table[14][current1 as usize]
                ^ table[15][current0 as usize];
        } else {
            let current0 = bytes[i] ^ ((crc >> 8) as u8);
            let current1 = bytes[i + 1] ^ (crc as u8);

            crc = table[0][bytes[i + 15] as usize]
                ^ table[1][bytes[i + 14] as usize]
                ^ table[2][bytes[i + 13] as usize]
                ^ table[3][bytes[i + 12] as usize]
                ^ table[4][bytes[i + 11] as usize]
                ^ table[5][bytes[i + 10] as usize]
                ^ table[6][bytes[i + 9] as usize]
                ^ table[7][bytes[i + 8] as usize]
                ^ table[8][bytes[i + 7] as usize]
                ^ table[9][bytes[i + 6] as usize]
                ^ table[10][bytes[i + 5] as usize]
                ^ table[11][bytes[i + 4] as usize]
                ^ table[12][bytes[i + 3] as usize]
                ^ table[13][bytes[i + 2] as usize]
                ^ table[14][current1 as usize]
                ^ table[15][current0 as usize];
        }
        i += 16;
    }

    // Process remaining bytes one at a time
    if reflect {
        while i < len {
            let table_index = ((crc ^ bytes[i] as u16) & 0xFF) as usize;
            crc = table[0][table_index] ^ (crc >> 8);
            i += 1;
        }
    } else {
        while i < len {
            let table_index = (((crc >> 8) ^ bytes[i] as u16) & 0xFF) as usize;
            crc = table[0][table_index] ^ (crc << 8);
            i += 1;
        }
    }

    crc
}

/// Native CRC-32 update function using 16-lane lookup tables.
///
/// Processes 16 bytes at a time for improved performance, then handles
/// remaining bytes with single-byte lookups.
#[allow(dead_code)]
pub(crate) fn native_update_u32(
    mut crc: u32,
    table: &[[u32; 256]; 16],
    reflect: bool,
    bytes: &[u8],
) -> u32 {
    let len = bytes.len();
    let mut i = 0;

    // Process 16 bytes at a time
    while i + 16 <= len {
        if reflect {
            let current0 = bytes[i] ^ (crc as u8);
            let current1 = bytes[i + 1] ^ ((crc >> 8) as u8);
            let current2 = bytes[i + 2] ^ ((crc >> 16) as u8);
            let current3 = bytes[i + 3] ^ ((crc >> 24) as u8);

            crc = table[0][bytes[i + 15] as usize]
                ^ table[1][bytes[i + 14] as usize]
                ^ table[2][bytes[i + 13] as usize]
                ^ table[3][bytes[i + 12] as usize]
                ^ table[4][bytes[i + 11] as usize]
                ^ table[5][bytes[i + 10] as usize]
                ^ table[6][bytes[i + 9] as usize]
                ^ table[7][bytes[i + 8] as usize]
                ^ table[8][bytes[i + 7] as usize]
                ^ table[9][bytes[i + 6] as usize]
                ^ table[10][bytes[i + 5] as usize]
                ^ table[11][bytes[i + 4] as usize]
                ^ table[12][current3 as usize]
                ^ table[13][current2 as usize]
                ^ table[14][current1 as usize]
                ^ table[15][current0 as usize];
        } else {
            let current0 = bytes[i] ^ ((crc >> 24) as u8);
            let current1 = bytes[i + 1] ^ ((crc >> 16) as u8);
            let current2 = bytes[i + 2] ^ ((crc >> 8) as u8);
            let current3 = bytes[i + 3] ^ (crc as u8);

            crc = table[0][bytes[i + 15] as usize]
                ^ table[1][bytes[i + 14] as usize]
                ^ table[2][bytes[i + 13] as usize]
                ^ table[3][bytes[i + 12] as usize]
                ^ table[4][bytes[i + 11] as usize]
                ^ table[5][bytes[i + 10] as usize]
                ^ table[6][bytes[i + 9] as usize]
                ^ table[7][bytes[i + 8] as usize]
                ^ table[8][bytes[i + 7] as usize]
                ^ table[9][bytes[i + 6] as usize]
                ^ table[10][bytes[i + 5] as usize]
                ^ table[11][bytes[i + 4] as usize]
                ^ table[12][current3 as usize]
                ^ table[13][current2 as usize]
                ^ table[14][current1 as usize]
                ^ table[15][current0 as usize];
        }
        i += 16;
    }

    // Process remaining bytes one at a time
    if reflect {
        while i < len {
            let table_index = ((crc ^ bytes[i] as u32) & 0xFF) as usize;
            crc = table[0][table_index] ^ (crc >> 8);
            i += 1;
        }
    } else {
        while i < len {
            let table_index = (((crc >> 24) ^ bytes[i] as u32) & 0xFF) as usize;
            crc = table[0][table_index] ^ (crc << 8);
            i += 1;
        }
    }

    crc
}

/// Native CRC-64 update function using 16-lane lookup tables.
///
/// Processes 16 bytes at a time for improved performance, then handles
/// remaining bytes with single-byte lookups.
#[allow(dead_code)]
pub(crate) fn native_update_u64(
    mut crc: u64,
    table: &[[u64; 256]; 16],
    reflect: bool,
    bytes: &[u8],
) -> u64 {
    let len = bytes.len();
    let mut i = 0;

    // Process 16 bytes at a time
    while i + 16 <= len {
        if reflect {
            let current0 = bytes[i] ^ (crc as u8);
            let current1 = bytes[i + 1] ^ ((crc >> 8) as u8);
            let current2 = bytes[i + 2] ^ ((crc >> 16) as u8);
            let current3 = bytes[i + 3] ^ ((crc >> 24) as u8);
            let current4 = bytes[i + 4] ^ ((crc >> 32) as u8);
            let current5 = bytes[i + 5] ^ ((crc >> 40) as u8);
            let current6 = bytes[i + 6] ^ ((crc >> 48) as u8);
            let current7 = bytes[i + 7] ^ ((crc >> 56) as u8);

            crc = table[0][bytes[i + 15] as usize]
                ^ table[1][bytes[i + 14] as usize]
                ^ table[2][bytes[i + 13] as usize]
                ^ table[3][bytes[i + 12] as usize]
                ^ table[4][bytes[i + 11] as usize]
                ^ table[5][bytes[i + 10] as usize]
                ^ table[6][bytes[i + 9] as usize]
                ^ table[7][bytes[i + 8] as usize]
                ^ table[8][current7 as usize]
                ^ table[9][current6 as usize]
                ^ table[10][current5 as usize]
                ^ table[11][current4 as usize]
                ^ table[12][current3 as usize]
                ^ table[13][current2 as usize]
                ^ table[14][current1 as usize]
                ^ table[15][current0 as usize];
        } else {
            let current0 = bytes[i] ^ ((crc >> 56) as u8);
            let current1 = bytes[i + 1] ^ ((crc >> 48) as u8);
            let current2 = bytes[i + 2] ^ ((crc >> 40) as u8);
            let current3 = bytes[i + 3] ^ ((crc >> 32) as u8);
            let current4 = bytes[i + 4] ^ ((crc >> 24) as u8);
            let current5 = bytes[i + 5] ^ ((crc >> 16) as u8);
            let current6 = bytes[i + 6] ^ ((crc >> 8) as u8);
            let current7 = bytes[i + 7] ^ (crc as u8);

            crc = table[0][bytes[i + 15] as usize]
                ^ table[1][bytes[i + 14] as usize]
                ^ table[2][bytes[i + 13] as usize]
                ^ table[3][bytes[i + 12] as usize]
                ^ table[4][bytes[i + 11] as usize]
                ^ table[5][bytes[i + 10] as usize]
                ^ table[6][bytes[i + 9] as usize]
                ^ table[7][bytes[i + 8] as usize]
                ^ table[8][current7 as usize]
                ^ table[9][current6 as usize]
                ^ table[10][current5 as usize]
                ^ table[11][current4 as usize]
                ^ table[12][current3 as usize]
                ^ table[13][current2 as usize]
                ^ table[14][current1 as usize]
                ^ table[15][current0 as usize];
        }
        i += 16;
    }

    // Process remaining bytes one at a time
    if reflect {
        while i < len {
            let table_index = ((crc ^ bytes[i] as u64) & 0xFF) as usize;
            crc = table[0][table_index] ^ (crc >> 8);
            i += 1;
        }
    } else {
        while i < len {
            let table_index = (((crc >> 56) ^ bytes[i] as u64) & 0xFF) as usize;
            crc = table[0][table_index] ^ (crc << 8);
            i += 1;
        }
    }

    crc
}

// ============================================================================
// Property Tests for Native Implementation
// ============================================================================

#[cfg(test)]
mod table_tests {
    use super::*;
    use crate::test::consts::{tier_configs, TEST_ALL_CONFIGS};

    /// Every built-in algorithm's table, stored or generated on first use, is the one its
    /// catalogued parameters generate, with the matching reflection. Under `generated-tables`
    /// both sides are generated; the default-features run is the one that checks the stored
    /// tables.
    #[test]
    fn every_built_in_algorithm_has_its_generated_table() {
        for config in TEST_ALL_CONFIGS {
            let params = config.get_params();
            let algorithm = params.algorithm;
            match params.width {
                16 => {
                    let (table, refin) = builtin_table_u16(algorithm).expect("built-in table");
                    assert_eq!(refin, params.refin, "{algorithm:?}");
                    assert!(
                        *table == generate_table_u16(16, params.poly as u16, params.refin),
                        "{algorithm:?}"
                    );
                }
                5 | 8 | 31 | 32 => {
                    let (table, refin) = builtin_table_u32(algorithm).expect("built-in table");
                    assert_eq!(refin, params.refin, "{algorithm:?}");
                    assert!(
                        *table
                            == generate_table_u32(params.width, params.poly as u32, params.refin),
                        "{algorithm:?}"
                    );
                }
                64 => {
                    let (table, refin) = builtin_table_u64(algorithm).expect("built-in table");
                    assert_eq!(refin, params.refin, "{algorithm:?}");
                    assert!(
                        *table == generate_table_u64(64, params.poly, params.refin),
                        "{algorithm:?}"
                    );
                }
                width => panic!("unexpected width {width}"),
            }
        }
    }

    /// Every built-in algorithm has a calculator of its own, and it computes what the dispatching
    /// path computes, from the initial state and from a carried one.
    #[test]
    fn every_built_in_algorithm_has_its_calculator() {
        use rand::{rng, RngExt};
        let mut data = [0u8; 4099];
        rng().fill(&mut data[..]);
        let lengths: &[usize] = if cfg!(miri) {
            &[0, 1, 9, 130]
        } else {
            &[0, 1, 7, 8, 15, 16, 63, 64, 65, 200, 257, 1000, 4099]
        };
        assert_eq!(calc::ALL.len(), TEST_ALL_CONFIGS.len());
        for config in TEST_ALL_CONFIGS {
            let params = config.get_params();
            let calculator = calc::ALL
                .iter()
                .find(|(algorithm, _)| *algorithm == params.algorithm)
                .map(|(_, calculator)| *calculator)
                .unwrap_or_else(|| panic!("no calculator for {:?}", params.algorithm));
            for &len in lengths {
                for state in [
                    params.init_algorithm,
                    0x0123_4567_89ab_cdef & (u64::MAX >> (64 - params.width)),
                ] {
                    assert_eq!(
                        calculator(state, &data[..len], params),
                        update(state, &data[..len], params),
                        "{:?} at {len} bytes",
                        params.algorithm
                    );
                }
            }
        }
    }

    #[test]
    #[cfg(feature = "alloc")]
    fn custom_parameters_have_no_built_in_table() {
        assert!(builtin_table_u16(CrcAlgorithm::CrcCustom).is_none());
        assert!(builtin_table_u32(CrcAlgorithm::CrcCustom).is_none());
        assert!(builtin_table_u64(CrcAlgorithm::CrcCustom).is_none());
    }

    /// The table path's result for custom parameters, through a table built from scratch.
    #[cfg(feature = "alloc")]
    fn table_reference(state: u64, data: &[u8], params: &CrcParams) -> u64 {
        match params.width {
            16 => native_update_u16(
                state as u16,
                &boxed_table_u16(16, params.poly as u16, params.refin),
                params.refin,
                data,
            ) as u64,
            32 => native_update_u32(
                state as u32,
                &boxed_table_u32(32, params.poly as u32, params.refin),
                params.refin,
                data,
            ) as u64,
            #[cfg(feature = "narrow-widths")]
            5 | 8 | 31 => scaled_u32_update(
                state as u32,
                &boxed_table_u32(params.width, params.poly as u32, params.refin),
                params.refin,
                data,
                params.width,
                Kernels::new(0, 0, false),
            ) as u64,
            _ => native_update_u64(
                state,
                &boxed_table_u64(64, params.poly, params.refin),
                params.refin,
                data,
            ),
        }
    }

    /// The allocation-free path for custom parameters, which a build without `alloc` uses,
    /// computes what the table path does: every catalogued algorithm's parameters and a reflected
    /// CRC-31, both bit orders, from the initial state and from a carried one.
    #[test]
    #[cfg(feature = "alloc")]
    fn the_allocation_free_custom_path_matches_the_table_path() {
        use rand::{rng, RngExt};
        let mut data = [0u8; 300];
        rng().fill(&mut data[..]);
        let lengths: &[usize] = if cfg!(miri) {
            &[0, 1, 17]
        } else {
            &[0, 1, 7, 8, 15, 16, 17, 64, 255, 300]
        };
        for config in tier_configs() {
            let params = config.get_params();
            for &len in lengths {
                for state in [
                    params.init_algorithm,
                    0x0123_4567_89ab_cdef & (u64::MAX >> (64 - params.width)),
                ] {
                    let nibble = match params.width {
                        16 => nibble_update_u16(
                            state as u16,
                            params.poly as u16,
                            params.refin,
                            &data[..len],
                        ) as u64,
                        32 => nibble_update_u32(
                            state as u32,
                            params.poly as u32,
                            params.refin,
                            &data[..len],
                        ) as u64,
                        #[cfg(feature = "narrow-widths")]
                        5 | 8 | 31 => nibble_scaled_u32(
                            state as u32,
                            params.width,
                            params.poly as u32,
                            params.refin,
                            &data[..len],
                        ) as u64,
                        _ => nibble_update_u64(state, params.poly, params.refin, &data[..len]),
                    };
                    assert_eq!(
                        nibble,
                        table_reference(state, &data[..len], params),
                        "{:?} at {len} bytes",
                        params.algorithm
                    );
                }
            }
        }
    }

    /// `init`, `xorout` and `check` do not change a table, so varying them reuses the one cached
    /// for the polynomial and bit order. Other tests fill the cache concurrently, so a missing
    /// entry is accepted only when the cache is full.
    #[test]
    #[cfg(any(feature = "std", feature = "cache"))]
    fn the_custom_table_cache_ignores_init_xorout_and_check() {
        // A polynomial no other test uses.
        let poly = 0x3d65_u64 ^ 0x4000;
        for i in 0..32u64 {
            let params = CrcParams::new("custom", 16, poly, i, false, i << 3, i << 7);
            let data = b"123456789";
            assert_eq!(
                update(params.init_algorithm, data, &params),
                table_reference(params.init_algorithm, data, &params)
            );
        }
        let cache = CUSTOM_CRC16_CACHE
            .get()
            .expect("the CRC-16 cache was used")
            .lock();
        #[cfg(feature = "std")]
        let cache = cache.unwrap();
        let entries = cache
            .keys()
            .filter(|(cached, _)| *cached as u64 == poly)
            .count();
        drop(cache);
        assert!(
            entries == 1 || cached_custom_tables()[0] >= MAX_CACHED_CUSTOM_TABLES,
            "{entries} tables cached for one polynomial"
        );
    }

    /// Custom parameters for CRC-5, CRC-8 and CRC-31, both bit orders, through the scaled
    /// table cache and, in the allocation-free build, the scaled nibble path, against the
    /// reference implementation.
    #[test]
    fn custom_narrow_parameters_match_the_reference() {
        let mut data = [0u8; 300];
        for (i, byte) in data.iter_mut().enumerate() {
            *byte = (i as u8).wrapping_mul(37).wrapping_add(11);
        }
        let lengths: &[usize] = if cfg!(miri) {
            &[0, 1, 17]
        } else {
            &[0, 1, 7, 15, 16, 17, 63, 127, 128, 255, 300]
        };
        for config in tier_configs() {
            let params = config.get_params();
            if !matches!(params.width, 5 | 8 | 31) {
                continue;
            }
            let custom = CrcParams::new(
                params.name,
                params.width,
                params.poly,
                params.init,
                params.refin,
                params.xorout,
                params.check,
            );
            for &len in lengths {
                assert_eq!(
                    (update(custom.init_algorithm, &data[..len], &custom) ^ custom.xorout)
                        & (u64::MAX >> (64 - custom.width)),
                    config.checksum_with_reference(&data[..len]),
                    "{} at {len} bytes",
                    params.name
                );
            }
        }
    }

    /// Past its cap the custom-table cache stops growing and the tables built for each call
    /// still give the table path's results. Other tests may use the cache at the same time, so
    /// only the bound is asserted.
    #[test]
    #[cfg(any(feature = "std", feature = "cache"))]
    fn the_custom_table_cache_stops_growing_at_its_cap() {
        let data = b"123456789abcdefghij";
        let count = MAX_CACHED_CUSTOM_TABLES + if cfg!(miri) { 2 } else { 16 };
        for i in 0..count as u64 {
            // Distinct odd 32-bit polynomials no other test uses.
            let poly = 0x5a00_0001 | (i << 1);
            let params = CrcParams::new("custom", 32, poly, 0xffff_ffff, true, 0, 0);
            assert_eq!(
                update(params.init_algorithm, data, &params),
                table_reference(params.init_algorithm, data, &params),
                "polynomial {poly:#x}"
            );
            assert!(cached_custom_tables()[1] <= MAX_CACHED_CUSTOM_TABLES);
        }
    }
}

#[cfg(test)]
mod property_tests {
    use crate::test::consts::{
        RUST_CRC16_ARC, RUST_CRC16_IBM_SDLC, RUST_CRC16_T10_DIF, RUST_CRC32_BZIP2,
        RUST_CRC32_ISCSI, RUST_CRC32_ISO_HDLC, RUST_CRC64_ECMA_182, RUST_CRC64_NVME, RUST_CRC64_XZ,
        TEST_CHECK_STRING,
    };
    use crate::test::miri_compatible_proptest_config;
    use crate::{checksum, checksum_with_params, CrcAlgorithm, CrcParams, Digest};
    use proptest::prelude::*;

    proptest! {
        #![proptest_config(miri_compatible_proptest_config())]

        /// Feature: remove-crc-runtime-dependency, Property 1: Native Implementation Correctness
        /// *For any* supported CRC algorithm and *for any* byte sequence, the native implementation
        /// SHALL produce the same checksum as the `crc` crate reference implementation.
        /// **Validates: Requirements 2.2, 2.3, 4.2, 4.3, 6.2, 6.5**
        #[test]
        fn prop_native_crc16_reflected_matches_reference(data in proptest::collection::vec(any::<u8>(), 0..1024)) {
            // Test CRC-16/IBM-SDLC (reflected)
            let our_result = checksum(CrcAlgorithm::Crc16IbmSdlc, &data);
            let reference_result = RUST_CRC16_IBM_SDLC.checksum(&data) as u64;
            prop_assert_eq!(
                our_result, reference_result,
                "CRC-16/IBM-SDLC native mismatch for {} bytes: our=0x{:04X}, ref=0x{:04X}",
                data.len(), our_result, reference_result
            );
        }

        /// Feature: remove-crc-runtime-dependency, Property 1: Native Implementation Correctness
        /// *For any* supported CRC algorithm and *for any* byte sequence, the native implementation
        /// SHALL produce the same checksum as the `crc` crate reference implementation.
        /// **Validates: Requirements 2.2, 2.3, 4.2, 4.3, 6.2, 6.5**
        #[test]
        fn prop_native_crc16_forward_matches_reference(data in proptest::collection::vec(any::<u8>(), 0..1024)) {
            // Test CRC-16/T10-DIF (forward/non-reflected)
            let our_result = checksum(CrcAlgorithm::Crc16T10Dif, &data);
            let reference_result = RUST_CRC16_T10_DIF.checksum(&data) as u64;
            prop_assert_eq!(
                our_result, reference_result,
                "CRC-16/T10-DIF native mismatch for {} bytes: our=0x{:04X}, ref=0x{:04X}",
                data.len(), our_result, reference_result
            );
        }

        /// Feature: remove-crc-runtime-dependency, Property 1: Native Implementation Correctness
        /// *For any* supported CRC algorithm and *for any* byte sequence, the native implementation
        /// SHALL produce the same checksum as the `crc` crate reference implementation.
        /// **Validates: Requirements 2.2, 2.3, 4.2, 4.3, 6.2, 6.5**
        #[test]
        fn prop_native_crc32_reflected_matches_reference(data in proptest::collection::vec(any::<u8>(), 0..1024)) {
            // Test CRC-32/ISO-HDLC (reflected)
            let our_result = checksum(CrcAlgorithm::Crc32IsoHdlc, &data);
            let reference_result = RUST_CRC32_ISO_HDLC.checksum(&data) as u64;
            prop_assert_eq!(
                our_result, reference_result,
                "CRC-32/ISO-HDLC native mismatch for {} bytes: our=0x{:08X}, ref=0x{:08X}",
                data.len(), our_result, reference_result
            );
        }

        /// Feature: remove-crc-runtime-dependency, Property 1: Native Implementation Correctness
        /// *For any* supported CRC algorithm and *for any* byte sequence, the native implementation
        /// SHALL produce the same checksum as the `crc` crate reference implementation.
        /// **Validates: Requirements 2.2, 2.3, 4.2, 4.3, 6.2, 6.5**
        #[test]
        fn prop_native_crc32_forward_matches_reference(data in proptest::collection::vec(any::<u8>(), 0..1024)) {
            // Test CRC-32/BZIP2 (forward/non-reflected)
            let our_result = checksum(CrcAlgorithm::Crc32Bzip2, &data);
            let reference_result = RUST_CRC32_BZIP2.checksum(&data) as u64;
            prop_assert_eq!(
                our_result, reference_result,
                "CRC-32/BZIP2 native mismatch for {} bytes: our=0x{:08X}, ref=0x{:08X}",
                data.len(), our_result, reference_result
            );
        }

        /// Feature: remove-crc-runtime-dependency, Property 1: Native Implementation Correctness
        /// *For any* supported CRC algorithm and *for any* byte sequence, the native implementation
        /// SHALL produce the same checksum as the `crc` crate reference implementation.
        /// **Validates: Requirements 2.2, 2.3, 4.2, 4.3, 6.2, 6.5**
        #[test]
        fn prop_native_crc64_reflected_matches_reference(data in proptest::collection::vec(any::<u8>(), 0..1024)) {
            // Test CRC-64/XZ (reflected)
            let our_result = checksum(CrcAlgorithm::Crc64Xz, &data);
            let reference_result = RUST_CRC64_XZ.checksum(&data);
            prop_assert_eq!(
                our_result, reference_result,
                "CRC-64/XZ native mismatch for {} bytes: our=0x{:016X}, ref=0x{:016X}",
                data.len(), our_result, reference_result
            );
        }

        /// Feature: remove-crc-runtime-dependency, Property 1: Native Implementation Correctness
        /// *For any* supported CRC algorithm and *for any* byte sequence, the native implementation
        /// SHALL produce the same checksum as the `crc` crate reference implementation.
        /// **Validates: Requirements 2.2, 2.3, 4.2, 4.3, 6.2, 6.5**
        #[test]
        fn prop_native_crc64_forward_matches_reference(data in proptest::collection::vec(any::<u8>(), 0..1024)) {
            // Test CRC-64/ECMA-182 (forward/non-reflected)
            let our_result = checksum(CrcAlgorithm::Crc64Ecma182, &data);
            let reference_result = RUST_CRC64_ECMA_182.checksum(&data);
            prop_assert_eq!(
                our_result, reference_result,
                "CRC-64/ECMA-182 native mismatch for {} bytes: our=0x{:016X}, ref=0x{:016X}",
                data.len(), our_result, reference_result
            );
        }

        /// Feature: remove-crc-runtime-dependency, Property 3: Incremental Update Equivalence
        /// *For any* CRC algorithm and *for any* way of partitioning input data into chunks,
        /// computing the CRC incrementally via `Digest::update()` calls SHALL produce the same
        /// result as computing it in a single `checksum()` call.
        /// **Validates: Requirements 6.3, 6.5**
        #[test]
        fn prop_incremental_update_crc32_equivalence(
            data in proptest::collection::vec(any::<u8>(), 0..1024),
            split_point in 0usize..=1024usize
        ) {
            let split_point = split_point.min(data.len());
            let (part1, part2) = data.split_at(split_point);

            // Compute incrementally
            let mut digest = Digest::new(CrcAlgorithm::Crc32IsoHdlc);
            digest.update(part1);
            digest.update(part2);
            let incremental_result = digest.finalize();

            // Compute in one shot
            let single_result = checksum(CrcAlgorithm::Crc32IsoHdlc, &data);

            prop_assert_eq!(
                incremental_result, single_result,
                "CRC-32/ISO-HDLC incremental mismatch: incremental=0x{:08X}, single=0x{:08X}, split_point={}",
                incremental_result, single_result, split_point
            );
        }

        /// Feature: remove-crc-runtime-dependency, Property 3: Incremental Update Equivalence
        /// *For any* CRC algorithm and *for any* way of partitioning input data into chunks,
        /// computing the CRC incrementally via `Digest::update()` calls SHALL produce the same
        /// result as computing it in a single `checksum()` call.
        /// **Validates: Requirements 6.3, 6.5**
        #[test]
        fn prop_incremental_update_crc64_equivalence(
            data in proptest::collection::vec(any::<u8>(), 0..1024),
            split_point in 0usize..=1024usize
        ) {
            let split_point = split_point.min(data.len());
            let (part1, part2) = data.split_at(split_point);

            // Compute incrementally
            let mut digest = Digest::new(CrcAlgorithm::Crc64Nvme);
            digest.update(part1);
            digest.update(part2);
            let incremental_result = digest.finalize();

            // Compute in one shot
            let single_result = checksum(CrcAlgorithm::Crc64Nvme, &data);

            prop_assert_eq!(
                incremental_result, single_result,
                "CRC-64/NVME incremental mismatch: incremental=0x{:016X}, single=0x{:016X}, split_point={}",
                incremental_result, single_result, split_point
            );
        }

        /// Feature: remove-crc-runtime-dependency, Property 4: Custom Parameters Correctness
        /// *For any* valid custom CRC parameters (width 16, 32, or 64) and *for any* byte sequence,
        /// the native implementation SHALL produce the same checksum as the `crc` crate when
        /// configured with equivalent parameters.
        /// **Validates: Requirements 5.1, 6.4**
        #[test]
        fn prop_custom_params_crc16_matches_reference(data in proptest::collection::vec(any::<u8>(), 0..1024)) {
            // Custom CRC-16 parameters equivalent to CRC-16/ARC
            let custom_params = CrcParams::new(
                "CRC-16/CUSTOM-ARC",
                16,
                0x8005,  // poly
                0x0000,  // init
                true,    // refin
                0x0000,  // xorout
                0xBB3D,  // check
            );
            let our_result = checksum_with_params(custom_params, &data);
            let reference_result = RUST_CRC16_ARC.checksum(&data) as u64;
            prop_assert_eq!(
                our_result, reference_result,
                "CRC-16 custom params mismatch for {} bytes: our=0x{:04X}, ref=0x{:04X}",
                data.len(), our_result, reference_result
            );
        }

        /// Feature: remove-crc-runtime-dependency, Property 4: Custom Parameters Correctness
        /// *For any* valid custom CRC parameters (width 16, 32, or 64) and *for any* byte sequence,
        /// the native implementation SHALL produce the same checksum as the `crc` crate when
        /// configured with equivalent parameters.
        /// **Validates: Requirements 5.1, 6.4**
        #[test]
        fn prop_custom_params_crc32_matches_reference(data in proptest::collection::vec(any::<u8>(), 0..1024)) {
            // Custom CRC-32 parameters equivalent to CRC-32/ISCSI
            let custom_params = CrcParams::new(
                "CRC-32/CUSTOM-ISCSI",
                32,
                0x1EDC6F41,  // poly
                0xFFFFFFFF,  // init
                true,        // refin
                0xFFFFFFFF,  // xorout
                0xE3069283,  // check
            );
            let our_result = checksum_with_params(custom_params, &data);
            let reference_result = RUST_CRC32_ISCSI.checksum(&data) as u64;
            prop_assert_eq!(
                our_result, reference_result,
                "CRC-32 custom params mismatch for {} bytes: our=0x{:08X}, ref=0x{:08X}",
                data.len(), our_result, reference_result
            );
        }

        /// Feature: remove-crc-runtime-dependency, Property 4: Custom Parameters Correctness
        /// *For any* valid custom CRC parameters (width 16, 32, or 64) and *for any* byte sequence,
        /// the native implementation SHALL produce the same checksum as the `crc` crate when
        /// configured with equivalent parameters.
        /// **Validates: Requirements 5.1, 6.4**
        #[test]
        fn prop_custom_params_crc64_matches_reference(data in proptest::collection::vec(any::<u8>(), 0..1024)) {
            // Custom CRC-64 parameters equivalent to CRC-64/NVME
            let custom_params = CrcParams::new(
                "CRC-64/CUSTOM-NVME",
                64,
                0xAD93D23594C93659,  // poly
                0xFFFFFFFFFFFFFFFF,  // init
                true,                 // refin
                0xFFFFFFFFFFFFFFFF,  // xorout
                0xAE8B14860A799888,  // check
            );
            let our_result = checksum_with_params(custom_params, &data);
            let reference_result = RUST_CRC64_NVME.checksum(&data);
            prop_assert_eq!(
                our_result, reference_result,
                "CRC-64 custom params mismatch for {} bytes: our=0x{:016X}, ref=0x{:016X}",
                data.len(), our_result, reference_result
            );
        }
    }

    /// Feature: remove-crc-runtime-dependency, Property 2: Check Value Verification
    /// *For any* known CRC algorithm constant, computing the CRC of the byte sequence
    /// `b"123456789"` SHALL produce the documented check value from the CRC catalogue specification.
    /// **Validates: Requirements 3.2, 3.3, 3.4, 3.5**
    #[test]
    fn test_check_values_crc16() {
        use crate::crc16::consts::*;

        let test_cases: &[(&str, CrcParams, u64)] = &[
            ("CRC-16/ARC", CRC16_ARC, 0xBB3D),
            ("CRC-16/CDMA2000", CRC16_CDMA2000, 0x4C06),
            ("CRC-16/CMS", CRC16_CMS, 0xAEE7),
            ("CRC-16/DDS-110", CRC16_DDS_110, 0x9ECF),
            ("CRC-16/DECT-R", CRC16_DECT_R, 0x007E),
            ("CRC-16/DECT-X", CRC16_DECT_X, 0x007F),
            ("CRC-16/DNP", CRC16_DNP, 0xEA82),
            ("CRC-16/EN-13757", CRC16_EN_13757, 0xC2B7),
            ("CRC-16/GENIBUS", CRC16_GENIBUS, 0xD64E),
            ("CRC-16/GSM", CRC16_GSM, 0xCE3C),
            ("CRC-16/IBM-3740", CRC16_IBM_3740, 0x29B1),
            ("CRC-16/IBM-SDLC", CRC16_IBM_SDLC, 0x906E),
            ("CRC-16/ISO-IEC-14443-3-A", CRC16_ISO_IEC_14443_3_A, 0xBF05),
            ("CRC-16/KERMIT", CRC16_KERMIT, 0x2189),
            ("CRC-16/LJ1200", CRC16_LJ1200, 0xBDF4),
            ("CRC-16/M17", CRC16_M17, 0x772B),
            ("CRC-16/MAXIM-DOW", CRC16_MAXIM_DOW, 0x44C2),
            ("CRC-16/MCRF4XX", CRC16_MCRF4XX, 0x6F91),
            ("CRC-16/MODBUS", CRC16_MODBUS, 0x4B37),
            ("CRC-16/NRSC-5", CRC16_NRSC_5, 0xA066),
            ("CRC-16/OPENSAFETY-A", CRC16_OPENSAFETY_A, 0x5D38),
            ("CRC-16/OPENSAFETY-B", CRC16_OPENSAFETY_B, 0x20FE),
            ("CRC-16/PROFIBUS", CRC16_PROFIBUS, 0xA819),
            ("CRC-16/RIELLO", CRC16_RIELLO, 0x63D0),
            ("CRC-16/SPI-FUJITSU", CRC16_SPI_FUJITSU, 0xE5CC),
            ("CRC-16/T10-DIF", CRC16_T10_DIF, 0xD0DB),
            ("CRC-16/TELEDISK", CRC16_TELEDISK, 0x0FB3),
            ("CRC-16/TMS37157", CRC16_TMS37157, 0x26B1),
            ("CRC-16/UMTS", CRC16_UMTS, 0xFEE8),
            ("CRC-16/USB", CRC16_USB, 0xB4C8),
            ("CRC-16/XMODEM", CRC16_XMODEM, 0x31C3),
        ];

        for (name, params, expected_check) in test_cases {
            let result = checksum_with_params(*params, TEST_CHECK_STRING);
            assert_eq!(
                result, *expected_check,
                "{} check value mismatch: got 0x{:04X}, expected 0x{:04X}",
                name, result, expected_check
            );
        }
    }

    /// Feature: remove-crc-runtime-dependency, Property 2: Check Value Verification
    /// *For any* known CRC algorithm constant, computing the CRC of the byte sequence
    /// `b"123456789"` SHALL produce the documented check value from the CRC catalogue specification.
    /// **Validates: Requirements 3.2, 3.3, 3.4, 3.5**
    #[test]
    fn test_check_values_crc32() {
        use crate::crc32::consts::*;

        let test_cases: &[(&str, CrcParams, u64)] = &[
            ("CRC-32/AIXM", CRC32_AIXM, 0x3010BF7F),
            ("CRC-32/AUTOSAR", CRC32_AUTOSAR, 0x1697D06A),
            ("CRC-32/BASE91-D", CRC32_BASE91_D, 0x87315576),
            ("CRC-32/BZIP2", CRC32_BZIP2, 0xFC891918),
            ("CRC-32/CD-ROM-EDC", CRC32_CD_ROM_EDC, 0x6EC2EDC4),
            ("CRC-32/CKSUM", CRC32_CKSUM, 0x765E7680),
            ("CRC-32/ISCSI", CRC32_ISCSI, 0xE3069283),
            ("CRC-32/ISO-HDLC", CRC32_ISO_HDLC, 0xCBF43926),
            ("CRC-32/JAMCRC", CRC32_JAMCRC, 0x340BC6D9),
            ("CRC-32/MEF", CRC32_MEF, 0xD2C22F51),
            ("CRC-32/MPEG-2", CRC32_MPEG_2, 0x0376E6E7),
            ("CRC-32/XFER", CRC32_XFER, 0xBD0BE338),
        ];

        for (name, params, expected_check) in test_cases {
            let result = checksum_with_params(*params, TEST_CHECK_STRING);
            assert_eq!(
                result, *expected_check,
                "{} check value mismatch: got 0x{:08X}, expected 0x{:08X}",
                name, result, expected_check
            );
        }
    }

    /// Feature: remove-crc-runtime-dependency, Property 2: Check Value Verification
    /// *For any* known CRC algorithm constant, computing the CRC of the byte sequence
    /// `b"123456789"` SHALL produce the documented check value from the CRC catalogue specification.
    /// **Validates: Requirements 3.2, 3.3, 3.4, 3.5**
    #[test]
    fn test_check_values_crc64() {
        use crate::crc64::consts::*;

        let test_cases: &[(&str, CrcParams, u64)] = &[
            ("CRC-64/ECMA-182", CRC64_ECMA_182, 0x6C40DF5F0B497347),
            ("CRC-64/GO-ISO", CRC64_GO_ISO, 0xB90956C775A41001),
            ("CRC-64/MS", CRC64_MS, 0x75D4B74F024ECEEA),
            ("CRC-64/NVME", CRC64_NVME, 0xAE8B14860A799888),
            ("CRC-64/REDIS", CRC64_REDIS, 0xE9C6D914C4B8D9CA),
            ("CRC-64/WE", CRC64_WE, 0x62EC59E3F1A4F00A),
            ("CRC-64/XZ", CRC64_XZ, 0x995DC9BBDF1939FA),
        ];

        for (name, params, expected_check) in test_cases {
            let result = checksum_with_params(*params, TEST_CHECK_STRING);
            assert_eq!(
                result, *expected_check,
                "{} check value mismatch: got 0x{:016X}, expected 0x{:016X}",
                name, result, expected_check
            );
        }
    }
}
