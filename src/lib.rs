// Copyright 2025 Don MacAskill. Licensed under MIT or Apache-2.0.
// Future proofing for no_std support
#![cfg_attr(not(any(feature = "std", test)), no_std)]

//! `crc-turbo`
//! ===========
//!
//! Hardware-accelerated CRC calculation for
//! [all known CRC-5, CRC-8, CRC-16, CRC-31, CRC-32 and CRC-64 variants](https://reveng.sourceforge.io/crc-catalogue/all.htm)
//! using SIMD intrinsics which can exceed 100GiB/s for CRC-32 and 50GiB/s for CRC-64 on modern
//! systems.
//!
//! `crc-turbo` is a fork of [`crc-fast`](https://github.com/awesomized/crc-fast-rust) by Don
//! MacAskill, taken at its 1.10.0 release. The public API is `crc-fast`'s, so migrating is
//! `crc_fast::` → `crc_turbo::` plus the dependency line.
//!
//! # Other languages
//!
//! Supplies a C-compatible shared library for use with other non-Rust languages; see
//! `libcrc_turbo.h` in the repository.
//!
//! # Background
//!
//! The implementation is based on Intel's
//! [Fast CRC Computation for Generic Polynomials Using PCLMULQDQ Instruction](https://web.archive.org/web/20131224125630/https://www.intel.com/content/dam/www/public/us/en/documents/white-papers/fast-crc-computation-generic-polynomials-pclmulqdq-paper.pdf),
//! white paper though it folds 8-at-a-time, like other modern implementations, rather than the
//! 4-at-a-time as in Intel's paper.
//!
//! Works on `aarch64`, `x86_64`, and `x86` architectures, and is hardware-accelerated and optimized
//! for each architecture.
//!
//! Inspired by [`crc32fast`](https://crates.io/crates/crc32fast),
//! [`crc64fast`](https://crates.io/crates/crc64fast),
//! and [`crc64fast-nvme`](https://crates.io/crates/crc64fast-nvme), each of which only accelerates
//! a single, different CRC variant, and all of them were "reflected" variants.
//!
//! In contrast, this library accelerates _every known variant_ (and should accelerate any future
//! variants without changes), including all the "non-reflected" variants.
//!
//! # Usage
//!
//! ## Digest
//!
//! With the `digest` feature, implements digest 0.11's
//! [`DynDigest`](https://docs.rs/digest/0.11/digest/trait.DynDigest.html) trait for easier
//! integration with existing code; with the `digest-0-10` feature, digest 0.10's.
//!
//! ```rust
//! use crc_turbo::{Digest, CrcAlgorithm::Crc32IsoHdlc};
//!
//! let mut digest = Digest::new(Crc32IsoHdlc);
//! digest.update(b"1234");
//! digest.update(b"56789");
//! let checksum = digest.finalize();
//!
//! assert_eq!(checksum, 0xcbf43926);
//! ```
//!
//! ## Digest Write
//!
//! Implements the [std::io::Write](https://doc.rust-lang.org/std/io/trait.Write.html) trait for
//! easier integration with existing code.
//!
//! ```rust
//! use std::env;
//! use std::fs::File;
//! use crc_turbo::{Digest, CrcAlgorithm::Crc32IsoHdlc};
//!
//! // for example/test purposes only, use your own file path
//! let file_path = env::current_dir().expect("missing working dir").join("crc-check.txt");
//! let file_on_disk = file_path.to_str().unwrap();
//!
//! // actual usage
//! let mut digest = Digest::new(Crc32IsoHdlc);
//! let mut file = File::open(file_on_disk).unwrap();
//! std::io::copy(&mut file, &mut digest).unwrap();
//! let checksum = digest.finalize();
//!
//! assert_eq!(checksum, 0xcbf43926);
//! ```
//! ## checksum
//!```rust
//! use crc_turbo::{checksum, CrcAlgorithm::Crc32IsoHdlc};
//!
//! let checksum = checksum(Crc32IsoHdlc, b"123456789");
//!
//! assert_eq!(checksum, 0xcbf43926);
//! ```
//!
//! ## checksum_combine
//!```rust
//! use crc_turbo::{checksum, checksum_combine, CrcAlgorithm::Crc32IsoHdlc};
//!
//! let checksum_1 = checksum(Crc32IsoHdlc, b"1234");
//! let checksum_2 = checksum(Crc32IsoHdlc, b"56789");
//! let checksum = checksum_combine(Crc32IsoHdlc, checksum_1, checksum_2, 5);
//!
//! assert_eq!(checksum, 0xcbf43926);
//! ```
//!
//! ## checksum_file
//!```rust
//! use std::env;
//! use crc_turbo::{checksum_file, CrcAlgorithm::Crc32IsoHdlc};
//!
//! // for example/test purposes only, use your own file path
//! let file_path = env::current_dir().expect("missing working dir").join("crc-check.txt");
//! let file_on_disk = file_path.to_str().unwrap();
//!
//! let checksum = checksum_file(Crc32IsoHdlc, file_on_disk, None);
//!
//! assert_eq!(checksum.unwrap(), 0xcbf43926);
//! ```
//!
//! ## Custom CRC Parameters
//!
//! For cases where you need to use CRC variants not included in the predefined algorithms,
//! you can define custom CRC parameters using `CrcParams::new()` and use the `*_with_params` functions.
//!
//! ## checksum_with_params
//!```rust
//! use crc_turbo::{checksum_with_params, CrcParams};
//!
//! // Define custom CRC-32 parameters (equivalent to CRC-32/ISO-HDLC)
//! let custom_params = CrcParams::new(
//!     "CRC-32/CUSTOM",
//!     32,
//!     0x04c11db7,
//!     0xffffffff,
//!     true,
//!     0xffffffff,
//!     0xcbf43926,
//! );
//!
//! let checksum = checksum_with_params(custom_params, b"123456789");
//!
//! assert_eq!(checksum, 0xcbf43926);
//! ```
//!
//! # no_std Support
//!
//! Supports `no_std` environments. Use `default-features = false` in Cargo.toml.
//!
//! The kernels are the same as with `std`, and are chosen once, when the first CRC is computed.
//! On x86 and x86_64 targets built with SSE2, the choice reads the CPU's features from CPUID, as
//! it does with `std`. On aarch64 and 32-bit arm Linux and Android it reads them from the kernel,
//! as described below. On aarch64 elsewhere, and on 32-bit x86 without SSE2 (`i586`), it knows
//! only the features the build enabled, with `-C target-feature=+aes,+crc` for example, and on
//! 32-bit arm elsewhere it knows of none. A program that knows its CPU has more names them once at
//! start-up with [`assume_cpu_features`]; on Arm, [`CpuFeatures::from_id_aa64isar0`] and
//! [`CpuFeatures::from_id_isar5`] read them out of the CPU's ID registers. Other architectures,
//! Cortex-M, and big-endian 32-bit arm and aarch64 use the table-driven implementation. So do the
//! soft-float x86, x86_64 and aarch64 targets, such as `x86_64-unknown-none` and
//! `aarch64-unknown-none-softfloat`: their code may not use the vector registers, which every other
//! kernel needs.
//!
//! On aarch64 and 32-bit arm Linux and Android, a build without `std` opens `/proc/self/auxv`,
//! reads the CPU's features from it and closes it, with direct system calls and no libc. It does
//! so when the kernels are chosen: once for the process, except that threads computing the first
//! CRC at the same time on 32-bit arm may each read it. An aarch64 build that enables `aes`,
//! `crc` and `sha3` does not open the file. Where the file cannot be opened or read, as in a
//! sandbox that refuses it, the features the build enabled and the ones given to
//! [`assume_cpu_features`] are used. The `getauxval` feature calls libc's `getauxval` in place of
//! reading the file, for a program that links libc and runs where `/proc` is not available. With
//! `std` it changes nothing.
//!
//! On aarch64 Linux and Android, with and without `std`, the first CRC-32/ISCSI or CRC-32/ISO-HDLC
//! reads the first CPU's `MIDR_EL1` from sysfs, to give Arm Neoverse V2 its own plan. Without
//! `std` it does so with direct system calls, whichever features the build enables. Threads
//! computing that first CRC at the same time may each read it. Where the file cannot be opened or
//! read, and on other systems, the core is unknown and the general plan runs.
//!
//! Note: When using this library in a `no_std` environment, the final binary must provide:
//! - A `#[panic_handler]` (e.g., via the `panic-halt` crate)
//! - A `#[global_allocator]` if using the `alloc` feature

// Provide a panic handler for no_std library checks, under the `panic-handler` feature
#[cfg(all(
    feature = "panic-handler",
    not(feature = "std"),
    not(test),
    not(doctest)
))]
#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    loop {}
}

// Provide a global allocator for no_std + alloc library checks, under the `panic-handler` feature
#[cfg(all(
    feature = "panic-handler",
    feature = "alloc",
    not(feature = "std"),
    not(test),
    not(doctest)
))]
#[global_allocator]
static ALLOCATOR: StubAllocator = StubAllocator;

#[cfg(all(
    feature = "panic-handler",
    feature = "alloc",
    not(feature = "std"),
    not(test),
    not(doctest)
))]
struct StubAllocator;

#[cfg(all(
    feature = "panic-handler",
    feature = "alloc",
    not(feature = "std"),
    not(test),
    not(doctest)
))]
unsafe impl core::alloc::GlobalAlloc for StubAllocator {
    unsafe fn alloc(&self, _layout: core::alloc::Layout) -> *mut u8 {
        core::ptr::null_mut()
    }
    unsafe fn dealloc(&self, _ptr: *mut u8, _layout: core::alloc::Layout) {}
}

use crate::crc16::consts::{
    CRC16_ARC, CRC16_CDMA2000, CRC16_CMS, CRC16_DDS_110, CRC16_DECT_R, CRC16_DECT_X, CRC16_DNP,
    CRC16_EN_13757, CRC16_GENIBUS, CRC16_GSM, CRC16_IBM_3740, CRC16_IBM_SDLC,
    CRC16_ISO_IEC_14443_3_A, CRC16_KERMIT, CRC16_LJ1200, CRC16_M17, CRC16_MAXIM_DOW, CRC16_MCRF4XX,
    CRC16_MODBUS, CRC16_NRSC_5, CRC16_OPENSAFETY_A, CRC16_OPENSAFETY_B, CRC16_PROFIBUS,
    CRC16_RIELLO, CRC16_SPI_FUJITSU, CRC16_T10_DIF, CRC16_TELEDISK, CRC16_TMS37157, CRC16_UMTS,
    CRC16_USB, CRC16_XMODEM,
};

#[cfg(feature = "narrow-widths")]
use crate::crc31::consts::CRC31_PHILIPS;

#[cfg(feature = "narrow-widths")]
use crate::crc5::consts::{CRC5_EPC_C1G2, CRC5_G_704, CRC5_USB};

#[cfg(feature = "narrow-widths")]
use crate::crc8::consts::{
    CRC8_AUTOSAR, CRC8_BLUETOOTH, CRC8_CDMA2000, CRC8_DARC, CRC8_DVB_S2, CRC8_GSM_A, CRC8_GSM_B,
    CRC8_HITAG, CRC8_I_432_1, CRC8_I_CODE, CRC8_LTE, CRC8_MAXIM_DOW, CRC8_MIFARE_MAD, CRC8_NRSC_5,
    CRC8_OPENSAFETY, CRC8_ROHC, CRC8_SAE_J1850, CRC8_SMBUS, CRC8_TECH_3250, CRC8_WCDMA,
};

use crate::crc32::consts::{
    CRC32_AIXM, CRC32_AUTOSAR, CRC32_BASE91_D, CRC32_BZIP2, CRC32_CD_ROM_EDC, CRC32_CKSUM,
    CRC32_ISCSI, CRC32_ISO_HDLC, CRC32_JAMCRC, CRC32_MEF, CRC32_MPEG_2, CRC32_XFER,
};

#[cfg(any(
    crc_turbo_arch = "x86",
    crc_turbo_arch = "x86_64",
    crc_turbo_arch = "aarch64"
))]
use crate::crc32::fusion;

use crate::crc64::consts::{
    CRC64_ECMA_182, CRC64_GO_ISO, CRC64_MS, CRC64_NVME, CRC64_REDIS, CRC64_WE, CRC64_XZ,
};
use crate::structs::Calculator;
use crate::traits::CrcCalculator;
#[cfg(feature = "digest")]
use digest::DynDigest;
#[cfg(feature = "digest")]
use digest::InvalidBufferSize;

#[cfg(all(
    feature = "alloc",
    any(
        crc_turbo_arch = "x86",
        crc_turbo_arch = "x86_64",
        crc_turbo_arch = "aarch64",
        crc_turbo_arm_kernels
    )
))]
use crate::feature_detection::get_arch_ops;
#[cfg(feature = "std")]
use std::fs::File;
#[cfg(feature = "std")]
use std::io::{Read, Write};

#[cfg(all(feature = "alloc", not(feature = "std")))]
extern crate alloc;
#[cfg(all(any(feature = "digest", feature = "digest-0-10"), not(feature = "std")))]
use alloc::boxed::Box;
#[cfg(all(feature = "alloc", not(feature = "std")))]
use alloc::string::String;

mod algorithm;
mod arch;
/// The table generators, for the `generate-tables` tool. Not part of the API.
#[doc(hidden)]
pub mod __tables {
    pub use crate::arch::software::{generate_table_u16, generate_table_u32, generate_table_u64};
}
mod cache;
mod combine;
pub use combine::CrcCombine;
pub use error::CrcError;
pub use feature_detection::{assume_cpu_features, CpuFeatures, TIER_ENV};
mod consts;
mod crc16;
#[cfg(feature = "narrow-widths")]
mod crc31;
mod crc32;
#[cfg(feature = "narrow-widths")]
mod crc5;
mod crc64;
#[cfg(feature = "narrow-widths")]
mod crc8;
mod enums;
mod error;
mod feature_detection;
#[cfg(feature = "ffi")]
mod ffi;
mod generate;
// Used where a build without `std` has kernels to select or tables to make on first use.
#[cfg(any(not(feature = "std"), test))]
#[allow(dead_code)]
mod once;
mod structs;
#[cfg(not(feature = "generated-tables"))]
mod tables;
mod test;
mod traits;

