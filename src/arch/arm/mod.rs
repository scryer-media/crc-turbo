//! 32-bit arm (ARMv7-A, and ARMv8 in AArch32 state): whole-buffer kernels in assembly, chosen
//! by the tier detection selected from the kernel's HWCAP bits.
//!
//! - CRC-32/ISO-HDLC and CRC-32/ISCSI run the CRC32 instructions where the CPU has them: three
//!   streams joined by a table shift without PMULL, PMULL lanes reduced by the CRC32
//!   instructions with it ([`crc32`]).
//! - Every other CRC-16, CRC-32 and CRC-64, and those two on a CPU with PMULL and no CRC32
//!   instructions, take the PMULL fold ([`fold`]) from its minimum length.
//! - Everything else, buffers shorter than that minimum, and every CRC on a CPU with neither,
//!   take the table path.
//!
//! Each kernel selects the instructions it uses with `.arch` and `.arch_extension` and ends with
//! `arm_kernel_end!()`: `.arch armv7-a` and the target's own floating-point unit, so the CRC32,
//! PMULL and NEON instructions it enabled are not available to later assembly.

use crate::feature_detection::PerformanceTier;
use crate::CrcParams;

mod crc32;
mod fold;
#[cfg(test)]
mod tests;

/// Whether the CPU has NEON with PMULL, and whether it has the CRC32 instructions, from the
/// kernel's HWCAP bits. Read once, when the tier is chosen; another OS reports neither.
pub(crate) fn detect() -> (bool, bool) {
    #[cfg(all(any(target_os = "linux", target_os = "android"), not(miri)))]
    {
        use core::ffi::c_ulong;

        extern "C" {
            fn getauxval(kind: c_ulong) -> c_ulong;
        }
        const AT_HWCAP: c_ulong = 16;
        const AT_HWCAP2: c_ulong = 26;
        const HWCAP_NEON: c_ulong = 1 << 12;
        const HWCAP2_PMULL: c_ulong = 1 << 1;
        const HWCAP2_CRC32: c_ulong = 1 << 4;

        // SAFETY: getauxval reads the process's auxiliary vector and returns 0 for a type it
        // does not hold
        let (hwcap, hwcap2) = unsafe { (getauxval(AT_HWCAP), getauxval(AT_HWCAP2)) };
        (
            hwcap & HWCAP_NEON != 0 && hwcap2 & HWCAP2_PMULL != 0,
            hwcap2 & HWCAP2_CRC32 != 0,
        )
    }
    #[cfg(not(all(any(target_os = "linux", target_os = "android"), not(miri))))]
    {
        (false, false)
    }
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
