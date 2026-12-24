//! 32-bit arm (ARMv8 in AArch32 state, the A and R profiles): whole-buffer kernels in assembly,
//! chosen by the tier selected from the kernel's HWCAP bits and from the features the program
//! gave `assume_cpu_features`. `build.rs` decides which targets compile them.
//!
//! - CRC-32/ISO-HDLC and CRC-32/ISCSI run the CRC32 instructions where the CPU has them: three
//!   streams joined by a table shift without PMULL, PMULL lanes reduced by the CRC32
//!   instructions with it ([`crc32`]).
//! - Every other CRC of up to 32 bits and CRC-64, and those two on a CPU with PMULL and no CRC32
//!   instructions, take the PMULL fold ([`fold`]) from its minimum length.
//! - Everything else, buffers shorter than that minimum, and every CRC on a CPU with neither,
//!   take the table path.
//!
//! Each kernel selects the instructions it uses with `.arch` and `.arch_extension` and ends with
//! `arm_kernel_end!()`: ARMv7 of the target's profile and the target's own floating-point unit, so
//! the CRC32, PMULL and NEON instructions it enabled are not available to later assembly.

use crate::feature_detection::{CpuFeatures, PerformanceTier};
use crate::CrcParams;

mod crc32;
mod fold;
#[cfg(test)]
mod tests;

/// The features detection finds: the kernel's HWCAP bits on Linux and Android, none elsewhere or
/// where they cannot be read. They come from libc's `getauxval` with `std` or with the feature of
/// that name, and from `/proc/self/auxv` without either. Read when the tier is chosen.
pub(crate) fn detect() -> CpuFeatures {
    #[cfg(all(
        any(feature = "std", feature = "getauxval"),
        any(target_os = "linux", target_os = "android"),
        not(miri)
    ))]
    {
        auxval_features()
    }
    #[cfg(all(
        not(any(feature = "std", feature = "getauxval")),
        any(target_os = "linux", target_os = "android"),
        not(miri)
    ))]
    {
        let (hwcap, hwcap2) = crate::arch::linux::hwcaps();
        crate::feature_detection::arm_hwcap_features(hwcap, hwcap2)
    }
    #[cfg(not(all(any(target_os = "linux", target_os = "android"), not(miri))))]
    {
        CpuFeatures::NONE
    }
}

/// The features in the kernel's HWCAP bits, from libc's `getauxval`.
#[cfg(all(
    any(test, feature = "std", feature = "getauxval"),
    any(target_os = "linux", target_os = "android"),
    not(miri)
))]
pub(crate) fn auxval_features() -> CpuFeatures {
    let (hwcap, hwcap2) = crate::feature_detection::libc_hwcaps();
    crate::feature_detection::arm_hwcap_features(hwcap, hwcap2)
}

/// Whether `tier` has PMULL, and whether it has the CRC32 instructions.
#[inline(always)]
pub(crate) fn tier_features(tier: PerformanceTier) -> (bool, bool) {
    match tier {
        PerformanceTier::ArmNeonPmullCrc => (true, true),
        PerformanceTier::ArmNeonPmull => (true, false),
        PerformanceTier::ArmCrc => (false, true),
        _ => (false, false),
    }
}

/// The CRC state after `bytes`, through the kernels of `tier`.
///
/// # Safety
/// The CPU has the instructions of `tier`.
#[inline(always)]
pub(crate) unsafe fn update(
    tier: PerformanceTier,
    state: u64,
    bytes: &[u8],
    params: &CrcParams,
) -> u64 {
    use crate::crc32::consts::{CRC32_ISCSI, CRC32_ISO_HDLC};

    let (pmull, crc) = tier_features(tier);
    if crc && params.width == 32 && params.refin {
        if params.poly == CRC32_ISO_HDLC.poly {
            return crc32::iso_hdlc(state as u32, bytes, pmull) as u64;
        }
        if params.poly == CRC32_ISCSI.poly {
            return crc32::iscsi(state as u32, bytes, pmull) as u64;
        }
    }
    if pmull && bytes.len() >= fold::min_len(params.width) {
        return fold::update(state, bytes, params);
    }
    crate::arch::software::update(state, bytes, params)
}