/// Supported CRC-5, CRC-8, CRC-16, CRC-31, CRC-32, and CRC-64 variants
///
/// More may be added in a minor release, so a `match` on it needs a wildcard arm. The CRC-5, CRC-8
/// and CRC-31 variants exist with the `narrow-widths` feature, which is a default feature.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CrcAlgorithm {
    /// Generic custom CRC variant that works with any supported width (5, 8, 16, 31, 32, 64).
    /// The actual width is determined by the `width` field in `CrcParams`.
    CrcCustom,
    Crc16Arc,
    Crc16Cdma2000,
    Crc16Cms,
    Crc16Dds110,
    Crc16DectR,
    Crc16DectX,
    Crc16Dnp,
    Crc16En13757,
    Crc16Genibus,
    Crc16Gsm,
    Crc16Ibm3740,
    Crc16IbmSdlc,
    Crc16IsoIec144433A,
    Crc16Kermit,
    Crc16Lj1200,
    Crc16M17,
    Crc16MaximDow,
    Crc16Mcrf4xx,
    Crc16Modbus,
    Crc16Nrsc5,
    Crc16OpensafetyA,
    Crc16OpensafetyB,
    Crc16Profibus,
    Crc16Riello,
    Crc16SpiFujitsu,
    Crc16T10Dif,
    Crc16Teledisk,
    Crc16Tms37157,
    Crc16Umts,
    Crc16Usb,
    Crc16Xmodem,
    Crc32Aixm,
    Crc32Autosar,
    Crc32Base91D,
    Crc32Bzip2,
    Crc32CdRomEdc,
    Crc32Cksum,
    Crc32Iscsi,
    Crc32IsoHdlc,
    Crc32Jamcrc,
    Crc32Mef,
    Crc32Mpeg2,
    Crc32Xfer,
    Crc64Ecma182,
    Crc64GoIso,
    Crc64Ms,
    Crc64Nvme,
    Crc64Redis,
    Crc64We,
    Crc64Xz,
    // The feature-gated widths follow, so that the other variants have the same numbers with
    // and without `narrow-widths`.
    #[cfg(feature = "narrow-widths")]
    Crc5Usb,
    #[cfg(feature = "narrow-widths")]
    Crc5EpcC1G2,
    #[cfg(feature = "narrow-widths")]
    Crc5G704,
    #[cfg(feature = "narrow-widths")]
    Crc8Smbus,
    #[cfg(feature = "narrow-widths")]
    Crc8I4321,
    #[cfg(feature = "narrow-widths")]
    Crc8Rohc,
    #[cfg(feature = "narrow-widths")]
    Crc8GsmA,
    #[cfg(feature = "narrow-widths")]
    Crc8MifareMad,
    #[cfg(feature = "narrow-widths")]
    Crc8ICode,
    #[cfg(feature = "narrow-widths")]
    Crc8Hitag,
    #[cfg(feature = "narrow-widths")]
    Crc8SaeJ1850,
    #[cfg(feature = "narrow-widths")]
    Crc8Tech3250,
    #[cfg(feature = "narrow-widths")]
    Crc8Opensafety,
    #[cfg(feature = "narrow-widths")]
    Crc8Autosar,
    #[cfg(feature = "narrow-widths")]
    Crc8MaximDow,
    #[cfg(feature = "narrow-widths")]
    Crc8Nrsc5,
    #[cfg(feature = "narrow-widths")]
    Crc8Darc,
    #[cfg(feature = "narrow-widths")]
    Crc8GsmB,
    #[cfg(feature = "narrow-widths")]
    Crc8Lte,
    #[cfg(feature = "narrow-widths")]
    Crc8Wcdma,
    #[cfg(feature = "narrow-widths")]
    Crc8Cdma2000,
    #[cfg(feature = "narrow-widths")]
    Crc8Bluetooth,
    #[cfg(feature = "narrow-widths")]
    Crc8DvbS2,
    #[cfg(feature = "narrow-widths")]
    Crc31Philips,
}

/// Internal storage for CRC folding keys that can accommodate different array sizes.
/// This enum allows future expansion to support larger folding distances while maintaining
/// backwards compatibility with existing const definitions.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum CrcKeysStorage {
    /// Current 23-key format for existing algorithms (supports up to 256-byte folding distances)
    KeysFold256([u64; 23]),
    /// Future 25-key format for potential expanded folding distances (testing purposes only)
    #[doc(hidden)]
    KeysFutureTest([u64; 25]),
}

impl CrcKeysStorage {
    /// Safe key access with bounds checking. Returns 0 for out-of-bounds indices.
    #[inline(always)]
    const fn get_key(self, index: usize) -> u64 {
        match self {
            CrcKeysStorage::KeysFold256(keys) => {
                if index < 23 {
                    keys[index]
                } else {
                    0
                }
            }
            CrcKeysStorage::KeysFutureTest(keys) => {
                if index < 25 {
                    keys[index]
                } else {
                    0
                }
            }
        }
    }

    /// The first 23 keys, borrowed: what the fold kernels read.
    #[cfg_attr(
        not(any(
            crc_turbo_arch = "x86",
            crc_turbo_arch = "x86_64",
            crc_turbo_arch = "aarch64",
            crc_turbo_arm_kernels
        )),
        allow(dead_code)
    )]
    #[inline(always)]
    pub(crate) fn fold_keys(&self) -> &[u64; 23] {
        match self {
            CrcKeysStorage::KeysFold256(keys) => keys,
            CrcKeysStorage::KeysFutureTest(keys) => keys.first_chunk().unwrap_or(&[0; 23]),
        }
    }

    /// Returns the number of keys available in this storage variant.
    #[inline(always)]
    const fn key_count(self) -> usize {
        match self {
            CrcKeysStorage::KeysFold256(_) => 23,
            CrcKeysStorage::KeysFutureTest(_) => 25,
        }
    }

    /// Const constructor for 23-key arrays (current format).
    #[inline(always)]
    const fn from_keys_fold_256(keys: [u64; 23]) -> Self {
        CrcKeysStorage::KeysFold256(keys)
    }

    /// Const constructor for 25-key arrays (future expansion testing).
    #[inline(always)]
    #[allow(dead_code)] // Reserved for future expansion
    const fn from_keys_fold_future_test(keys: [u64; 25]) -> Self {
        CrcKeysStorage::KeysFutureTest(keys)
    }

    /// Extracts keys as a [u64; 23] array for FFI compatibility.
    /// For variants with more than 23 keys, only the first 23 are returned.
    /// For variants with fewer keys, remaining slots are filled with 0.
    #[inline(always)]
    pub const fn to_keys_array_23(self) -> [u64; 23] {
        match self {
            CrcKeysStorage::KeysFold256(keys) => keys,
            CrcKeysStorage::KeysFutureTest(keys) => {
                let mut result = [0u64; 23];
                let mut i = 0;
                while i < 23 {
                    result[i] = keys[i];
                    i += 1;
                }
                result
            }
        }
    }
}

// Implement PartialEq between CrcKeysStorage and [u64; 23] for test compatibility
impl PartialEq<[u64; 23]> for CrcKeysStorage {
    fn eq(&self, other: &[u64; 23]) -> bool {
        self.to_keys_array_23() == *other
    }
}

impl PartialEq<CrcKeysStorage> for [u64; 23] {
    fn eq(&self, other: &CrcKeysStorage) -> bool {
        *self == other.to_keys_array_23()
    }
}

/// Parameters for CRC computation, including polynomial, initial value, and other settings.
///
/// Build these with [`CrcParams::new`] or [`CrcParams::try_new`], or take a built-in set, and
/// pass them on unmodified. The fields are public, but they are not checked again when a
/// checksum is computed: the folding keys, the software table and the field values must agree,
/// and only the constructors make them agree. A set whose fields were edited afterwards (for
/// example `width` set to a value other than 5, 8, 16, 31, 32 or 64, or `poly` changed without new keys)
/// can panic or give results that differ between CPUs. This is by design, so that checksumming
/// pays for no validation.
///
/// The struct is `#[non_exhaustive]`: outside this crate it is built by [`CrcParams::new`],
/// [`CrcParams::try_new`] or, for a constant, [`CrcParams::with_keys`], not by a struct literal.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct CrcParams {
    pub algorithm: CrcAlgorithm,
    pub name: &'static str,
    /// The CRC width in bits: 5, 8, 16, 31, 32 or 64. Set by the constructors; changing it afterwards, in
    /// particular to any other value, can panic or give CPU-dependent results.
    pub width: u8,
    pub poly: u64,
    pub init: u64,
    /// The init value in "algorithm form" for the SIMD implementation.
    ///
    /// For most CRC variants, this equals `init`. However, for reflected variants with
    /// non-symmetric init values (e.g., CRC-16/ISO-IEC-14443-3-A with init=0xC6C6), this
    /// stores the init value bit-reversed within the CRC's width. This avoids runtime
    /// bit-reversal on every update() call, which would otherwise be needed because the
    /// SIMD algorithm operates on data in a different bit order than the catalog
    /// specification.
    ///
    /// Examples:
    /// - CRC-16/IBM-SDLC: init=0xFFFF, init_algorithm=0xFFFF (symmetric)
    /// - CRC-16/ISO-IEC-14443-3-A: init=0xC6C6, init_algorithm=0x6363 (0xC6C6.reverse_bits())
    pub init_algorithm: u64,
    pub refin: bool,
    pub refout: bool,
    pub xorout: u64,
    pub check: u64,
    pub keys: CrcKeysStorage,
}

/// The calculator of a built-in algorithm: the dispatching one where an accelerated path exists,
/// else the algorithm's own software calculator, which links its table alone.
macro_rules! calculator {
    ($alg:ident) => {{
        #[cfg(any(
            crc_turbo_arch = "x86",
            crc_turbo_arch = "x86_64",
            crc_turbo_arch = "aarch64",
            crc_turbo_arm_kernels
        ))]
        let calculator = Calculator::calculate as CalculatorFn;
        #[cfg(not(any(
            crc_turbo_arch = "x86",
            crc_turbo_arch = "x86_64",
            crc_turbo_arch = "aarch64",
            crc_turbo_arm_kernels
        )))]
        let calculator = crate::arch::software::calc::$alg as CalculatorFn;
        calculator
    }};
}

/// A built-in parameter set where the kernels read it: aligned to a power of two no smaller
/// than itself, so it never spans a page boundary and no load from it is split across two
/// pages. Left to the linker, the statics are packed 8-byte aligned one after another, and the
/// one that lands across a page takes a split load on every key pair the fold reads from the far
/// side. On an Apple M5 Max (16 KiB pages) that was CRC-64/MS in one build: 3.7 GB/s at 64
/// bytes and 11.7 at 192, against 17 and 48 for CRC-64/XZ, with the same code running.
#[repr(align(512))]
struct PageSafeParams(CrcParams);

const _: () = assert!(size_of::<CrcParams>() <= align_of::<PageSafeParams>());

/// The `&'static CrcParams` the kernels get for a built-in constant; see [`PageSafeParams`].
macro_rules! page_safe {
    ($params:path) => {{
        static PARAMS: PageSafeParams = PageSafeParams($params);
        &PARAMS.0
    }};
}

/// Runs a built-in algorithm's calculator; see [`calculator!`]. A built-in constant, written
/// `&CONST`, is handed over from a [`page_safe!`] copy.
macro_rules! calculate {
    ($alg:ident, $state:expr, $data:expr, & $params:path $(,)?) => {
        calculate!($alg, $state, $data, page_safe!($params))
    };
    ($alg:ident, $state:expr, $data:expr, $params:expr $(,)?) => {{
        #[cfg(any(
            crc_turbo_arch = "x86",
            crc_turbo_arch = "x86_64",
            crc_turbo_arch = "aarch64",
            crc_turbo_arm_kernels
        ))]
        let crc = Calculator::calculate($state, $data, $params);
        #[cfg(not(any(
            crc_turbo_arch = "x86",
            crc_turbo_arch = "x86_64",
            crc_turbo_arch = "aarch64",
            crc_turbo_arm_kernels
        )))]
        let crc = crate::arch::software::calc::$alg($state, $data, $params);
        crc
    }};
}

/// Type alias for a function pointer that represents a CRC calculation function.
///
/// The function takes the following parameters:
/// - `state`: The current state of the CRC computation.
/// - `data`: A slice of bytes to be processed.
/// - `params`: The parameters for the CRC computation, such as polynomial, initial value, etc.
///
/// The function returns the updated state after processing the data.
///
/// Note: CrcParams is passed by reference to avoid copying the large struct (200+ bytes)
/// which causes significant overhead for small data sizes.
type CalculatorFn = fn(
    u64,        // state
    &[u8],      // data
    &CrcParams, // CRC implementation parameters
) -> u64;

/// The calculator for custom parameters.
///
/// The accelerated tiers hold a reflected CRC-64's polynomial and Barrett constant in 64 bits, with
/// the lowest term of each implied to be 1. A polynomial without an `x^0` term, which no catalogued
/// CRC has, does not fit that form and takes the table path. Chosen here, once, so neither the
/// kernels nor the built-in algorithms pay for the check.
#[inline(always)]
fn custom_calculator(params: &CrcParams) -> CalculatorFn {
    if params.width == 64 && params.refin && params.poly & 1 == 0 {
        arch::software::update
    } else {
        Calculator::calculate
    }
}

/// Represents a CRC Digest, which is used to compute CRC checksums.
///
/// The `Digest` struct maintains the state of the CRC computation, including
/// the current state, the amount of data processed, the CRC parameters, and
/// the calculator function used to perform the CRC calculation.
#[derive(Copy, Clone, Debug)]
pub struct Digest {
    /// The current state of the CRC computation.
    state: u64,

    /// The total amount of data processed so far.
    amount: u64,

    /// The shift of the bytes `amount` lost by wrapping, `x^(8 * 2^64)` modulo the polynomial for
    /// each wrap, which a digest used as a suffix applies besides `amount`'s own.
    wrapped: u64,

    /// The parameters for the CRC computation, such as polynomial, initial value, etc.
    params: CrcParams,

    /// The function used to perform the CRC calculation.
    calculator: CalculatorFn,
}

/// Implements one major version's `DynDigest` for [`Digest`]. digest 0.10 and 0.11 declare the
/// same methods; only the trait and its error type differ.
#[cfg(any(feature = "digest", feature = "digest-0-10"))]
macro_rules! impl_dyn_digest {
    ($dyn_digest:path, $invalid_buffer_size:path) => {
        impl $dyn_digest for Digest {
            #[inline(always)]
            fn update(&mut self, data: &[u8]) {
                self.update(data);
            }

            #[inline(always)]
            fn finalize_into(self, buf: &mut [u8]) -> Result<(), $invalid_buffer_size> {
                if buf.len() != <Self as $dyn_digest>::output_size(&self) {
                    return Err($invalid_buffer_size);
                }

                let result = self.finalize();
                let be_bytes = result.to_be_bytes();
                let start = 8 - <Self as $dyn_digest>::output_size(&self);
                buf.copy_from_slice(&be_bytes[start..]);

                Ok(())
            }

            #[inline(always)]
            fn finalize_into_reset(&mut self, out: &mut [u8]) -> Result<(), $invalid_buffer_size> {
                if out.len() != <Self as $dyn_digest>::output_size(&self) {
                    return Err($invalid_buffer_size);
                }
                let result = self.finalize();
                self.reset();
                let be_bytes = result.to_be_bytes();
                let start = 8 - <Self as $dyn_digest>::output_size(&self);
                out.copy_from_slice(&be_bytes[start..]);
                Ok(())
            }

            #[inline(always)]
            fn reset(&mut self) {
                self.reset();
            }

            #[inline(always)]
            fn output_size(&self) -> usize {
                (self.params.width as usize).div_ceil(8)
            }

            fn box_clone(&self) -> Box<dyn $dyn_digest> {
                Box::new(*self)
            }
        }
    };
}

#[cfg(feature = "digest")]
impl_dyn_digest!(DynDigest, InvalidBufferSize);

// digest 0.10's `DynDigest`, under the `digest-0-10` feature.
#[cfg(feature = "digest-0-10")]
impl_dyn_digest!(digest_0_10::DynDigest, digest_0_10::InvalidBufferSize);

impl Digest {
    /// Creates a new `Digest` instance for the specified CRC algorithm.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use crc_turbo::{Digest, CrcAlgorithm::Crc32IsoHdlc};
    ///
    /// let mut digest = Digest::new(Crc32IsoHdlc);
    /// digest.update(b"123456789");
    /// let checksum = digest.finalize();
    ///
    /// assert_eq!(checksum, 0xcbf43926);
    /// ```
    ///
    /// # Panics
    ///
    /// For the `Custom` algorithms, which need [`Digest::new_with_params`];
    /// [`Digest::try_new`] returns the error instead.
    #[inline(always)]
    pub fn new(algorithm: CrcAlgorithm) -> Self {
        let (calculator, params) = get_calculator_params(algorithm);

        Self {
            state: params.init_algorithm,
            amount: 0,
            wrapped: combine::NO_WRAP,
            params,
            calculator,
        }
    }

    /// [`Digest::new`] that returns [`CrcError::MissingParams`] for the `Custom` algorithms
    /// instead of panicking.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use crc_turbo::{CrcAlgorithm, CrcError, Digest};
    ///
    /// assert!(Digest::try_new(CrcAlgorithm::Crc32IsoHdlc).is_ok());
    /// assert_eq!(
    ///     Digest::try_new(CrcAlgorithm::CrcCustom).unwrap_err(),
    ///     CrcError::MissingParams(CrcAlgorithm::CrcCustom)
    /// );
    /// ```
    #[inline]
    pub fn try_new(algorithm: CrcAlgorithm) -> Result<Self, CrcError> {
        let (calculator, params) = try_get_calculator_params(algorithm)?;

        Ok(Self {
            state: params.init_algorithm,
            amount: 0,
            wrapped: combine::NO_WRAP,
            params,
            calculator,
        })
    }

    /// [`Digest::new_with_init_state`] that returns [`CrcError::MissingParams`] for the `Custom`
    /// algorithms instead of panicking. Bits of `init_state` at or above the algorithm's width are
    /// ignored.
    #[inline]
    pub fn try_new_with_init_state(
        algorithm: CrcAlgorithm,
        init_state: u64,
    ) -> Result<Self, CrcError> {
        let (calculator, params) = try_get_calculator_params(algorithm)?;

        Ok(Self {
            state: init_state & combine::mask(params.width),
            amount: 0,
            wrapped: combine::NO_WRAP,
            params,
            calculator,
        })
    }

    /// Creates a new `Digest` instance for the specified CRC algorithm with a custom initial state.
    ///
    /// Bits of `init_state` at or above the algorithm's width are ignored.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use crc_turbo::{Digest, CrcAlgorithm::Crc32IsoHdlc};
    ///
    /// // CRC-32/ISO-HDLC with initial state of 0x00000000, instead of the default initial state
    /// // of 0xffffffff,
    /// let mut digest = Digest::new_with_init_state(Crc32IsoHdlc, 0x00000000);
    /// digest.update(b"123456789");
    /// let checksum = digest.finalize();
    ///
    /// // different initial state, so checksum will be different
    /// assert_eq!(checksum, 0xd202d277);
    ///
    /// let mut digest = Digest::new_with_init_state(Crc32IsoHdlc, 0xffffffff);
    /// digest.update(b"123456789");
    /// let checksum = digest.finalize();
    ///
    /// // same initial state as the default, so checksum will be the same
    /// assert_eq!(checksum, 0xcbf43926);
    /// ```
    ///
    /// # Panics
    ///
    /// For the `Custom` algorithms, which need [`Digest::new_with_params`];
    /// [`Digest::try_new_with_init_state`] returns the error instead.
    #[inline(always)]
    pub fn new_with_init_state(algorithm: CrcAlgorithm, init_state: u64) -> Self {
        let (calculator, params) = get_calculator_params(algorithm);

        Self {
            state: init_state & combine::mask(params.width),
            amount: 0,
            wrapped: combine::NO_WRAP,
            params,
            calculator,
        }
    }

    /// Creates a new `Digest` instance with custom CRC parameters.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use crc_turbo::{Digest, CrcParams};
    ///
    /// // Define custom CRC-32 parameters (equivalent to CRC-32/ISO-HDLC)
    /// let custom_params = CrcParams::new(
    ///     "CRC-32/CUSTOM",
    ///     32,
    ///     0x04c11db7,
    ///     0xffffffff,
    ///     true,
    ///     0xffffffff,
    ///     0xcbf43926,
    /// );
    ///
    /// let mut digest = Digest::new_with_params(custom_params);
    /// digest.update(b"123456789");
    /// let checksum = digest.finalize();
    ///
    /// assert_eq!(checksum, 0xcbf43926);
    /// ```
    ///
    /// `params` must come from [`CrcParams::new`] or [`CrcParams::try_new`] (or be a built-in
    /// set), unmodified: the fields are not validated here, and edited fields can panic or give
    /// CPU-dependent results. See [`CrcParams`].
    #[inline(always)]
    pub fn new_with_params(params: CrcParams) -> Self {
        let calculator = custom_calculator(&params);

        Self {
            state: params.init_algorithm,
            amount: 0,
            wrapped: combine::NO_WRAP,
            params,
            calculator,
        }
    }

    /// Updates the CRC state with the given data.
    ///
    /// The byte count [`Digest::get_amount`] reports wraps modulo 2^64 if it overflows.
    #[inline(always)]
    pub fn update(&mut self, data: &[u8]) {
        self.state = (self.calculator)(self.state, data, &self.params);

        let (amount, wraps) = self.amount.overflowing_add(data.len() as u64);
        self.amount = amount;
        if wraps {
            self.wrapped =
                combine::wrapped_shift(self.wrapped, combine::NO_WRAP, true, &self.params);
        }
    }

    /// Finalizes the CRC computation and returns the result.
    #[inline(always)]
    pub fn finalize(&self) -> u64 {
        self.state ^ self.params.xorout
    }

    /// Finalizes the CRC computation, resets the state, and returns the result.
    #[inline(always)]
    pub fn finalize_reset(&mut self) -> u64 {
        let result = self.finalize();
        self.reset();

        result
    }

    /// Resets the CRC state to its initial value.
    #[inline(always)]
    pub fn reset(&mut self) {
        self.state = self.params.init_algorithm;
        self.amount = 0;
        self.wrapped = combine::NO_WRAP;
    }

    /// Combines the CRC state with a second `Digest` instance.
    ///
    /// The checksum depends on how many bytes `other` has processed, all of which are counted. The
    /// count [`Digest::get_amount`] reports wraps modulo 2^64 if the sum overflows; the digest
    /// keeps what the wrap loses, so the checksum stays correct, and so does that of a later
    /// combine with this digest as `other`.
    #[inline(always)]
    pub fn combine(&mut self, other: &Self) {
        let (amount, wraps) = self.amount.overflowing_add(other.amount);
        self.amount = amount;
        let other_crc = other.finalize();

        if wraps || other.wrapped != combine::NO_WRAP {
            self.wrapped = combine::wrapped_shift(self.wrapped, other.wrapped, wraps, &self.params);
        }
        if other.wrapped != combine::NO_WRAP {
            self.state = combine::checksums_past_wrap(
                self.state ^ self.params.xorout,
                other_crc,
                other.amount,
                other.wrapped,
                &self.params,
            ) ^ self.params.xorout;
            return;
        }

        // note the xorout for the input, since it's already been applied so it has to be removed,
        // and then re-adding it on the final output
        self.state = combine::checksums(
            self.state ^ self.params.xorout,
            other_crc,
            other.amount,
            &self.params,
        ) ^ self.params.xorout;
    }

    /// Gets the amount of data processed so far, in bytes modulo 2^64
    #[inline(always)]
    pub fn get_amount(&self) -> u64 {
        self.amount
    }

    /// Gets the current CRC state.
    ///
    /// # Examples
    /// ```rust
    /// use crc_turbo::{Digest, CrcAlgorithm::Crc32IsoHdlc};
    ///
    /// let mut digest = Digest::new(Crc32IsoHdlc);
    /// digest.update(b"123456789");
    /// let state = digest.get_state();
    ///
    /// // non-finalized state, so it won't match the final checksum
    /// assert_eq!(state, 0x340bc6d9);
    ///
    /// // finalized state will match the checksum
    /// assert_eq!(digest.finalize(), 0xcbf43926);
    /// ```
    #[inline(always)]
    pub fn get_state(&self) -> u64 {
        self.state
    }
}

/// How many of the leading buffers of these lengths have a total that fits a `usize`, and that
/// total. A list may name the same memory many times, so the whole of it need not fit.
#[cfg(feature = "std")]
#[inline(always)]
fn countable_buffers(lengths: impl Iterator<Item = usize>) -> (usize, usize) {
    let mut count = 0;
    let mut total = 0usize;
    for length in lengths {
        let Some(sum) = total.checked_add(length) else {
            break;
        };
        total = sum;
        count += 1;
    }

    (count, total)
}

#[cfg(feature = "std")]
impl Write for Digest {
    #[inline(always)]
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.update(buf);
        Ok(buf.len())
    }

    #[inline(always)]
    fn write_vectored(&mut self, bufs: &[std::io::IoSlice<'_>]) -> std::io::Result<usize> {
        // Only the buffers the returned count covers are hashed.
        let (count, len) = countable_buffers(bufs.iter().map(|buf| buf.len()));
        for buf in &bufs[..count] {
            self.update(buf);
        }

        Ok(len)
    }

    #[inline(always)]
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }

    #[inline(always)]
    fn write_all(&mut self, buf: &[u8]) -> std::io::Result<()> {
        self.update(buf);

        Ok(())
    }
}

/// [`checksum`] that returns [`CrcError::MissingParams`] for the `Custom` algorithms instead of
/// panicking.
///
/// # Examples
///
/// ```rust
/// use crc_turbo::{try_checksum, CrcAlgorithm, CrcError};
///
/// assert_eq!(try_checksum(CrcAlgorithm::Crc32IsoHdlc, b"123456789"), Ok(0xcbf43926));
/// assert_eq!(
///     try_checksum(CrcAlgorithm::CrcCustom, b"123456789"),
///     Err(CrcError::MissingParams(CrcAlgorithm::CrcCustom))
/// );
/// ```
#[inline]
pub fn try_checksum(algorithm: CrcAlgorithm, buf: &[u8]) -> Result<u64, CrcError> {
    if algorithm.needs_params() {
        return Err(CrcError::MissingParams(algorithm));
    }
    Ok(checksum(algorithm, buf))
}

/// Computes the CRC checksum for the given data using the specified algorithm.
///
///```rust
/// use crc_turbo::{checksum, CrcAlgorithm::Crc32IsoHdlc};
/// let checksum = checksum(Crc32IsoHdlc, b"123456789");
///
/// assert_eq!(checksum, 0xcbf43926);
/// ```
///
/// # Panics
///
/// For the `Custom` algorithms, which need [`checksum_with_params`]; [`try_checksum`] returns
/// the error instead.
#[inline(always)]
pub fn checksum(algorithm: CrcAlgorithm, buf: &[u8]) -> u64 {
    // The two CRC-32 algorithms with fusion kernels are peeled off here, so that a call naming
    // one of them is its entry point inlined at the call site, whatever the compiler decides
    // for the whole table. On a Xeon Platinum 8375C that took CRC-32/ISCSI at 64 bytes from
    // 1.42x to 1.88x of 1.11.0's speed. CRC-64/NVME's arm is the same code either way and
    // timed the same peeled or not, so it stays in the table.
    match algorithm {
        CrcAlgorithm::Crc32Iscsi => crc32_iscsi(buf) as u64,
        CrcAlgorithm::Crc32IsoHdlc => crc32_iso_hdlc_checksum(buf),
        _ => checksum_by_table(algorithm, buf),
    }
}

/// [`checksum`] for every algorithm, by one match, inlined so that a constant algorithm leaves
/// only its own arm.
#[inline]
fn checksum_by_table(algorithm: CrcAlgorithm, buf: &[u8]) -> u64 {
    // avoid using get_calculator_params() here to reduce overhead for small data sizes
    match algorithm {
        CrcAlgorithm::Crc16Arc => {
            calculate!(Crc16Arc, CRC16_ARC.init, buf, &CRC16_ARC) ^ CRC16_ARC.xorout
        }
        CrcAlgorithm::Crc16Cdma2000 => {
            calculate!(Crc16Cdma2000, CRC16_CDMA2000.init, buf, &CRC16_CDMA2000)
                ^ CRC16_CDMA2000.xorout
        }
        CrcAlgorithm::Crc16Cms => {
            calculate!(Crc16Cms, CRC16_CMS.init, buf, &CRC16_CMS) ^ CRC16_CMS.xorout
        }
        CrcAlgorithm::Crc16Dds110 => {
            calculate!(Crc16Dds110, CRC16_DDS_110.init, buf, &CRC16_DDS_110) ^ CRC16_DDS_110.xorout
        }
        CrcAlgorithm::Crc16DectR => {
            calculate!(Crc16DectR, CRC16_DECT_R.init, buf, &CRC16_DECT_R) ^ CRC16_DECT_R.xorout
        }
        CrcAlgorithm::Crc16DectX => {
            calculate!(Crc16DectX, CRC16_DECT_X.init, buf, &CRC16_DECT_X) ^ CRC16_DECT_X.xorout
        }
        CrcAlgorithm::Crc16Dnp => {
            calculate!(Crc16Dnp, CRC16_DNP.init, buf, &CRC16_DNP) ^ CRC16_DNP.xorout
        }
        CrcAlgorithm::Crc16En13757 => {
            calculate!(Crc16En13757, CRC16_EN_13757.init, buf, &CRC16_EN_13757)
                ^ CRC16_EN_13757.xorout
        }
        CrcAlgorithm::Crc16Genibus => {
            calculate!(Crc16Genibus, CRC16_GENIBUS.init, buf, &CRC16_GENIBUS) ^ CRC16_GENIBUS.xorout
        }
        CrcAlgorithm::Crc16Gsm => {
            calculate!(Crc16Gsm, CRC16_GSM.init, buf, &CRC16_GSM) ^ CRC16_GSM.xorout
        }
        CrcAlgorithm::Crc16Ibm3740 => {
            calculate!(Crc16Ibm3740, CRC16_IBM_3740.init, buf, &CRC16_IBM_3740)
                ^ CRC16_IBM_3740.xorout
        }
        CrcAlgorithm::Crc16IbmSdlc => {
            calculate!(Crc16IbmSdlc, CRC16_IBM_SDLC.init, buf, &CRC16_IBM_SDLC)
                ^ CRC16_IBM_SDLC.xorout
        }
        CrcAlgorithm::Crc16IsoIec144433A => {
            calculate!(
                Crc16IsoIec144433A,
                CRC16_ISO_IEC_14443_3_A.init_algorithm,
                buf,
                &CRC16_ISO_IEC_14443_3_A,
            ) ^ CRC16_ISO_IEC_14443_3_A.xorout
        }
        CrcAlgorithm::Crc16Kermit => {
            calculate!(Crc16Kermit, CRC16_KERMIT.init, buf, &CRC16_KERMIT) ^ CRC16_KERMIT.xorout
        }
        CrcAlgorithm::Crc16Lj1200 => {
            calculate!(Crc16Lj1200, CRC16_LJ1200.init, buf, &CRC16_LJ1200) ^ CRC16_LJ1200.xorout
        }
        CrcAlgorithm::Crc16M17 => {
            calculate!(Crc16M17, CRC16_M17.init, buf, &CRC16_M17) ^ CRC16_M17.xorout
        }
        CrcAlgorithm::Crc16MaximDow => {
            calculate!(Crc16MaximDow, CRC16_MAXIM_DOW.init, buf, &CRC16_MAXIM_DOW)
                ^ CRC16_MAXIM_DOW.xorout
        }
        CrcAlgorithm::Crc16Mcrf4xx => {
            calculate!(Crc16Mcrf4xx, CRC16_MCRF4XX.init, buf, &CRC16_MCRF4XX) ^ CRC16_MCRF4XX.xorout
        }
        CrcAlgorithm::Crc16Modbus => {
            calculate!(Crc16Modbus, CRC16_MODBUS.init, buf, &CRC16_MODBUS) ^ CRC16_MODBUS.xorout
        }
        CrcAlgorithm::Crc16Nrsc5 => {
            calculate!(Crc16Nrsc5, CRC16_NRSC_5.init, buf, &CRC16_NRSC_5) ^ CRC16_NRSC_5.xorout
        }
        CrcAlgorithm::Crc16OpensafetyA => {
            calculate!(
                Crc16OpensafetyA,
                CRC16_OPENSAFETY_A.init,
                buf,
                &CRC16_OPENSAFETY_A
            ) ^ CRC16_OPENSAFETY_A.xorout
        }
        CrcAlgorithm::Crc16OpensafetyB => {
            calculate!(
                Crc16OpensafetyB,
                CRC16_OPENSAFETY_B.init,
                buf,
                &CRC16_OPENSAFETY_B
            ) ^ CRC16_OPENSAFETY_B.xorout
        }
        CrcAlgorithm::Crc16Profibus => {
            calculate!(Crc16Profibus, CRC16_PROFIBUS.init, buf, &CRC16_PROFIBUS)
                ^ CRC16_PROFIBUS.xorout
        }
        CrcAlgorithm::Crc16Riello => {
            calculate!(Crc16Riello, CRC16_RIELLO.init_algorithm, buf, &CRC16_RIELLO)
                ^ CRC16_RIELLO.xorout
        }
        CrcAlgorithm::Crc16SpiFujitsu => {
            calculate!(
                Crc16SpiFujitsu,
                CRC16_SPI_FUJITSU.init,
                buf,
                &CRC16_SPI_FUJITSU
            ) ^ CRC16_SPI_FUJITSU.xorout
        }
        CrcAlgorithm::Crc16T10Dif => {
            calculate!(Crc16T10Dif, CRC16_T10_DIF.init, buf, &CRC16_T10_DIF) ^ CRC16_T10_DIF.xorout
        }
        CrcAlgorithm::Crc16Teledisk => {
            calculate!(Crc16Teledisk, CRC16_TELEDISK.init, buf, &CRC16_TELEDISK)
                ^ CRC16_TELEDISK.xorout
        }
        CrcAlgorithm::Crc16Tms37157 => {
            calculate!(
                Crc16Tms37157,
                CRC16_TMS37157.init_algorithm,
                buf,
                &CRC16_TMS37157
            ) ^ CRC16_TMS37157.xorout
        }
        CrcAlgorithm::Crc16Umts => {
            calculate!(Crc16Umts, CRC16_UMTS.init, buf, &CRC16_UMTS) ^ CRC16_UMTS.xorout
        }
        CrcAlgorithm::Crc16Usb => {
            calculate!(Crc16Usb, CRC16_USB.init, buf, &CRC16_USB) ^ CRC16_USB.xorout
        }
        CrcAlgorithm::Crc16Xmodem => {
            calculate!(Crc16Xmodem, CRC16_XMODEM.init, buf, &CRC16_XMODEM) ^ CRC16_XMODEM.xorout
        }
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc5Usb => {
            calculate!(Crc5Usb, CRC5_USB.init_algorithm, buf, &CRC5_USB) ^ CRC5_USB.xorout
        }
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc5EpcC1G2 => {
            calculate!(
                Crc5EpcC1G2,
                CRC5_EPC_C1G2.init_algorithm,
                buf,
                &CRC5_EPC_C1G2
            ) ^ CRC5_EPC_C1G2.xorout
        }
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc5G704 => {
            calculate!(Crc5G704, CRC5_G_704.init_algorithm, buf, &CRC5_G_704) ^ CRC5_G_704.xorout
        }
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8Smbus => {
            calculate!(Crc8Smbus, CRC8_SMBUS.init_algorithm, buf, &CRC8_SMBUS) ^ CRC8_SMBUS.xorout
        }
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8I4321 => {
            calculate!(Crc8I4321, CRC8_I_432_1.init_algorithm, buf, &CRC8_I_432_1)
                ^ CRC8_I_432_1.xorout
        }
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8Rohc => {
            calculate!(Crc8Rohc, CRC8_ROHC.init_algorithm, buf, &CRC8_ROHC) ^ CRC8_ROHC.xorout
        }
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8GsmA => {
            calculate!(Crc8GsmA, CRC8_GSM_A.init_algorithm, buf, &CRC8_GSM_A) ^ CRC8_GSM_A.xorout
        }
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8MifareMad => {
            calculate!(
                Crc8MifareMad,
                CRC8_MIFARE_MAD.init_algorithm,
                buf,
                &CRC8_MIFARE_MAD
            ) ^ CRC8_MIFARE_MAD.xorout
        }
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8ICode => {
            calculate!(Crc8ICode, CRC8_I_CODE.init_algorithm, buf, &CRC8_I_CODE)
                ^ CRC8_I_CODE.xorout
        }
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8Hitag => {
            calculate!(Crc8Hitag, CRC8_HITAG.init_algorithm, buf, &CRC8_HITAG) ^ CRC8_HITAG.xorout
        }
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8SaeJ1850 => {
            calculate!(
                Crc8SaeJ1850,
                CRC8_SAE_J1850.init_algorithm,
                buf,
                &CRC8_SAE_J1850
            ) ^ CRC8_SAE_J1850.xorout
        }
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8Tech3250 => {
            calculate!(
                Crc8Tech3250,
                CRC8_TECH_3250.init_algorithm,
                buf,
                &CRC8_TECH_3250
            ) ^ CRC8_TECH_3250.xorout
        }
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8Opensafety => {
            calculate!(
                Crc8Opensafety,
                CRC8_OPENSAFETY.init_algorithm,
                buf,
                &CRC8_OPENSAFETY
            ) ^ CRC8_OPENSAFETY.xorout
        }
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8Autosar => {
            calculate!(Crc8Autosar, CRC8_AUTOSAR.init_algorithm, buf, &CRC8_AUTOSAR)
                ^ CRC8_AUTOSAR.xorout
        }
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8MaximDow => {
            calculate!(
                Crc8MaximDow,
                CRC8_MAXIM_DOW.init_algorithm,
                buf,
                &CRC8_MAXIM_DOW
            ) ^ CRC8_MAXIM_DOW.xorout
        }
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8Nrsc5 => {
            calculate!(Crc8Nrsc5, CRC8_NRSC_5.init_algorithm, buf, &CRC8_NRSC_5)
                ^ CRC8_NRSC_5.xorout
        }
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8Darc => {
            calculate!(Crc8Darc, CRC8_DARC.init_algorithm, buf, &CRC8_DARC) ^ CRC8_DARC.xorout
        }
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8GsmB => {
            calculate!(Crc8GsmB, CRC8_GSM_B.init_algorithm, buf, &CRC8_GSM_B) ^ CRC8_GSM_B.xorout
        }
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8Lte => {
            calculate!(Crc8Lte, CRC8_LTE.init_algorithm, buf, &CRC8_LTE) ^ CRC8_LTE.xorout
        }
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8Wcdma => {
            calculate!(Crc8Wcdma, CRC8_WCDMA.init_algorithm, buf, &CRC8_WCDMA) ^ CRC8_WCDMA.xorout
        }
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8Cdma2000 => {
            calculate!(
                Crc8Cdma2000,
                CRC8_CDMA2000.init_algorithm,
                buf,
                &CRC8_CDMA2000
            ) ^ CRC8_CDMA2000.xorout
        }
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8Bluetooth => {
            calculate!(
                Crc8Bluetooth,
                CRC8_BLUETOOTH.init_algorithm,
                buf,
                &CRC8_BLUETOOTH
            ) ^ CRC8_BLUETOOTH.xorout
        }
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8DvbS2 => {
            calculate!(Crc8DvbS2, CRC8_DVB_S2.init_algorithm, buf, &CRC8_DVB_S2)
                ^ CRC8_DVB_S2.xorout
        }
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc31Philips => {
            calculate!(
                Crc31Philips,
                CRC31_PHILIPS.init_algorithm,
                buf,
                &CRC31_PHILIPS
            ) ^ CRC31_PHILIPS.xorout
        }
        CrcAlgorithm::Crc32Aixm => {
            calculate!(Crc32Aixm, CRC32_AIXM.init, buf, &CRC32_AIXM) ^ CRC32_AIXM.xorout
        }
        CrcAlgorithm::Crc32Autosar => {
            calculate!(Crc32Autosar, CRC32_AUTOSAR.init, buf, &CRC32_AUTOSAR) ^ CRC32_AUTOSAR.xorout
        }
        CrcAlgorithm::Crc32Base91D => {
            calculate!(Crc32Base91D, CRC32_BASE91_D.init, buf, &CRC32_BASE91_D)
                ^ CRC32_BASE91_D.xorout
        }
        CrcAlgorithm::Crc32Bzip2 => {
            calculate!(Crc32Bzip2, CRC32_BZIP2.init, buf, &CRC32_BZIP2) ^ CRC32_BZIP2.xorout
        }
        CrcAlgorithm::Crc32CdRomEdc => {
            calculate!(Crc32CdRomEdc, CRC32_CD_ROM_EDC.init, buf, &CRC32_CD_ROM_EDC)
                ^ CRC32_CD_ROM_EDC.xorout
        }
        CrcAlgorithm::Crc32Cksum => {
            calculate!(Crc32Cksum, CRC32_CKSUM.init, buf, &CRC32_CKSUM) ^ CRC32_CKSUM.xorout
        }
        CrcAlgorithm::Crc32Iscsi => crc32_iscsi_xorout::<{ CRC32_ISCSI.xorout as u32 }>(
            CRC32_ISCSI.init,
            buf,
            page_safe!(CRC32_ISCSI),
        ) as u64,
        CrcAlgorithm::Crc32IsoHdlc => {
            crc32_iso_hdlc_calculator(CRC32_ISO_HDLC.init, buf, page_safe!(CRC32_ISO_HDLC))
                ^ CRC32_ISO_HDLC.xorout
        }
        CrcAlgorithm::Crc32Jamcrc => {
            calculate!(Crc32Jamcrc, CRC32_JAMCRC.init, buf, &CRC32_JAMCRC) ^ CRC32_JAMCRC.xorout
        }
        CrcAlgorithm::Crc32Mef => {
            calculate!(Crc32Mef, CRC32_MEF.init, buf, &CRC32_MEF) ^ CRC32_MEF.xorout
        }
        CrcAlgorithm::Crc32Mpeg2 => {
            calculate!(Crc32Mpeg2, CRC32_MPEG_2.init, buf, &CRC32_MPEG_2) ^ CRC32_MPEG_2.xorout
        }
        CrcAlgorithm::Crc32Xfer => {
            calculate!(Crc32Xfer, CRC32_XFER.init, buf, &CRC32_XFER) ^ CRC32_XFER.xorout
        }
        CrcAlgorithm::CrcCustom => missing_params(algorithm),
        CrcAlgorithm::Crc64Ecma182 => {
            calculate!(Crc64Ecma182, CRC64_ECMA_182.init, buf, &CRC64_ECMA_182)
                ^ CRC64_ECMA_182.xorout
        }
        CrcAlgorithm::Crc64GoIso => {
            calculate!(Crc64GoIso, CRC64_GO_ISO.init, buf, &CRC64_GO_ISO) ^ CRC64_GO_ISO.xorout
        }
        CrcAlgorithm::Crc64Ms => {
            calculate!(Crc64Ms, CRC64_MS.init, buf, &CRC64_MS) ^ CRC64_MS.xorout
        }
        CrcAlgorithm::Crc64Nvme => {
            calculate!(Crc64Nvme, CRC64_NVME.init, buf, &CRC64_NVME) ^ CRC64_NVME.xorout
        }
        CrcAlgorithm::Crc64Redis => {
            calculate!(Crc64Redis, CRC64_REDIS.init, buf, &CRC64_REDIS) ^ CRC64_REDIS.xorout
        }
        CrcAlgorithm::Crc64We => {
            calculate!(Crc64We, CRC64_WE.init, buf, &CRC64_WE) ^ CRC64_WE.xorout
        }
        CrcAlgorithm::Crc64Xz => {
            calculate!(Crc64Xz, CRC64_XZ.init, buf, &CRC64_XZ) ^ CRC64_XZ.xorout
        }
    }
}

/// Computes the CRC checksum for the given data using custom CRC parameters.
///
/// # Examples
///
/// ```rust
/// use crc_turbo::{checksum_with_params, CrcParams};
///
/// // Define custom CRC-32 parameters (equivalent to CRC-32/ISO-HDLC)
/// let custom_params = CrcParams::new(
///     "CRC-32/CUSTOM",
///     32,
///     0x04c11db7,
///     0xffffffff,
///     true,
///     0xffffffff,
///     0xcbf43926,
/// );
///
/// let checksum = checksum_with_params(custom_params, b"123456789");
///
/// assert_eq!(checksum, 0xcbf43926);
/// ```
///
/// `params` must come from [`CrcParams::new`] or [`CrcParams::try_new`] (or be a built-in set),
/// unmodified: the fields are not validated here, and edited fields can panic or give
/// CPU-dependent results. See [`CrcParams`].
pub fn checksum_with_params(params: CrcParams, buf: &[u8]) -> u64 {
    let calculator = custom_calculator(&params);

    calculator(params.init_algorithm, buf, &params) ^ params.xorout
}

/// Computes the CRC checksum for the given file using the specified algorithm.
///
/// Appears to be much faster (~2X) than using Writer and io::*, at least on Apple M2 Ultra
///
/// # Errors
///
/// Returns the error if the file cannot be opened or a read fails (an interrupted read is
/// retried), and an `InvalidInput` error if `chunk_size` is `Some(0)`.
///
/// `chunk_size` is the read buffer size: 512 KiB when `None`, and at most 64 MiB, to which a
/// larger value is clamped.
///
/// # Examples
/// ### checksum_file
///```rust
/// use std::env;
/// use crc_turbo::{checksum_file, CrcAlgorithm::Crc32IsoHdlc};
///
/// // for example/test purposes only, use your own file path
/// let file_path = env::current_dir().expect("missing working dir").join("crc-check.txt");
/// let file_on_disk = file_path.to_str().unwrap();
///
/// let checksum = checksum_file(Crc32IsoHdlc, file_on_disk, None);
///
/// assert_eq!(checksum.unwrap(), 0xcbf43926);
/// ```
#[cfg(feature = "std")]
#[inline(always)]
pub fn checksum_file(
    algorithm: CrcAlgorithm,
    path: &str,
    chunk_size: Option<usize>,
) -> Result<u64, std::io::Error> {
    checksum_file_with_digest(Digest::new(algorithm), path, chunk_size)
}

/// Computes the CRC checksum for the given file using custom CRC parameters.
///
/// Appears to be much faster (~2X) than using Writer and io::*, at least on Apple M2 Ultra
///
/// # Errors
///
/// Returns the error if the file cannot be opened or a read fails (an interrupted read is
/// retried), and an `InvalidInput` error if `chunk_size` is `Some(0)`.
///
/// `chunk_size` is the read buffer size: 512 KiB when `None`, and at most 64 MiB, to which a
/// larger value is clamped.
///
/// # Examples
///
/// ```rust
/// use std::env;
/// use crc_turbo::{checksum_file_with_params, CrcParams};
///
/// // for example/test purposes only, use your own file path
/// let file_path = env::current_dir().expect("missing working dir").join("crc-check.txt");
/// let file_on_disk = file_path.to_str().unwrap();
///
/// // Define custom CRC-32 parameters (equivalent to CRC-32/ISO-HDLC)
/// let custom_params = CrcParams::new(
///     "CRC-32/CUSTOM",
///     32,
///     0x04c11db7,
///     0xffffffff,
///     true,
///     0xffffffff,
///     0xcbf43926,
/// );
///
/// let checksum = checksum_file_with_params(custom_params, file_on_disk, None);
///
/// assert_eq!(checksum.unwrap(), 0xcbf43926);
/// ```
#[cfg(feature = "std")]
pub fn checksum_file_with_params(
    params: CrcParams,
    path: &str,
    chunk_size: Option<usize>,
) -> Result<u64, std::io::Error> {
    checksum_file_with_digest(Digest::new_with_params(params), path, chunk_size)
}

/// The read buffer [`checksum_file`] and [`checksum_file_with_params`] use when `chunk_size` is
/// `None`: 512 KiB.
///
/// Measured on an Apple M2 Ultra: 4 KiB ~7 GiB/s, 64 KiB ~22 GiB/s, 512 KiB ~24 GiB/s.
#[cfg(feature = "std")]
const DEFAULT_FILE_CHUNK_SIZE: usize = 512 * 1024;

/// The largest read buffer [`checksum_file`] and [`checksum_file_with_params`] allocate: 64 MiB.
/// A larger `chunk_size` is clamped down to it, since reads past this size gain nothing.
#[cfg(feature = "std")]
const MAX_FILE_CHUNK_SIZE: usize = 64 * 1024 * 1024;

/// Computes the CRC checksum for the given file using the specified Digest.
///
/// # Errors
///
/// This function will return an error if the file cannot be opened or read, or if `chunk_size`
/// is `Some(0)`.
#[cfg(feature = "std")]
fn checksum_file_with_digest(
    digest: Digest,
    path: &str,
    chunk_size: Option<usize>,
) -> Result<u64, std::io::Error> {
    let chunk_size = file_chunk_size(chunk_size)?;
    let file = File::open(path)?;
    checksum_reader_with_digest(digest, file, chunk_size)
}

/// The read buffer size for a requested `chunk_size`: the default for `None`, an
/// `InvalidInput` error for `Some(0)`, and at most [`MAX_FILE_CHUNK_SIZE`].
#[cfg(feature = "std")]
fn file_chunk_size(chunk_size: Option<usize>) -> Result<usize, std::io::Error> {
    match chunk_size {
        None => Ok(DEFAULT_FILE_CHUNK_SIZE),
        Some(0) => Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "chunk_size must be greater than zero",
        )),
        Some(size) => Ok(size.min(MAX_FILE_CHUNK_SIZE)),
    }
}

/// Feeds `reader` into `digest` until it reports end of input, retrying interrupted reads and
/// returning any other read error.
#[cfg(feature = "std")]
fn checksum_reader_with_digest<R: Read>(
    mut digest: Digest,
    mut reader: R,
    chunk_size: usize,
) -> Result<u64, std::io::Error> {
    let mut buf = vec![0; chunk_size];

    loop {
        match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => digest.update(&buf[..n]),
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        }
    }

    Ok(digest.finalize())
}

/// Combines two CRC checksums using the specified algorithm.
///
/// # Examples
///```rust
/// use crc_turbo::{checksum, checksum_combine, CrcAlgorithm::Crc32IsoHdlc};
///
/// let checksum_1 = checksum(Crc32IsoHdlc, b"1234");
/// let checksum_2 = checksum(Crc32IsoHdlc, b"56789");
/// let checksum = checksum_combine(Crc32IsoHdlc, checksum_1, checksum_2, 5);
///
/// assert_eq!(checksum, 0xcbf43926);
/// ```
///
/// # Panics
///
/// For the `Custom` algorithms, which need [`checksum_combine_with_params`];
/// [`CrcCombine::try_new`] returns the error instead.
#[inline(always)]
pub fn checksum_combine(
    algorithm: CrcAlgorithm,
    checksum1: u64,
    checksum2: u64,
    checksum2_len: u64,
) -> u64 {
    let params = get_calculator_params(algorithm).1;

    combine::checksums(checksum1, checksum2, checksum2_len, &params)
}

/// Combines two CRC checksums using custom CRC parameters.
///
/// # Examples
///
/// ```rust
/// use crc_turbo::{checksum_with_params, checksum_combine_with_params, CrcParams};
///
/// // Define custom CRC-32 parameters (equivalent to CRC-32/ISO-HDLC)
/// let custom_params = CrcParams::new(
///     "CRC-32/CUSTOM",
///     32,
///     0x04c11db7,
///     0xffffffff,
///     true,
///     0xffffffff,
///     0xcbf43926,
/// );
///
/// let checksum_1 = checksum_with_params(custom_params, b"1234");
/// let checksum_2 = checksum_with_params(custom_params, b"56789");
/// let checksum = checksum_combine_with_params(custom_params, checksum_1, checksum_2, 5);
///
/// assert_eq!(checksum, 0xcbf43926);
/// ```
pub fn checksum_combine_with_params(
    params: CrcParams,
    checksum1: u64,
    checksum2: u64,
    checksum2_len: u64,
) -> u64 {
    combine::checksums(checksum1, checksum2, checksum2_len, &params)
}

impl CrcCombine {
    /// The operator for appending `len` bytes, for the specified CRC algorithm.
    ///
    /// # Panics
    ///
    /// For the `Custom` algorithms, which need [`CrcCombine::new_with_params`].
    pub fn new(algorithm: CrcAlgorithm, len: u64) -> Self {
        Self::from_params(&get_calculator_params(algorithm).1, len)
    }

    /// [`CrcCombine::new`] that returns [`CrcError::MissingParams`] for the `Custom` algorithms
    /// instead of panicking.
    pub fn try_new(algorithm: CrcAlgorithm, len: u64) -> Result<Self, CrcError> {
        Self::try_from_params(&try_get_calculator_params(algorithm)?.1, len)
    }
}

/// The CRC of `len` zero bytes, computed in a few dozen field multiplies rather than by reading
/// `len` bytes.
///
/// # Panics
///
/// For the `Custom` algorithms, which need [`checksum_zeros_with_params`].
///
/// # Examples
///
/// ```rust
/// use crc_turbo::{checksum, checksum_zeros, CrcAlgorithm::Crc64Nvme};
///
/// assert_eq!(checksum_zeros(Crc64Nvme, 4096), checksum(Crc64Nvme, &[0; 4096]));
/// ```
pub fn checksum_zeros(algorithm: CrcAlgorithm, len: u64) -> u64 {
    CrcCombine::new(algorithm, len).zeros()
}

/// The CRC of `len` zero bytes, using custom CRC parameters.
pub fn checksum_zeros_with_params(params: CrcParams, len: u64) -> u64 {
    CrcCombine::new_with_params(params, len).zeros()
}

/// Returns the target used to calculate the CRC checksum for the specified algorithm.
///
/// This function provides visibility into the active performance tier being used for CRC calculations.
/// The target string follows the format `{architecture}-{intrinsics-family}-{intrinsics-features}`,
/// such as `aarch64-neon-pmull-sha3` or `x86_64-avx512-vpclmulqdq`.
///
/// The performance tier system provides graceful degradation across different hardware capabilities:
/// - **AArch64**: `aarch64-neon-pmull-sha3` (highest) → `aarch64-neon-pmull` (baseline)
/// - **x86_64**: `x86_64-avx512-vpclmulqdq` (highest) → `x86_64-avx512-pclmulqdq` (mid) →
///   `x86_64-avx2-vpclmulqdq` (VPCLMULQDQ without AVX-512) → `x86_64-sse-pclmulqdq` (baseline)
/// - **x86**: `x86-avx2-vpclmulqdq` (VPCLMULQDQ with AVX2) → `x86-sse-pclmulqdq` (baseline) →
///   `software-fallback-tables` (fallback)
/// - **32-bit arm** (little-endian, not Cortex-M): `arm-neon-pmull-crc` (highest) →
///   `arm-neon-pmull` or `arm-scalar-crc` → `software-fallback-tables` (fallback)
/// - **Other architectures**: `software-fallback-tables`
///
/// The tier selection is deterministic and consistent across runs on the same hardware,
/// combining compile-time and runtime feature detection for safety and optimal performance.
///
/// These strings are informational only, not stable, and shouldn't be relied on to match across
/// versions.
///
/// # Examples
///```rust
/// use crc_turbo::{get_calculator_target, CrcAlgorithm::Crc32IsoHdlc};
///
/// let target = get_calculator_target(Crc32IsoHdlc);
/// println!("Using performance tier: {}", target);
/// // Example outputs:
/// // "aarch64-neon-pmull-sha3" - AArch64 with SHA3 and AES support
/// // "x86_64-avx512-vpclmulqdq" - x86_64 with VPCLMULQDQ support
/// // "x86_64-sse-pclmulqdq" - x86_64 baseline with SSE4.1 and PCLMULQDQ
/// ```
#[cfg(all(
    feature = "alloc",
    any(
        crc_turbo_arch = "aarch64",
        crc_turbo_arm_kernels,
        crc_turbo_arch = "x86",
        crc_turbo_arch = "x86_64"
    )
))]
pub fn get_calculator_target(_algorithm: CrcAlgorithm) -> String {
    let arch_ops = get_arch_ops();
    arch_ops.get_target_string()
}

/// Calculates the CRC-32/ISCSI checksum (commonly called "crc32c" in many, but not all,
/// implementations).
///
/// <https://reveng.sourceforge.io/crc-catalogue/all.htm#crc.cat.crc-32-iscsi>
///
/// Nano-optimized to be faster than calling checksum() for this specific algorithm, since it avoids
/// the match statement overhead.
///
/// # Examples
///
/// ```rust
/// use crc_turbo::crc32_iscsi;
/// let checksum = crc32_iscsi(b"123456789");
/// assert_eq!(checksum, 0xe3069283);
/// ```
#[inline(always)]
pub fn crc32_iscsi(data: &[u8]) -> u32 {
    crc32_iscsi_xorout::<{ CRC32_ISCSI.xorout as u32 }>(
        CRC32_ISCSI.init,
        data,
        page_safe!(CRC32_ISCSI),
    )
}

/// Calculates the CRC-32/ISO-HDLC checksum (commonly called "crc32" in many, but not all,
/// implementations).
///
/// <https://reveng.sourceforge.io/crc-catalogue/all.htm#crc.cat.crc-32-iso-hdlc>
///
/// Nano-optimized to be faster than calling checksum() for this specific algorithm, since it avoids
/// the match statement overhead.
///
/// # Examples
///
/// ```rust
/// use crc_turbo::crc32_iso_hdlc;
/// let checksum = crc32_iso_hdlc(b"123456789");
/// assert_eq!(checksum, 0xcbf43926);
/// ```
#[inline(always)]
pub fn crc32_iso_hdlc(data: &[u8]) -> u32 {
    // x86 jumps to the tier's checksum entry, which applies the initial value and the final
    // XOR itself.
    #[cfg(any(crc_turbo_arch = "x86", crc_turbo_arch = "x86_64"))]
    {
        arch::crc32_iso_hdlc(data) as u32
    }

    // aarch64 applies the final XOR in the kernel, so that this is a jump to it.
    #[cfg(crc_turbo_arch = "aarch64")]
    if let Some(crc) =
        fusion::crc32_iso_hdlc::<{ CRC32_ISO_HDLC.xorout as u32 }>(CRC32_ISO_HDLC.init as u32, data)
    {
        return crc;
    }

    #[cfg(not(any(crc_turbo_arch = "x86", crc_turbo_arch = "x86_64")))]
    {
        crc32_iso_hdlc_calculator(CRC32_ISO_HDLC.init, data, page_safe!(CRC32_ISO_HDLC)) as u32
            ^ CRC32_ISO_HDLC.xorout as u32
    }
}

/// [`crc32_iso_hdlc`] as [`checksum`] returns it. On x86 the tier's entry returns it widened,
/// so that `checksum` jumps to it rather than calling it and widening the result.
#[inline(always)]
fn crc32_iso_hdlc_checksum(data: &[u8]) -> u64 {
    #[cfg(any(crc_turbo_arch = "x86", crc_turbo_arch = "x86_64"))]
    {
        arch::crc32_iso_hdlc(data)
    }

    #[cfg(not(any(crc_turbo_arch = "x86", crc_turbo_arch = "x86_64")))]
    {
        crc32_iso_hdlc(data) as u64
    }
}

/// Calculates the CRC-64/NVME checksum.
///
/// <https://reveng.sourceforge.io/crc-catalogue/all.htm#crc.cat.crc-64-nvme>
///
/// Nano-optimized to be faster than calling checksum() for this specific algorithm, since it avoids
/// the match statement overhead.
///
/// # Examples
///
/// ```rust
/// use crc_turbo::crc64_nvme;
/// let checksum = crc64_nvme(b"123456789");
/// assert_eq!(checksum, 0xae8b14860a799888);
/// ```
#[inline(always)]
pub fn crc64_nvme(data: &[u8]) -> u64 {
    calculate!(Crc64Nvme, CRC64_NVME.init, data, &CRC64_NVME) ^ CRC64_NVME.xorout
}

/// Fallback version of get_calculator_target for unsupported architectures
#[cfg(all(
    feature = "alloc",
    not(any(
        crc_turbo_arch = "aarch64",
        crc_turbo_arm_kernels,
        crc_turbo_arch = "x86",
        crc_turbo_arch = "x86_64"
    ))
))]
pub fn get_calculator_target(_algorithm: CrcAlgorithm) -> String {
    extern crate alloc;
    use alloc::string::ToString;
    "software-fallback-tables".to_string()
}

impl CrcAlgorithm {
    /// Whether this variant is a placeholder for custom parameters rather than an algorithm.
    #[inline(always)]
    pub(crate) fn needs_params(self) -> bool {
        matches!(self, CrcAlgorithm::CrcCustom)
    }
}

/// The panic the infallible entry points raise for a `Custom` algorithm.
#[cold]
#[inline(never)]
fn missing_params(algorithm: CrcAlgorithm) -> ! {
    panic!("{}", CrcError::MissingParams(algorithm))
}

/// [`get_calculator_params`] that returns [`CrcError::MissingParams`] for the `Custom`
/// algorithms instead of panicking.
#[inline(always)]
fn try_get_calculator_params(
    algorithm: CrcAlgorithm,
) -> Result<(CalculatorFn, CrcParams), CrcError> {
    if algorithm.needs_params() {
        return Err(CrcError::MissingParams(algorithm));
    }
    Ok(get_calculator_params(algorithm))
}

/// Returns the calculator function and parameters for the specified CRC algorithm.
///
/// # Panics
///
/// For the `Custom` algorithms, which carry no parameters.
#[inline(always)]
fn get_calculator_params(algorithm: CrcAlgorithm) -> (CalculatorFn, CrcParams) {
    match algorithm {
        CrcAlgorithm::Crc16Arc => (calculator!(Crc16Arc), CRC16_ARC),
        CrcAlgorithm::Crc16Cdma2000 => (calculator!(Crc16Cdma2000), CRC16_CDMA2000),
        CrcAlgorithm::Crc16Cms => (calculator!(Crc16Cms), CRC16_CMS),
        CrcAlgorithm::Crc16Dds110 => (calculator!(Crc16Dds110), CRC16_DDS_110),
        CrcAlgorithm::Crc16DectR => (calculator!(Crc16DectR), CRC16_DECT_R),
        CrcAlgorithm::Crc16DectX => (calculator!(Crc16DectX), CRC16_DECT_X),
        CrcAlgorithm::Crc16Dnp => (calculator!(Crc16Dnp), CRC16_DNP),
        CrcAlgorithm::Crc16En13757 => (calculator!(Crc16En13757), CRC16_EN_13757),
        CrcAlgorithm::Crc16Genibus => (calculator!(Crc16Genibus), CRC16_GENIBUS),
        CrcAlgorithm::Crc16Gsm => (calculator!(Crc16Gsm), CRC16_GSM),
        CrcAlgorithm::Crc16Ibm3740 => (calculator!(Crc16Ibm3740), CRC16_IBM_3740),
        CrcAlgorithm::Crc16IbmSdlc => (calculator!(Crc16IbmSdlc), CRC16_IBM_SDLC),
        CrcAlgorithm::Crc16IsoIec144433A => {
            (calculator!(Crc16IsoIec144433A), CRC16_ISO_IEC_14443_3_A)
        }
        CrcAlgorithm::Crc16Kermit => (calculator!(Crc16Kermit), CRC16_KERMIT),
        CrcAlgorithm::Crc16Lj1200 => (calculator!(Crc16Lj1200), CRC16_LJ1200),
        CrcAlgorithm::Crc16M17 => (calculator!(Crc16M17), CRC16_M17),
        CrcAlgorithm::Crc16MaximDow => (calculator!(Crc16MaximDow), CRC16_MAXIM_DOW),
        CrcAlgorithm::Crc16Mcrf4xx => (calculator!(Crc16Mcrf4xx), CRC16_MCRF4XX),
        CrcAlgorithm::Crc16Modbus => (calculator!(Crc16Modbus), CRC16_MODBUS),
        CrcAlgorithm::Crc16Nrsc5 => (calculator!(Crc16Nrsc5), CRC16_NRSC_5),
        CrcAlgorithm::Crc16OpensafetyA => (calculator!(Crc16OpensafetyA), CRC16_OPENSAFETY_A),
        CrcAlgorithm::Crc16OpensafetyB => (calculator!(Crc16OpensafetyB), CRC16_OPENSAFETY_B),
        CrcAlgorithm::Crc16Profibus => (calculator!(Crc16Profibus), CRC16_PROFIBUS),
        CrcAlgorithm::Crc16Riello => (calculator!(Crc16Riello), CRC16_RIELLO),
        CrcAlgorithm::Crc16SpiFujitsu => (calculator!(Crc16SpiFujitsu), CRC16_SPI_FUJITSU),
        CrcAlgorithm::Crc16T10Dif => (calculator!(Crc16T10Dif), CRC16_T10_DIF),
        CrcAlgorithm::Crc16Teledisk => (calculator!(Crc16Teledisk), CRC16_TELEDISK),
        CrcAlgorithm::Crc16Tms37157 => (calculator!(Crc16Tms37157), CRC16_TMS37157),
        CrcAlgorithm::Crc16Umts => (calculator!(Crc16Umts), CRC16_UMTS),
        CrcAlgorithm::Crc16Usb => (calculator!(Crc16Usb), CRC16_USB),
        CrcAlgorithm::Crc16Xmodem => (calculator!(Crc16Xmodem), CRC16_XMODEM),
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc5Usb => (calculator!(Crc5Usb), CRC5_USB),
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc5EpcC1G2 => (calculator!(Crc5EpcC1G2), CRC5_EPC_C1G2),
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc5G704 => (calculator!(Crc5G704), CRC5_G_704),
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8Smbus => (calculator!(Crc8Smbus), CRC8_SMBUS),
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8I4321 => (calculator!(Crc8I4321), CRC8_I_432_1),
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8Rohc => (calculator!(Crc8Rohc), CRC8_ROHC),
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8GsmA => (calculator!(Crc8GsmA), CRC8_GSM_A),
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8MifareMad => (calculator!(Crc8MifareMad), CRC8_MIFARE_MAD),
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8ICode => (calculator!(Crc8ICode), CRC8_I_CODE),
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8Hitag => (calculator!(Crc8Hitag), CRC8_HITAG),
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8SaeJ1850 => (calculator!(Crc8SaeJ1850), CRC8_SAE_J1850),
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8Tech3250 => (calculator!(Crc8Tech3250), CRC8_TECH_3250),
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8Opensafety => (calculator!(Crc8Opensafety), CRC8_OPENSAFETY),
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8Autosar => (calculator!(Crc8Autosar), CRC8_AUTOSAR),
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8MaximDow => (calculator!(Crc8MaximDow), CRC8_MAXIM_DOW),
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8Nrsc5 => (calculator!(Crc8Nrsc5), CRC8_NRSC_5),
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8Darc => (calculator!(Crc8Darc), CRC8_DARC),
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8GsmB => (calculator!(Crc8GsmB), CRC8_GSM_B),
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8Lte => (calculator!(Crc8Lte), CRC8_LTE),
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8Wcdma => (calculator!(Crc8Wcdma), CRC8_WCDMA),
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8Cdma2000 => (calculator!(Crc8Cdma2000), CRC8_CDMA2000),
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8Bluetooth => (calculator!(Crc8Bluetooth), CRC8_BLUETOOTH),
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc8DvbS2 => (calculator!(Crc8DvbS2), CRC8_DVB_S2),
        #[cfg(feature = "narrow-widths")]
        CrcAlgorithm::Crc31Philips => (calculator!(Crc31Philips), CRC31_PHILIPS),
        CrcAlgorithm::Crc32Aixm => (calculator!(Crc32Aixm), CRC32_AIXM),
        CrcAlgorithm::Crc32Autosar => (calculator!(Crc32Autosar), CRC32_AUTOSAR),
        CrcAlgorithm::Crc32Base91D => (calculator!(Crc32Base91D), CRC32_BASE91_D),
        CrcAlgorithm::Crc32Bzip2 => (calculator!(Crc32Bzip2), CRC32_BZIP2),
        CrcAlgorithm::Crc32CdRomEdc => (calculator!(Crc32CdRomEdc), CRC32_CD_ROM_EDC),
        CrcAlgorithm::Crc32Cksum => (calculator!(Crc32Cksum), CRC32_CKSUM),
        CrcAlgorithm::Crc32Iscsi => (crc32_iscsi_calculator as CalculatorFn, CRC32_ISCSI),
        CrcAlgorithm::Crc32IsoHdlc => (crc32_iso_hdlc_calculator as CalculatorFn, CRC32_ISO_HDLC),
        CrcAlgorithm::Crc32Jamcrc => (calculator!(Crc32Jamcrc), CRC32_JAMCRC),
        CrcAlgorithm::Crc32Mef => (calculator!(Crc32Mef), CRC32_MEF),
        CrcAlgorithm::Crc32Mpeg2 => (calculator!(Crc32Mpeg2), CRC32_MPEG_2),
        CrcAlgorithm::Crc32Xfer => (calculator!(Crc32Xfer), CRC32_XFER),
        CrcAlgorithm::CrcCustom => missing_params(algorithm),
        CrcAlgorithm::Crc64Ecma182 => (calculator!(Crc64Ecma182), CRC64_ECMA_182),
        CrcAlgorithm::Crc64GoIso => (calculator!(Crc64GoIso), CRC64_GO_ISO),
        CrcAlgorithm::Crc64Ms => (calculator!(Crc64Ms), CRC64_MS),
        CrcAlgorithm::Crc64Nvme => (calculator!(Crc64Nvme), CRC64_NVME),
        CrcAlgorithm::Crc64Redis => (calculator!(Crc64Redis), CRC64_REDIS),
        CrcAlgorithm::Crc64We => (calculator!(Crc64We), CRC64_WE),
        CrcAlgorithm::Crc64Xz => (calculator!(Crc64Xz), CRC64_XZ),
    }
}

/// Returns the [`CrcParams`] for the given algorithm.
///
/// This is useful for retrieving metadata such as width, polynomial, etc.
///
/// # Panics
///
/// For the `Custom` algorithms, which carry no parameters; [`CrcParams::new`] builds custom
/// parameters instead.
#[inline]
pub fn params_for_algorithm(algorithm: CrcAlgorithm) -> CrcParams {
    get_calculator_params(algorithm).1
}

/// Returns the CRC width in bits for the given algorithm.
///
/// # Panics
///
/// For the `Custom` algorithms; see [`params_for_algorithm`].
#[inline]
pub fn width_for_algorithm(algorithm: CrcAlgorithm) -> u8 {
    params_for_algorithm(algorithm).width
}

/// [`params_for_algorithm`] that returns [`CrcError::MissingParams`] for the `Custom` algorithms
/// instead of panicking.
///
/// # Examples
///
/// ```rust
/// use crc_turbo::{try_params_for_algorithm, CrcAlgorithm, CrcError};
///
/// assert_eq!(try_params_for_algorithm(CrcAlgorithm::Crc32Bzip2).unwrap().width, 32);
/// assert_eq!(
///     try_params_for_algorithm(CrcAlgorithm::CrcCustom).unwrap_err(),
///     CrcError::MissingParams(CrcAlgorithm::CrcCustom)
/// );
/// ```
#[inline]
pub fn try_params_for_algorithm(algorithm: CrcAlgorithm) -> Result<CrcParams, CrcError> {
    try_get_calculator_params(algorithm).map(|(_, params)| params)
}

/// [`width_for_algorithm`] that returns [`CrcError::MissingParams`] for the `Custom` algorithms
/// instead of panicking.
#[inline]
pub fn try_width_for_algorithm(algorithm: CrcAlgorithm) -> Result<u8, CrcError> {
    try_params_for_algorithm(algorithm).map(|params| params.width)
}

/// Calculates the CRC-32/ISCSI (commonly called "crc32c" in many, but not all, implementations)
/// checksum.
///
/// Because both aarch64 and x86 have native hardware support for CRC-32/ISCSI, we can use
/// fusion techniques to accelerate the calculation beyond what SIMD can do alone.
#[inline(always)]
fn crc32_iscsi_calculator(state: u64, data: &[u8], params: &CrcParams) -> u64 {
    crc32_iscsi_xorout::<0>(state, data, params) as u64
}

/// [`crc32_iscsi_calculator`] with `XOROUT` applied to the result: 0 for the calculator, which
/// returns the state, and the algorithm's for [`crc32_iscsi`]. The fusion entry applies it on
/// each of its arms, so that its call to the kernel is the last thing it does and needs no frame
/// in the caller.
#[inline(always)]
fn crc32_iscsi_xorout<const XOROUT: u32>(state: u64, data: &[u8], _params: &CrcParams) -> u32 {
    // The kernel was chosen once, from the tier and the CPU's CRC32 instructions; a pinned
    // `CRC_TURBO_TIER` holds it to that tier's width.
    #[cfg(any(
        crc_turbo_arch = "aarch64",
        crc_turbo_arch = "x86_64",
        crc_turbo_arch = "x86"
    ))]
    if let Some(crc) = fusion::crc32_iscsi::<XOROUT>(state as u32, data) {
        return crc;
    }

    calculate!(Crc32Iscsi, state, data, _params) as u32 ^ XOROUT
}

/// Calculates the CRC-32/ISO-HDLC (commonly called "crc32" in many, but not all, implementations)
/// checksum.
///
/// Because aarch64 has native hardware support for CRC-32/ISO-HDLC, we can use fusion techniques
/// to accelerate the calculation beyond what SIMD can do alone. x86 does not have native support,
/// so we use the traditional calculation.
#[inline(always)]
fn crc32_iso_hdlc_calculator(state: u64, data: &[u8], _params: &CrcParams) -> u64 {
    #[cfg(crc_turbo_arch = "aarch64")]
    if let Some(crc) = fusion::crc32_iso_hdlc::<0>(state as u32, data) {
        return crc as u64;
    }

    // x86 takes the tier's entry built for this algorithm's constants.
    #[cfg(any(crc_turbo_arch = "x86", crc_turbo_arch = "x86_64"))]
    {
        arch::update_iso_hdlc(state as u32, data) as u64
    }

    #[cfg(not(any(crc_turbo_arch = "x86", crc_turbo_arch = "x86_64")))]
    {
        calculate!(Crc32IsoHdlc, state, data, _params)
    }
}

#[cfg(test)]
mod lib {
    #![allow(unused)]

    use super::*;
    use crate::test::consts::{TEST_ALL_CONFIGS, TEST_CHECK_STRING};
    use crate::test::enums::AnyCrcTestConfig;
    use cbindgen::Language::C;
    use cbindgen::Style::Both;
    use rand::{rng, RngExt};
    use std::fs::{read, write};

    /// A reader that yields its bytes, then an interruption, then more bytes, then an error.
    #[cfg(feature = "std")]
    struct FailingReader {
        steps: std::vec::IntoIter<std::io::Result<&'static [u8]>>,
    }

    #[cfg(feature = "std")]
    impl Read for FailingReader {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            match self.steps.next() {
                Some(Ok(bytes)) => {
                    buf[..bytes.len()].copy_from_slice(bytes);
                    Ok(bytes.len())
                }
                Some(Err(error)) => Err(error),
                None => Ok(0),
            }
        }
    }

    #[test]
    #[cfg(feature = "std")]
    fn a_read_error_after_some_bytes_is_returned() {
        let reader = FailingReader {
            steps: vec![
                Ok(&b"1234"[..]),
                Err(std::io::ErrorKind::Other.into()),
                Ok(&b"56789"[..]),
            ]
            .into_iter(),
        };
        let error =
            checksum_reader_with_digest(Digest::new(CrcAlgorithm::Crc32IsoHdlc), reader, 64)
                .unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::Other);
    }

    #[test]
    #[cfg(feature = "std")]
    fn an_interrupted_read_is_retried() {
        let reader = FailingReader {
            steps: vec![
                Ok(&b"1234"[..]),
                Err(std::io::ErrorKind::Interrupted.into()),
                Ok(&b"56789"[..]),
            ]
            .into_iter(),
        };
        let crc = checksum_reader_with_digest(Digest::new(CrcAlgorithm::Crc32IsoHdlc), reader, 64)
            .expect("an interruption is not an error");
        assert_eq!(crc, 0xcbf43926);
    }

    #[test]
    #[cfg(feature = "std")]
    fn a_zero_chunk_size_is_invalid_input() {
        assert_eq!(
            file_chunk_size(Some(0)).unwrap_err().kind(),
            std::io::ErrorKind::InvalidInput
        );
        assert_eq!(file_chunk_size(None).unwrap(), DEFAULT_FILE_CHUNK_SIZE);
        assert_eq!(file_chunk_size(Some(1)).unwrap(), 1);
        assert_eq!(
            file_chunk_size(Some(usize::MAX)).unwrap(),
            MAX_FILE_CHUNK_SIZE
        );
    }

    #[test]
    #[cfg_attr(miri, ignore)] // Miri's isolation forbids opening files
    #[cfg(feature = "std")]
    fn every_chunk_size_hashes_the_whole_file() {
        let path = "crc-check.txt";
        for chunk_size in [None, Some(1), Some(2), Some(4096), Some(usize::MAX)] {
            assert_eq!(
                checksum_file(CrcAlgorithm::Crc32IsoHdlc, path, chunk_size).unwrap(),
                0xcbf43926,
                "{chunk_size:?}"
            );
        }
        let error = checksum_file(CrcAlgorithm::Crc32IsoHdlc, path, Some(0)).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput);
    }

    /// A directory opens on Unix but every read of it fails, which used to be taken as the end
    /// of the file.
    #[test]
    #[cfg_attr(miri, ignore)] // Miri's isolation forbids opening files
    #[cfg(feature = "std")]
    fn a_path_that_cannot_be_read_is_an_error() {
        let dir = ".";
        assert!(checksum_file(CrcAlgorithm::Crc32IsoHdlc, dir, None).is_err());
        let params = CrcParams::new("custom", 32, 0x04c11db7, 0xffffffff, true, 0xffffffff, 0);
        assert!(checksum_file_with_params(params, dir, None).is_err());
    }

    /// Combining a digest with itself doubles its byte count; the count wraps rather than
    /// overflowing, and the checksum is still the combine of the two halves.
    #[test]
    fn combining_past_the_byte_count_wraps() {
        let mut digest = Digest::new(CrcAlgorithm::Crc32IsoHdlc);
        digest.update(b"1");
        for _ in 0..64 {
            let copy = digest;
            let expected = checksum_combine(
                CrcAlgorithm::Crc32IsoHdlc,
                copy.finalize(),
                copy.finalize(),
                copy.get_amount(),
            );
            digest.combine(&copy);
            assert_eq!(digest.finalize(), expected);
        }
        assert_eq!(digest.get_amount(), 0);
    }

    #[test]
    fn test_checksum_check() {
        for config in TEST_ALL_CONFIGS {
            assert_eq!(
                checksum(config.get_algorithm(), TEST_CHECK_STRING),
                config.get_check()
            );
        }
    }

    #[test]
    fn test_checksum_reference() {
        for config in TEST_ALL_CONFIGS {
            assert_eq!(
                checksum(config.get_algorithm(), TEST_CHECK_STRING),
                config.checksum_with_reference(TEST_CHECK_STRING)
            );
        }
    }

    #[test]
    fn test_width_and_params_for_algorithm() {
        #[cfg(feature = "narrow-widths")]
        assert_eq!(width_for_algorithm(CrcAlgorithm::Crc5Usb), 5);
        #[cfg(feature = "narrow-widths")]
        assert_eq!(width_for_algorithm(CrcAlgorithm::Crc8Smbus), 8);
        assert_eq!(width_for_algorithm(CrcAlgorithm::Crc16Arc), 16);
        #[cfg(feature = "narrow-widths")]
        assert_eq!(width_for_algorithm(CrcAlgorithm::Crc31Philips), 31);
        assert_eq!(width_for_algorithm(CrcAlgorithm::Crc32IsoHdlc), 32);
        assert_eq!(width_for_algorithm(CrcAlgorithm::Crc64Nvme), 64);

        let iso_hdlc = params_for_algorithm(CrcAlgorithm::Crc32IsoHdlc);
        assert_eq!(iso_hdlc.width, 32);
        assert_eq!(iso_hdlc.poly, 0x04c11db7);
        assert_eq!(iso_hdlc.check, 0xcbf43926);
        let nvme = params_for_algorithm(CrcAlgorithm::Crc64Nvme);
        assert_eq!(nvme.width, 64);
        assert_eq!(nvme.check, crate::crc64::consts::CRC64_NVME.check);
    }

    #[test]
    fn test_checksum_with_custom_params() {
        crate::cache::clear_cache();

        // CRC-32 reflected
        assert_eq!(
            checksum_with_params(get_custom_crc32_reflected(), TEST_CHECK_STRING),
            CRC32_ISCSI.check,
        );

        // CRC-32 forward
        assert_eq!(
            checksum_with_params(get_custom_crc32_forward(), TEST_CHECK_STRING),
            CRC32_BZIP2.check,
        );

        // CRC-64 reflected
        assert_eq!(
            checksum_with_params(get_custom_crc64_reflected(), TEST_CHECK_STRING),
            CRC64_NVME.check,
        );

        // CRC-64 forward
        assert_eq!(
            checksum_with_params(get_custom_crc64_forward(), TEST_CHECK_STRING),
            CRC64_ECMA_182.check,
        );
    }

    #[test]
    fn test_get_custom_params() {
        crate::cache::clear_cache();

        assert_eq!(
            checksum_with_params(get_custom_crc32_reflected(), TEST_CHECK_STRING),
            CRC32_ISCSI.check,
        );

        assert_eq!(
            checksum_with_params(get_custom_crc32_forward(), TEST_CHECK_STRING),
            CRC32_BZIP2.check,
        );

        assert_eq!(
            checksum_with_params(get_custom_crc64_reflected(), TEST_CHECK_STRING),
            CRC64_NVME.check,
        );

        assert_eq!(
            checksum_with_params(get_custom_crc64_forward(), TEST_CHECK_STRING),
            CRC64_ECMA_182.check,
        );
    }

    #[test]
    #[cfg(feature = "alloc")]
    fn test_get_calculator_target_format() {
        let target = get_calculator_target(CrcAlgorithm::Crc32IsoHdlc);

        // Target string should not be empty
        assert!(!target.is_empty());

        // Should follow the expected format with valid architecture prefixes
        let valid_prefixes = ["aarch64-", "arm-", "x86_64-", "x86-", "software-"];
        assert!(
            valid_prefixes
                .iter()
                .any(|prefix| target.starts_with(prefix)),
            "Target '{}' should start with a valid architecture prefix",
            target
        );

        // Should contain intrinsics family and features information
        let parts: Vec<&str> = target.split('-').collect();
        assert!(
            parts.len() >= 3,
            "Target '{}' should have at least 3 parts: architecture-family-features",
            target
        );
    }

    #[test]
    #[cfg(feature = "alloc")]
    fn test_get_calculator_target_consistency() {
        // Multiple calls should return the same result (deterministic)
        let target1 = get_calculator_target(CrcAlgorithm::Crc32IsoHdlc);
        let target2 = get_calculator_target(CrcAlgorithm::Crc32Iscsi);
        let target3 = get_calculator_target(CrcAlgorithm::Crc64Nvme);

        assert_eq!(
            target1, target2,
            "Target should be consistent across different CRC-32 algorithms"
        );
        assert_eq!(
            target1, target3,
            "Target should be consistent across CRC-32 and CRC-64 algorithms"
        );
    }

    #[test]
    #[cfg(feature = "alloc")]
    fn test_get_calculator_target_uses_cached_detection() {
        // This test verifies that the function uses cached feature detection
        // by checking that multiple calls are consistent and don't perform
        // redundant feature detection

        let target1 = get_calculator_target(CrcAlgorithm::Crc32IsoHdlc);
        let target2 = get_calculator_target(CrcAlgorithm::Crc32IsoHdlc);

        assert_eq!(
            target1, target2,
            "Cached detection should return identical results"
        );
    }

    #[test]
    fn test_digest_updates_check() {
        for config in TEST_ALL_CONFIGS {
            check_digest(Digest::new(config.get_algorithm()), config.get_check());
        }
    }

    #[test]
    fn test_digest_updates_check_with_custom_params() {
        crate::cache::clear_cache();

        // CRC-32 reflected
        check_digest(
            Digest::new_with_params(get_custom_crc32_reflected()),
            CRC32_ISCSI.check,
        );

        // CRC-32 forward
        check_digest(
            Digest::new_with_params(get_custom_crc32_forward()),
            CRC32_BZIP2.check,
        );

        // CRC-64 reflected
        check_digest(
            Digest::new_with_params(get_custom_crc64_reflected()),
            CRC64_NVME.check,
        );

        // CRC-64 forward
        check_digest(
            Digest::new_with_params(get_custom_crc64_forward()),
            CRC64_ECMA_182.check,
        );
    }

    fn check_digest(mut digest: Digest, check: u64) {
        digest.update(b"123");
        digest.update(b"456");
        digest.update(b"789");
        assert_eq!(digest.finalize(), check,);
    }

    #[test]
    fn test_1024_length() {
        for config in TEST_ALL_CONFIGS {
            test_length(1024, config);
        }
    }

    /// Skipping for Miri runs due to time constraints, underlying code already covered by other
    /// tests.
    #[test]
    #[cfg_attr(miri, ignore)]
    fn test_small_all_lengths() {
        for config in TEST_ALL_CONFIGS {
            // Test each length from 1 to 255
            for len in 1..=255 {
                test_length(len, config);
            }
        }
    }

    /// Skipping for Miri runs due to time constraints, underlying code already covered by other
    /// tests.
    #[test]
    #[cfg_attr(miri, ignore)]
    fn test_medium_lengths() {
        for config in TEST_ALL_CONFIGS {
            // Test each length from 256 to 1024, which should fold and include handling remainders
            for len in 256..=1024 {
                test_length(len, config);
            }
        }
    }

    /// Skipping for Miri runs due to time constraints, underlying code already covered by other
    /// tests.
    #[test]
    #[cfg_attr(miri, ignore)]
    fn test_large_lengths() {
        for config in TEST_ALL_CONFIGS {
            // Test 1 MiB just before, at, and just after the folding boundaries
            for len in 1048575..1048577 {
                test_length(len, config);
            }
        }
    }

    fn test_length(length: usize, config: &AnyCrcTestConfig) {
        let mut data = vec![0u8; length];
        rng().fill(&mut data[..]);

        // Calculate expected CRC using the reference implementation
        let expected = config.checksum_with_reference(&data);

        let result = checksum(config.get_algorithm(), &data);

        assert_eq!(
            result,
            expected,
            "Failed for algorithm: {:?}, length: {}, expected: {:#x}, got: {:#x}",
            config.get_algorithm(),
            length,
            expected,
            result
        );
    }

    #[test]
    fn test_combine() {
        for config in TEST_ALL_CONFIGS {
            let algorithm = config.get_algorithm();
            let check = config.get_check();

            // checksums
            let checksum1 = checksum(algorithm, "1234".as_ref());
            let checksum2 = checksum(algorithm, "56789".as_ref());

            // checksum_combine()
            assert_eq!(checksum_combine(algorithm, checksum1, checksum2, 5), check);

            // Digest
            let mut digest1 = Digest::new(algorithm);
            digest1.update("1234".as_ref());

            let mut digest2 = Digest::new(algorithm);
            digest2.update("56789".as_ref());

            digest1.combine(&digest2);

            assert_eq!(digest1.finalize(), check)
        }
    }

    #[test]
    fn test_combine_with_custom_params() {
        crate::cache::clear_cache();

        // CRC-32 reflected
        let crc32_params = get_custom_crc32_reflected();
        let checksum1 = checksum_with_params(crc32_params, "1234".as_ref());
        let checksum2 = checksum_with_params(crc32_params, "56789".as_ref());
        assert_eq!(
            checksum_combine_with_params(crc32_params, checksum1, checksum2, 5),
            CRC32_ISCSI.check,
        );

        // CRC-32 forward
        let crc32_params = get_custom_crc32_forward();
        let checksum1 = checksum_with_params(crc32_params, "1234".as_ref());
        let checksum2 = checksum_with_params(crc32_params, "56789".as_ref());
        assert_eq!(
            checksum_combine_with_params(crc32_params, checksum1, checksum2, 5),
            CRC32_BZIP2.check,
        );

        // CRC-64 reflected
        let crc64_params = get_custom_crc64_reflected();
        let checksum1 = checksum_with_params(crc64_params, "1234".as_ref());
        let checksum2 = checksum_with_params(crc64_params, "56789".as_ref());
        assert_eq!(
            checksum_combine_with_params(crc64_params, checksum1, checksum2, 5),
            CRC64_NVME.check,
        );

        // CRC-64 forward
        let crc64_params = get_custom_crc64_forward();
        let checksum1 = checksum_with_params(crc64_params, "1234".as_ref());
        let checksum2 = checksum_with_params(crc64_params, "56789".as_ref());
        assert_eq!(
            checksum_combine_with_params(crc64_params, checksum1, checksum2, 5),
            CRC64_ECMA_182.check,
        );
    }

    /// Skipping for Miri runs due to isolation constraints, underlying code other than I/O already
    /// covered by other tests.
    #[test]
    #[cfg_attr(miri, ignore)]
    #[cfg(feature = "std")]
    fn test_checksum_file() {
        // Create a test file with repeating zeros
        let test_file_path = "test/test_crc32_hash_file.bin";
        let data = vec![0u8; 1024 * 1024]; // 1 MiB of zeros
        if let Err(e) = write(test_file_path, &data) {
            eprintln!("Skipping test due to write error: {}", e);
            return;
        }

        for config in TEST_ALL_CONFIGS {
            let result = checksum_file(config.get_algorithm(), test_file_path, None).unwrap();
            assert_eq!(result, config.checksum_with_reference(&data));
        }

        std::fs::remove_file(test_file_path).unwrap();
    }

    /// Skipping for Miri runs due to isolation constraints, underlying code other than I/O already
    /// covered by other tests.
    #[test]
    #[cfg_attr(miri, ignore)]
    #[cfg(feature = "std")]
    fn test_checksum_file_with_custom_params() {
        crate::cache::clear_cache();

        // Create a test file with repeating zeros
        let test_file_path = "test/test_crc32_hash_file_custom.bin";
        let data = vec![0u8; 1024 * 1024]; // 1 MiB of zeros
        if let Err(e) = write(test_file_path, &data) {
            eprintln!("Skipping test due to write error: {}", e);
            return;
        }

        // CRC-32 reflected
        check_file(
            get_custom_crc32_reflected(),
            test_file_path,
            CRC32_ISCSI.check,
        );

        // CRC-32 forward
        check_file(
            get_custom_crc32_forward(),
            test_file_path,
            CRC32_BZIP2.check,
        );

        // CRC-64 reflected
        check_file(
            get_custom_crc64_reflected(),
            test_file_path,
            CRC64_NVME.check,
        );

        // CRC-64 forward
        check_file(
            get_custom_crc64_forward(),
            test_file_path,
            CRC64_ECMA_182.check,
        );

        std::fs::remove_file(test_file_path).unwrap();
    }

    #[cfg(feature = "std")]
    fn check_file(params: CrcParams, file_path: &str, check: u64) {
        let result = checksum_file_with_params(params, file_path, None).unwrap();
        assert_eq!(result, check);
    }

    /// The algorithms the count-wrap tests run: a reflected CRC of each of two widths and a forward
    /// one of each of two, none with an initial register of zero.
    const WRAP_ALGORITHMS: [CrcAlgorithm; 4] = [
        CrcAlgorithm::Crc32IsoHdlc,
        CrcAlgorithm::Crc64Xz,
        CrcAlgorithm::Crc32Bzip2,
        CrcAlgorithm::Crc16Ibm3740,
    ];

    fn combined(first: &Digest, second: &Digest) -> Digest {
        let mut digest = *first;
        digest.combine(second);
        digest
    }

    /// A digest of 2^64 bytes counts 0 of them, and is still a correct suffix.
    #[test]
    fn a_digest_whose_count_wrapped_combines_as_a_suffix() {
        for algorithm in WRAP_ALGORITHMS {
            let mut seed = Digest::new(algorithm);
            seed.update(&[0]);
            let mut half = seed;
            for _ in 0..63 {
                half = combined(&half, &half);
            }
            let large = combined(&half, &half);
            assert_eq!(half.get_amount(), 1 << 63);
            assert_eq!(large.get_amount(), 0);

            // Every byte is zero, so any grouping of as many bytes has the same checksum; here the
            // expected one appends suffixes whose counts did not wrap.
            let expected = combined(&large, &seed).finalize();
            assert_eq!(
                combined(&seed, &large).finalize(),
                expected,
                "{algorithm:?}"
            );
            if matches!(algorithm, CrcAlgorithm::Crc32IsoHdlc) {
                assert_eq!(expected, 0x41d9_12ff);
            }

            let twice = combined(&combined(&large, &half), &half);
            let both = combined(&large, &large);
            assert_eq!(both.finalize(), twice.finalize(), "{algorithm:?}");
            // Two wraps, reached by either route, carry the same shift.
            assert_eq!(
                combined(&seed, &both).finalize(),
                combined(&twice, &seed).finalize(),
                "{algorithm:?}"
            );
            assert_eq!(
                combined(&seed, &twice).finalize(),
                combined(&twice, &seed).finalize(),
                "{algorithm:?}"
            );

            let mut reused = large;
            reused.reset();
            reused.update(&[0]);
            assert_eq!(
                combined(&seed, &reused).finalize(),
                combined(&seed, &seed).finalize(),
                "{algorithm:?}"
            );
        }
    }

    /// An update that takes the byte count past `u64::MAX` wraps it, and the digest is the one a
    /// combine gives, as a prefix and as a suffix.
    #[test]
    fn updating_past_the_byte_count_wraps() {
        for algorithm in WRAP_ALGORITHMS {
            let mut one = Digest::new(algorithm);
            one.update(b"a");
            let mut full = one;
            for _ in 0..63 {
                full = combined(&full, &full);
                full.update(b"a");
            }
            assert_eq!(full.get_amount(), u64::MAX);

            let mut updated = full;
            updated.update(b"a");
            assert_eq!(updated.get_amount(), 0);
            assert_eq!(
                updated.finalize(),
                combined(&full, &one).finalize(),
                "{algorithm:?}"
            );
            assert_eq!(
                combined(&one, &updated).finalize(),
                combined(&updated, &one).finalize(),
                "{algorithm:?}"
            );
        }
    }

    /// Bits of an initial state at or above the width are not in the register.
    #[test]
    fn an_init_state_is_kept_to_its_width() {
        let data = [0xa5u8; 96];
        for algorithm in [CrcAlgorithm::Crc16Arc, CrcAlgorithm::Crc16Ibm3740] {
            for outside in [
                Digest::new_with_init_state(algorithm, 0x1_0000),
                Digest::try_new_with_init_state(algorithm, 0x1_0000).unwrap(),
            ] {
                let zero = Digest::new_with_init_state(algorithm, 0);
                assert_eq!(outside.get_state(), 0);
                assert_eq!(outside.finalize(), zero.finalize());

                let (mut whole, mut split, mut expected) = (outside, outside, zero);
                whole.update(&data);
                split.update(&data[..1]);
                split.update(&data[1..]);
                expected.update(&data);
                assert_eq!(whole.finalize(), expected.finalize(), "{algorithm:?}");
                assert_eq!(split.finalize(), expected.finalize(), "{algorithm:?}");
            }
        }
        let all = Digest::new_with_init_state(CrcAlgorithm::Crc64Xz, u64::MAX);
        assert_eq!(all.get_state(), u64::MAX);
    }

    /// A reflected CRC-64 by the definition, a bit at a time.
    fn bitwise_reflected_crc64(poly: u64, init: u64, data: &[u8]) -> u64 {
        let poly = poly.reverse_bits();
        data.iter().fold(init.reverse_bits(), |crc, &byte| {
            (0..8).fold(crc ^ u64::from(byte), |crc, _| {
                (crc >> 1) ^ (poly & 0u64.wrapping_sub(crc & 1))
            })
        })
    }

    /// A reflected CRC-64 is the definition's for a polynomial without an `x^0` term too.
    #[test]
    fn a_reflected_crc64_with_an_even_polynomial_is_the_definition() {
        let mut block = [0u8; 16];
        block[8] = 1;
        let params = CrcParams::try_new("custom", 64, 2, 0, true, 0, 0).unwrap();
        assert_eq!(checksum_with_params(params, &block), 0x4000_0000_0000_0000);

        let data: Vec<u8> = (0..70_000u32)
            .map(|i| (i.wrapping_mul(0x9E37_79B9) >> 24) as u8)
            .collect();
        for poly in [0, 2, 0x42F0_E1EB_A9EA_3692, 0x42F0_E1EB_A9EA_3693] {
            for init in [0, 0x1234_5678_9abc_def0] {
                let params = CrcParams::try_new("custom", 64, poly, init, true, 0, 0).unwrap();
                for len in [0usize, 1, 15, 16, 17, 127, 128, 129, 1000, 70_000] {
                    if cfg!(miri) && len > 1000 {
                        continue;
                    }
                    let data = &data[..len];
                    let expected = bitwise_reflected_crc64(poly, init, data);
                    assert_eq!(
                        checksum_with_params(params, data),
                        expected,
                        "poly {poly:#x} init {init:#x} length {len}"
                    );
                    for chunk in [7, 200, 4096] {
                        let mut digest = Digest::new_with_params(params);
                        for piece in data.chunks(chunk) {
                            digest.update(piece);
                        }
                        assert_eq!(
                            digest.finalize(),
                            expected,
                            "poly {poly:#x} init {init:#x} length {len} chunk {chunk}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    #[cfg(feature = "std")]
    fn a_vectored_write_hashes_what_it_counts() {
        use std::io::IoSlice;

        let bufs = [&b"12"[..], b"", b"3456", b"789"].map(IoSlice::new);
        let mut digest = Digest::new(CrcAlgorithm::Crc32IsoHdlc);
        assert_eq!(digest.write_vectored(&bufs).unwrap(), 9);
        assert_eq!(digest.get_amount(), 9);
        assert_eq!(digest.finalize(), 0xcbf43926);

        assert_eq!(countable_buffers([].into_iter()), (0, 0));
        assert_eq!(countable_buffers([2, 0, 4, 3].into_iter()), (4, 9));
        // A total of exactly `usize::MAX` fits; the first buffer past it and all after it wait.
        assert_eq!(
            countable_buffers([usize::MAX - 1, 1, 0].into_iter()),
            (3, usize::MAX)
        );
        assert_eq!(
            countable_buffers([5, usize::MAX - 5, 1, 0].into_iter()),
            (2, usize::MAX)
        );
        assert_eq!(countable_buffers([5, usize::MAX, 1].into_iter()), (1, 5));
    }

    /// Skipping for Miri runs due to isolation constraints, underlying code other than I/O already
    /// covered by other tests.
    #[test]
    #[cfg_attr(miri, ignore)]
    #[cfg(feature = "std")]
    fn test_writer() {
        // Create a test file with repeating zeros
        let test_file_path = "test/test_crc32_writer_file.bin";
        let data = vec![0u8; 1024 * 1024]; // 1 MiB of zeros
        if let Err(e) = std::fs::write(test_file_path, &data) {
            eprintln!("Skipping test due to write error: {}", e);
            return;
        }

        for config in TEST_ALL_CONFIGS {
            let mut digest = Digest::new(config.get_algorithm());
            let mut file = File::open(test_file_path).unwrap();
            std::io::copy(&mut file, &mut digest).unwrap();
            assert_eq!(digest.finalize(), config.checksum_with_reference(&data));
        }

        std::fs::remove_file(test_file_path).unwrap();
    }
    #[test]
    fn test_digest_reset() {
        for config in TEST_ALL_CONFIGS {
            let mut digest = Digest::new(config.get_algorithm());
            digest.update(b"42");
            digest.reset();
            digest.update(TEST_CHECK_STRING);
            assert_eq!(digest.finalize(), config.get_check());
        }
    }

    #[test]
    fn test_digest_finalize_reset() {
        for config in TEST_ALL_CONFIGS {
            let check = config.get_check();

            let mut digest = Digest::new(config.get_algorithm());
            digest.update(TEST_CHECK_STRING);
            assert_eq!(digest.finalize_reset(), check);

            digest.update(TEST_CHECK_STRING);
            assert_eq!(digest.finalize(), check);
        }
    }

    #[test]
    #[cfg(feature = "digest")]
    fn test_digest_finalize_into() {
        for config in TEST_ALL_CONFIGS {
            let mut digest = Digest::new(config.get_algorithm());
            digest.update(TEST_CHECK_STRING);

            match digest.params.width {
                5 | 8 => {
                    let mut output = [0u8; 1];
                    digest.finalize_into(&mut output).unwrap();
                    let result = output[0] as u64;
                    assert_eq!(result, config.get_check());
                }
                16 => {
                    let mut output = [0u8; 2];
                    digest.finalize_into(&mut output).unwrap();
                    let result = u16::from_be_bytes(output) as u64;
                    assert_eq!(result, config.get_check());
                }
                31 | 32 => {
                    let mut output = [0u8; 4];
                    digest.finalize_into(&mut output).unwrap();
                    let result = u32::from_be_bytes(output) as u64;
                    assert_eq!(result, config.get_check());
                }
                64 => {
                    let mut output = [0u8; 8];
                    digest.finalize_into(&mut output).unwrap();
                    let result = u64::from_be_bytes(output);
                    assert_eq!(result, config.get_check());
                }
                _ => panic!("Unsupported CRC width"),
            }
        }
    }

    #[test]
    #[cfg(feature = "digest")]
    fn test_digest_finalize_into_reset() {
        for config in TEST_ALL_CONFIGS {
            let mut digest = Digest::new(config.get_algorithm());
            digest.update(TEST_CHECK_STRING);

            let mut output: Vec<u8> = match digest.params.width {
                5 | 8 => vec![0u8; 1],
                16 => vec![0u8; 2],
                31 | 32 => vec![0u8; 4],
                64 => vec![0u8; 8],
                _ => panic!("Unsupported CRC width"),
            };

            digest.finalize_into_reset(&mut output).unwrap();
            let result = match output.len() {
                1 => output[0] as u64,
                2 => u16::from_be_bytes(output.try_into().unwrap()) as u64,
                4 => u32::from_be_bytes(output.try_into().unwrap()) as u64,
                8 => u64::from_be_bytes(output.try_into().unwrap()),
                _ => panic!("Unsupported CRC width"),
            };
            assert_eq!(result, config.get_check());

            digest.update(TEST_CHECK_STRING);
            assert_eq!(digest.finalize(), config.get_check());
        }
    }

    /// digest 0.11's `DynDigest` gives the bytes digest 0.10's does, through a trait object and
    /// after a reset, for every algorithm.
    #[cfg(all(feature = "digest", feature = "digest-0-10"))]
    #[test]
    fn test_digest_0_11_matches_digest_0_10() {
        for config in TEST_ALL_CONFIGS {
            let mut old: Box<dyn digest_0_10::DynDigest> =
                Box::new(Digest::new(config.get_algorithm()));
            let mut new: Box<dyn digest::DynDigest> = Box::new(Digest::new(config.get_algorithm()));
            assert_eq!(new.output_size(), old.output_size());

            for _ in 0..2 {
                old.update(TEST_CHECK_STRING);
                new.update(TEST_CHECK_STRING);
                let mut expected = vec![0u8; old.output_size()];
                let mut actual = vec![0u8; new.output_size()];
                old.finalize_into_reset(&mut expected).unwrap();
                new.finalize_into_reset(&mut actual).unwrap();
                assert_eq!(actual, expected, "{:?}", config.get_algorithm());
            }

            let mut short = vec![0u8; new.output_size() - 1];
            assert!(new.box_clone().finalize_into_reset(&mut short).is_err());
            new.update(TEST_CHECK_STRING);
            let actual = new.box_clone().finalize();
            let mut expected = vec![0u8; old.output_size()];
            old.update(TEST_CHECK_STRING);
            old.finalize_into_reset(&mut expected).unwrap();
            assert_eq!(&*actual, &expected[..], "{:?}", config.get_algorithm());
        }
    }

    /// Tests whether the FFI header is up-to-date
    #[test]
    #[cfg_attr(miri, ignore)]
    #[cfg_attr(
        target_family = "wasm",
        ignore = "regenerates the header from the host checkout"
    )]
    fn test_ffi_header() -> Result<(), String> {
        #[cfg(target_os = "windows")]
        {
            // Skip this test on Windows, since CRLF vs LF is a PITA
            eprintln!("Skipping test on Windows");

            return Ok(());
        }

        const HEADER: &str = "libcrc_turbo.h";

        let crate_dir = std::env::var("CARGO_MANIFEST_DIR").map_err(|error| error.to_string())?;

        let mut expected = Vec::new();
        cbindgen::Builder::new()
            .with_crate(crate_dir)
            .with_include_guard("CRC_TURBO_H")
            .with_header("/* crc_turbo library C/C++ API - Copyright 2025 Don MacAskill */\n/* This header is auto-generated. Do not edit directly. */\n")
            // exclude internal implementation functions
            .exclude_item("crc32_iscsi_impl")
            .exclude_item("crc32_iso_hdlc_impl")
            .exclude_item("get_iscsi_target")
            .exclude_item("get_iso_hdlc_target")
            .exclude_item("ISO_HDLC_TARGET")
            .exclude_item("ISCSI_TARGET")
            .exclude_item("CrcParams")
            // no C function takes it: the C library is built with `std`, which detects
            .exclude_item("CpuFeatures")
            .rename_item("Digest", "CrcTurboDigest")
            .with_style(Both)
            // generate C header
            .with_language(C)
            // with C++ compatibility
            .with_cpp_compat(true)
            .generate()
            .map_err(|error| error.to_string())?
            .write(&mut expected);

        // Convert the expected bytes to string for pattern replacement, since cbindgen
        // generates an annoying amount of empty contiguous newlines
        let header_content = String::from_utf8(expected).map_err(|error| error.to_string())?;

        // Replace excessive newlines (3 or more consecutive newlines) with 2 newlines
        let regex = regex::Regex::new(r"\n{3,}").map_err(|error| error.to_string())?;
        let cleaned_content = regex.replace_all(&header_content, "\n\n").to_string();

        // Convert back to bytes
        expected = cleaned_content.into_bytes();

        let actual = read(HEADER).map_err(|error| error.to_string())?;

        if expected != actual {
            write(HEADER, expected).map_err(|error| error.to_string())?;
            return Err(format!(
                "{HEADER} is not up-to-date, commit the generated file and try again"
            ));
        }

        Ok(())
    }

    fn get_custom_crc32_reflected() -> CrcParams {
        CrcParams::new(
            "Custom CRC-32/ISCSI",
            32,
            CRC32_ISCSI.poly,
            CRC32_ISCSI.init,
            CRC32_ISCSI.refin,
            CRC32_ISCSI.xorout,
            CRC32_ISCSI.check,
        )
    }

    fn get_custom_crc32_forward() -> CrcParams {
        CrcParams::new(
            "Custom CRC-32/BZIP2",
            32,
            CRC32_BZIP2.poly,
            CRC32_BZIP2.init,
            CRC32_BZIP2.refin,
            CRC32_BZIP2.xorout,
            CRC32_BZIP2.check,
        )
    }

    fn get_custom_crc64_reflected() -> CrcParams {
        CrcParams::new(
            "Custom CRC-64/NVME",
            64,
            CRC64_NVME.poly,
            CRC64_NVME.init,
            CRC64_NVME.refin,
            CRC64_NVME.xorout,
            CRC64_NVME.check,
        )
    }

    fn get_custom_crc64_forward() -> CrcParams {
        CrcParams::new(
            "Custom CRC-64/ECMA-182",
            64,
            CRC64_ECMA_182.poly,
            CRC64_ECMA_182.init,
            CRC64_ECMA_182.refin,
            CRC64_ECMA_182.xorout,
            CRC64_ECMA_182.check,
        )
    }

    #[test]
    #[allow(clippy::needless_range_loop)] // Intentionally testing indexed get_key() method
    fn test_crc_keys_storage_fold_256() {
        let test_keys = [
            1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23,
        ];
        let storage = CrcKeysStorage::from_keys_fold_256(test_keys);

        // Test valid key access
        for i in 0..23 {
            assert_eq!(storage.get_key(i), test_keys[i]);
        }

        // Test out-of-bounds access returns 0
        assert_eq!(storage.get_key(23), 0);
        assert_eq!(storage.get_key(24), 0);
        assert_eq!(storage.get_key(100), 0);

        // Test key count
        assert_eq!(storage.key_count(), 23);
    }

    #[test]
    #[allow(clippy::needless_range_loop)] // Intentionally testing indexed get_key() method
    fn test_crc_keys_storage_future_test() {
        let test_keys = [
            1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24,
            25,
        ];
        let storage = CrcKeysStorage::from_keys_fold_future_test(test_keys);

        // Test valid key access
        for i in 0..25 {
            assert_eq!(storage.get_key(i), test_keys[i]);
        }

        // Test out-of-bounds access returns 0
        assert_eq!(storage.get_key(25), 0);
        assert_eq!(storage.get_key(26), 0);
        assert_eq!(storage.get_key(100), 0);

        // Test key count
        assert_eq!(storage.key_count(), 25);
    }

    #[test]
    #[allow(clippy::needless_range_loop)] // Intentionally testing indexed get_key() and get_key_checked() methods
    fn test_crc_params_safe_accessors() {
        // Create a test CrcParams with known keys
        let test_keys = [
            1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23,
        ];
        let params = CrcParams {
            algorithm: CrcAlgorithm::Crc32IsoHdlc,
            name: "test",
            width: 32,
            poly: 0x04C11DB7,
            init: 0xFFFFFFFF,
            init_algorithm: 0xFFFFFFFF,
            refin: true,
            refout: true,
            xorout: 0xFFFFFFFF,
            check: 0xCBF43926,
            keys: CrcKeysStorage::from_keys_fold_256(test_keys),
        };

        // Test valid key access
        for i in 0..23 {
            assert_eq!(params.get_key(i), test_keys[i]);
            assert_eq!(params.get_key_checked(i), Some(test_keys[i]));
        }

        // Test out-of-bounds access
        assert_eq!(params.get_key(23), 0);
        assert_eq!(params.get_key(24), 0);
        assert_eq!(params.get_key(100), 0);

        assert_eq!(params.get_key_checked(23), None);
        assert_eq!(params.get_key_checked(24), None);
        assert_eq!(params.get_key_checked(100), None);

        // Test key count
        assert_eq!(params.key_count(), 23);
    }

    #[test]
    fn test_crc_keys_storage_const_constructors() {
        // Test that const constructors work in const context
        const TEST_KEYS_23: [u64; 23] = [1; 23];
        const TEST_KEYS_25: [u64; 25] = [2; 25];

        const STORAGE_256: CrcKeysStorage = CrcKeysStorage::from_keys_fold_256(TEST_KEYS_23);
        const STORAGE_FUTURE: CrcKeysStorage =
            CrcKeysStorage::from_keys_fold_future_test(TEST_KEYS_25);

        // Verify the const constructors work correctly
        assert_eq!(STORAGE_256.get_key(0), 1);
        assert_eq!(STORAGE_256.key_count(), 23);

        assert_eq!(STORAGE_FUTURE.get_key(0), 2);
        assert_eq!(STORAGE_FUTURE.key_count(), 25);
    }

    #[test]
    fn test_crc_keys_storage_bounds_safety() {
        let storage_256 = CrcKeysStorage::from_keys_fold_256([42; 23]);
        let storage_future = CrcKeysStorage::from_keys_fold_future_test([84; 25]);

        // Test edge cases for bounds checking
        assert_eq!(storage_256.get_key(22), 42); // Last valid index
        assert_eq!(storage_256.get_key(23), 0); // First invalid index

        assert_eq!(storage_future.get_key(24), 84); // Last valid index
        assert_eq!(storage_future.get_key(25), 0); // First invalid index

        // Test very large indices
        assert_eq!(storage_256.get_key(usize::MAX), 0);
        assert_eq!(storage_future.get_key(usize::MAX), 0);
    }
}
