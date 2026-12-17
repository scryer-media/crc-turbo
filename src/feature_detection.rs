// Copyright 2025 Don MacAskill. Licensed under MIT or Apache-2.0.

//! Feature detection system for safe and efficient hardware acceleration across different
//! platforms.

#[cfg(all(
    not(feature = "std"),
    any(target_arch = "aarch64", target_arch = "x86", target_arch = "x86_64")
))]
use spin::Once;
#[cfg(all(
    feature = "std",
    any(
        target_arch = "aarch64",
        target_arch = "arm",
        target_arch = "x86",
        target_arch = "x86_64"
    )
))]
use std::sync::OnceLock;

#[cfg(all(feature = "alloc", not(feature = "std")))]
extern crate alloc;
#[cfg(all(
    feature = "alloc",
    not(feature = "std"),
    any(target_arch = "aarch64", target_arch = "x86", target_arch = "x86_64")
))]
use alloc::string::{String, ToString};
#[cfg(any(
    test,
    all(
        feature = "std",
        any(
            target_arch = "aarch64",
            target_arch = "arm",
            target_arch = "x86",
            target_arch = "x86_64"
        )
    )
))]
use std::string::{String, ToString};

/// Global ArchOps instance cache - initialized once based on feature detection results
#[cfg(all(
    feature = "std",
    any(
        target_arch = "aarch64",
        target_arch = "arm",
        target_arch = "x86",
        target_arch = "x86_64"
    )
))]
static ARCH_OPS_INSTANCE: OnceLock<ArchOpsInstance> = OnceLock::new();
#[cfg(all(
    not(feature = "std"),
    any(target_arch = "aarch64", target_arch = "x86", target_arch = "x86_64")
))]
static ARCH_OPS_INSTANCE: Once<ArchOpsInstance> = Once::new();

/// Performance tiers representing different hardware capability levels
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)] // Some variants may not be constructed on all target architectures
pub enum PerformanceTier {
    // AArch64 tiers
    AArch64AesSha3,
    AArch64Aes,

    // x86_64 tiers
    X86_64Avx512Vpclmulqdq,
    X86_64Avx512Pclmulqdq,
    X86_64Avx2Vpclmulqdq,
    X86_64SsePclmulqdq,

    // x86 tiers
    X86SsePclmulqdq,

    // 32-bit arm tiers
    ArmNeonPmullCrc,
    ArmNeonPmull,
    ArmCrc,

    // Fallback
    SoftwareTable,
}

/// Architecture-specific capabilities
#[derive(Debug, Clone, Copy)]
#[allow(dead_code)] // Some fields may not be read on all target architectures
pub struct ArchCapabilities {
    // AArch64 features, and 32-bit arm's, where `has_aes` is NEON with PMULL
    pub has_aes: bool, // provides PMULL support for CRC calculations (NEON is implicit)
    pub has_crc: bool, // provides native CRC32 instructions for fusion techniques
    pub has_sha3: bool, // requires 'aes', provides EOR3 for XOR3 operations

    // x86/x86_64 features
    pub has_sse41: bool,
    pub has_sse42: bool, // provides native CRC32C instructions for fusion techniques
    pub has_pclmulqdq: bool,
    pub has_avx512vl: bool, // with avx512bw; implicitly enables avx512f, has XOR3 operations
    pub has_vpclmulqdq: bool,
    pub has_avx2: bool, // with vpclmulqdq and no avx512vl, enables the 256-bit tier
}

/// Helper function to convert a performance tier to a human-readable target string
/// Format: {architecture}-{intrinsics-family}-{intrinsics-features}
#[cfg(any(
    test,
    all(
        feature = "alloc",
        any(
            target_arch = "aarch64",
            all(target_arch = "arm", feature = "std"),
            target_arch = "x86",
            target_arch = "x86_64"
        )
    )
))]
#[inline(always)]
fn tier_to_target_string(tier: PerformanceTier) -> String {
    match tier {
        PerformanceTier::AArch64AesSha3 => "aarch64-neon-pmull-sha3".to_string(),
        PerformanceTier::AArch64Aes => "aarch64-neon-pmull".to_string(),
        PerformanceTier::X86_64Avx512Vpclmulqdq => "x86_64-avx512-vpclmulqdq".to_string(),
        PerformanceTier::X86_64Avx512Pclmulqdq => "x86_64-avx512-pclmulqdq".to_string(),
        // One tier on both x86 targets, named for the target it runs on.
        PerformanceTier::X86_64Avx2Vpclmulqdq if cfg!(target_arch = "x86") => {
            "x86-avx2-vpclmulqdq".to_string()
        }
        PerformanceTier::X86_64Avx2Vpclmulqdq => "x86_64-avx2-vpclmulqdq".to_string(),
        PerformanceTier::X86_64SsePclmulqdq => "x86_64-sse-pclmulqdq".to_string(),
        PerformanceTier::X86SsePclmulqdq => "x86-sse-pclmulqdq".to_string(),
        PerformanceTier::ArmNeonPmullCrc => "arm-neon-pmull-crc".to_string(),
        PerformanceTier::ArmNeonPmull => "arm-neon-pmull".to_string(),
        PerformanceTier::ArmCrc => "arm-scalar-crc".to_string(),
        PerformanceTier::SoftwareTable => "software-fallback-tables".to_string(),
    }
}

/// Detect architecture-specific capabilities combining compile-time and runtime checks
///
/// # Safety
/// Uses runtime feature detection which may access CPU-specific registers
#[cfg(any(
    target_arch = "aarch64",
    all(target_arch = "arm", feature = "std"),
    target_arch = "x86",
    target_arch = "x86_64"
))]
unsafe fn detect_arch_capabilities() -> ArchCapabilities {
    #[cfg(target_arch = "aarch64")]
    {
        detect_aarch64_features()
    }

    #[cfg(all(target_arch = "arm", feature = "std"))]
    {
        let (has_aes, has_crc) = crate::arch::arm::detect();
        ArchCapabilities {
            has_aes,
            has_crc,
            has_sha3: false,
            has_sse41: false,
            has_sse42: false,
            has_pclmulqdq: false,
            has_avx512vl: false,
            has_vpclmulqdq: false,
            has_avx2: false,
        }
    }

    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    {
        detect_x86_features()
    }

    #[cfg(not(any(
        target_arch = "aarch64",
        target_arch = "arm",
        target_arch = "x86",
        target_arch = "x86_64"
    )))]
    {
        // Other architectures use software fallback
        ArchCapabilities {
            has_aes: false,
            has_crc: false,
            has_sha3: false,
            has_sse41: false,
            has_sse42: false,
            has_pclmulqdq: false,
            has_avx512vl: false,
            has_vpclmulqdq: false,
            has_avx2: false,
        }
    }
}

/// AArch64-specific feature detection
///
/// Note: NEON is always available on AArch64 and is implicitly enabled by AES support.
/// AES support provides the PMULL instructions needed for CRC calculations.
#[inline(always)]
#[cfg(all(target_arch = "aarch64", feature = "std"))]
unsafe fn detect_aarch64_features() -> ArchCapabilities {
    use std::arch::is_aarch64_feature_detected;

    // AES is available on essentially all AArch64 CPUs and provides the PMULL instructions
    let has_aes = is_aarch64_feature_detected!("aes");

    // CRC provides native CRC32 instructions for fusion techniques
    let has_crc = is_aarch64_feature_detected!("crc");

    // SHA3 is available on modern Aarch64 CPUs, and provides the EOR3 instruction for efficient
    // XOR3 operations.
    let has_sha3 = is_aarch64_feature_detected!("sha3");

    ArchCapabilities {
        has_aes,
        has_crc,
        has_sha3,
        has_sse41: false,
        has_sse42: false,
        has_pclmulqdq: false,
        has_avx512vl: false,
        has_vpclmulqdq: false,
        has_avx2: false,
    }
}

#[inline(always)]
#[cfg(all(target_arch = "aarch64", not(feature = "std")))]
unsafe fn detect_aarch64_features() -> ArchCapabilities {
    ArchCapabilities {
        has_aes: cfg!(target_feature = "aes"),
        has_crc: cfg!(target_feature = "crc"),
        has_sha3: cfg!(target_feature = "sha3"),
        has_sse41: false,
        has_sse42: false,
        has_pclmulqdq: false,
        has_avx512vl: false,
        has_vpclmulqdq: false,
        has_avx2: false,
    }
}

/// Whether the AVX-512 tiers may run, which `has_avx512vl` records. Their kernels need AVX512VL
/// and also shuffle bytes across 512-bit vectors, which is AVX512BW. Every CPU with AVX512VL
/// ships AVX512BW; a hypervisor that masks it, or a `no_std` target that enables AVX512VL
/// alone, gets the tiers below. Both detection paths decide through this one rule.
#[inline(always)]
#[cfg(any(target_arch = "x86", target_arch = "x86_64", test))]
const fn avx512_tiers_usable(has_pclmulqdq: bool, has_avx512vl: bool, has_avx512bw: bool) -> bool {
    has_pclmulqdq && has_avx512vl && has_avx512bw
}

/// x86/x86_64-specific feature detection
#[inline(always)]
#[cfg(all(any(target_arch = "x86", target_arch = "x86_64"), feature = "std"))]
unsafe fn detect_x86_features() -> ArchCapabilities {
    use std::arch::is_x86_feature_detected;

    // SSE 4.1 and PCLMULQDQ support are the baseline for hardware acceleration
    let has_sse41 = is_x86_feature_detected!("sse4.1");
    let has_pclmulqdq = has_sse41 && is_x86_feature_detected!("pclmulqdq");

    let has_avx512vl = avx512_tiers_usable(
        has_pclmulqdq,
        is_x86_feature_detected!("avx512vl"),
        is_x86_feature_detected!("avx512bw"),
    );
    // VPCLMULQDQ is its own CPUID feature, not part of AVX-512: AMD Zen 3 and Intel Alder Lake
    // through Arrow Lake have it with AVX2 and no AVX-512, and use the 256-bit tier.
    let has_vpclmulqdq = has_pclmulqdq && is_x86_feature_detected!("vpclmulqdq");
    let has_avx2 = is_x86_feature_detected!("avx2");
    // SSE 4.2 provides native CRC32C instructions for fusion techniques
    let has_sse42 = is_x86_feature_detected!("sse4.2");

    ArchCapabilities {
        has_aes: false,
        has_crc: false,
        has_sha3: false,
        has_sse41,
        has_sse42,
        has_pclmulqdq,
        has_avx512vl,
        has_vpclmulqdq,
        has_avx2,
    }
}

#[inline(always)]
#[cfg(all(any(target_arch = "x86", target_arch = "x86_64"), not(feature = "std")))]
unsafe fn detect_x86_features() -> ArchCapabilities {
    let has_sse41 = cfg!(target_feature = "sse4.1");
    let has_sse42 = cfg!(target_feature = "sse4.2");
    let has_pclmulqdq = has_sse41 && cfg!(target_feature = "pclmulqdq");
    let has_avx512vl = avx512_tiers_usable(
        has_pclmulqdq,
        cfg!(target_feature = "avx512vl"),
        cfg!(target_feature = "avx512bw"),
    );
    let has_vpclmulqdq = has_pclmulqdq && cfg!(target_feature = "vpclmulqdq");
    let has_avx2 = cfg!(target_feature = "avx2");

    ArchCapabilities {
        has_aes: false,
        has_crc: false,
        has_sha3: false,
        has_sse41,
        has_sse42,
        has_pclmulqdq,
        has_avx512vl,
        has_vpclmulqdq,
        has_avx2,
    }
}

/// Select the appropriate performance tier based on detected capabilities
#[inline(always)]
#[allow(unused)]
pub(crate) fn select_performance_tier(capabilities: &ArchCapabilities) -> PerformanceTier {
    #[cfg(target_arch = "aarch64")]
    {
        if capabilities.has_sha3 && capabilities.has_aes {
            return PerformanceTier::AArch64AesSha3;
        }

        if capabilities.has_aes {
            return PerformanceTier::AArch64Aes;
        }
    }

    #[cfg(target_arch = "x86_64")]
    {
        if capabilities.has_vpclmulqdq && capabilities.has_avx512vl {
            return PerformanceTier::X86_64Avx512Vpclmulqdq;
        }
        if capabilities.has_avx512vl {
            return PerformanceTier::X86_64Avx512Pclmulqdq;
        }
        if capabilities.has_vpclmulqdq && capabilities.has_avx2 {
            return PerformanceTier::X86_64Avx2Vpclmulqdq;
        }
        if capabilities.has_pclmulqdq {
            return PerformanceTier::X86_64SsePclmulqdq;
        }
    }

    #[cfg(target_arch = "x86")]
    {
        if capabilities.has_vpclmulqdq && capabilities.has_avx2 {
            return PerformanceTier::X86_64Avx2Vpclmulqdq;
        }
        if capabilities.has_pclmulqdq {
            return PerformanceTier::X86SsePclmulqdq;
        }
    }

    #[cfg(all(target_arch = "arm", feature = "std"))]
    {
        match (capabilities.has_aes, capabilities.has_crc) {
            (true, true) => return PerformanceTier::ArmNeonPmullCrc,
            (true, false) => return PerformanceTier::ArmNeonPmull,
            (false, true) => return PerformanceTier::ArmCrc,
            (false, false) => {}
        }
    }

    // Fallback to software implementation
    PerformanceTier::SoftwareTable
}

/// Enum that holds the different ArchOps implementations for compile-time dispatch
/// This avoids the need for trait objects while still providing factory-based selection
#[cfg(any(
    target_arch = "aarch64",
    all(target_arch = "arm", feature = "std"),
    target_arch = "x86",
    target_arch = "x86_64"
))]
#[derive(Debug, Clone, Copy)]
pub enum ArchOpsInstance {
    #[cfg(target_arch = "aarch64")]
    Aarch64Aes(crate::arch::aarch64::aes::Aarch64AesOps),
    #[cfg(target_arch = "aarch64")]
    Aarch64AesSha3(crate::arch::aarch64::aes_sha3::Aarch64AesSha3Ops),
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    X86SsePclmulqdq(crate::arch::x86::sse::X86SsePclmulqdqOps),
    #[cfg(target_arch = "x86_64")]
    X86_64Avx512Pclmulqdq(crate::arch::x86_64::avx512::X86_64Avx512PclmulqdqOps),
    #[cfg(target_arch = "x86_64")]
    X86_64Avx512Vpclmulqdq(crate::arch::x86_64::avx512_vpclmulqdq::X86_64Avx512VpclmulqdqOps),
    /// The AVX2 and VPCLMULQDQ tier, on either x86 target
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    X86_64Avx2Vpclmulqdq(crate::arch::x86::avx2_vpclmulqdq::X86_64Avx2VpclmulqdqOps),
    /// 32-bit arm with NEON, PMULL and the CRC32 instructions; its kernels are in `arch::arm`
    #[cfg(target_arch = "arm")]
    ArmNeonPmullCrc,
    /// 32-bit arm with NEON and PMULL
    #[cfg(target_arch = "arm")]
    ArmNeonPmull,
    /// 32-bit arm with the CRC32 instructions alone
    #[cfg(target_arch = "arm")]
    ArmCrc,
    /// Software fallback - no ArchOps struct needed
    SoftwareFallback,
}

#[cfg(any(
    target_arch = "aarch64",
    all(target_arch = "arm", feature = "std"),
    target_arch = "x86",
    target_arch = "x86_64"
))]
impl ArchOpsInstance {
    #[inline(always)]
    #[cfg_attr(not(feature = "alloc"), allow(dead_code))]
    pub fn get_tier(&self) -> PerformanceTier {
        match self {
            #[cfg(target_arch = "aarch64")]
            ArchOpsInstance::Aarch64Aes(_) => PerformanceTier::AArch64Aes,
            #[cfg(target_arch = "aarch64")]
            ArchOpsInstance::Aarch64AesSha3(_) => PerformanceTier::AArch64AesSha3,
            #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
            ArchOpsInstance::X86SsePclmulqdq(_) => PerformanceTier::X86SsePclmulqdq,
            #[cfg(target_arch = "x86_64")]
            ArchOpsInstance::X86_64Avx512Pclmulqdq(_) => PerformanceTier::X86_64Avx512Pclmulqdq,
            #[cfg(target_arch = "x86_64")]
            ArchOpsInstance::X86_64Avx512Vpclmulqdq(_) => PerformanceTier::X86_64Avx512Vpclmulqdq,
            #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
            ArchOpsInstance::X86_64Avx2Vpclmulqdq(_) => PerformanceTier::X86_64Avx2Vpclmulqdq,
            #[cfg(target_arch = "arm")]
            ArchOpsInstance::ArmNeonPmullCrc => PerformanceTier::ArmNeonPmullCrc,
            #[cfg(target_arch = "arm")]
            ArchOpsInstance::ArmNeonPmull => PerformanceTier::ArmNeonPmull,
            #[cfg(target_arch = "arm")]
            ArchOpsInstance::ArmCrc => PerformanceTier::ArmCrc,
            ArchOpsInstance::SoftwareFallback => PerformanceTier::SoftwareTable,
        }
    }

    /// Get a human-readable target string describing the active configuration
    #[cfg(all(
        feature = "alloc",
        any(
            target_arch = "aarch64",
            all(target_arch = "arm", feature = "std"),
            target_arch = "x86",
            target_arch = "x86_64"
        )
    ))]
    #[inline(always)]
    pub fn get_target_string(&self) -> String {
        tier_to_target_string(self.get_tier())
    }
}

/// Get the global ArchOps instance (thread-safe, initialized once based on feature detection)
///
/// This function provides access to the cached ArchOps instance that was selected based on
/// feature detection results at library initialization time, eliminating runtime feature
/// detection overhead from hot paths. Inlined, so that a checksum loads the tier and branches
/// on it in place instead of first calling out to fetch it.
#[cfg(all(
    feature = "std",
    any(
        target_arch = "aarch64",
        target_arch = "arm",
        target_arch = "x86",
        target_arch = "x86_64"
    )
))]
#[inline]
pub fn get_arch_ops() -> &'static ArchOpsInstance {
    ARCH_OPS_INSTANCE.get_or_init(create_arch_ops)
}

#[cfg(all(
    not(feature = "std"),
    any(target_arch = "aarch64", target_arch = "x86", target_arch = "x86_64")
))]
#[inline]
pub fn get_arch_ops() -> &'static ArchOpsInstance {
    ARCH_OPS_INSTANCE.call_once(create_arch_ops)
}

/// Factory function that creates the appropriate ArchOps struct based on cached feature detection
///
/// This function uses the cached feature detection results to select the optimal
/// architecture-specific implementation at library initialization time, eliminating
/// runtime feature detection overhead from hot paths.
#[cfg(any(
    target_arch = "aarch64",
    all(target_arch = "arm", feature = "std"),
    target_arch = "x86",
    target_arch = "x86_64"
))]
#[cold]
fn create_arch_ops() -> ArchOpsInstance {
    let capabilities = unsafe { detect_arch_capabilities() };

    #[cfg(feature = "std")]
    let forced_owned = std::env::var(TIER_ENV).ok();
    #[cfg(feature = "std")]
    let forced = forced_owned.as_deref();
    #[cfg(not(feature = "std"))]
    let forced: Option<&str> = None;

    let tier = choose_tier(&capabilities, forced);
    // The CPU model is read with `std`, as for the other plans chosen by model. Miri does not
    // run the CPUID instruction, and its CPU is not one of these parts.
    #[cfg(all(feature = "std", target_arch = "x86_64", not(miri)))]
    if ecore_generic_plan(tier, crate::crc32::fusion::is_intel_ecore()) {
        crate::arch::set_ecore_generic_plan();
    }

    create_arch_ops_from_tier(tier)
}

/// Whether the generic fold takes the E-core plan, `crate::arch::fold_x86_64_avx2_ecore`: on
/// Intel's E-core parts, and only when the tier is `x86_64-avx2-vpclmulqdq`. The tier itself
/// does not change, and neither does anything below 128 bytes.
#[cfg(target_arch = "x86_64")]
#[cfg_attr(not(all(feature = "std", not(miri))), allow(dead_code))]
pub(crate) fn ecore_generic_plan(tier: PerformanceTier, intel_ecore: bool) -> bool {
    intel_ecore && tier == PerformanceTier::X86_64Avx2Vpclmulqdq
}

/// The environment variable that pins the performance tier, read once when the first CRC is
/// computed, and only with the `std` feature.
///
/// Its value is a target string as [`crate::get_calculator_target`] reports it, such as
/// `x86_64-sse-pclmulqdq` or `software-fallback-tables`. It exists to measure one tier against
/// another on the same binary and to run a tier on a CPU that would select a wider one. It only
/// ever narrows the choice: a tier this CPU lacks the instructions for is ignored, as is a value
/// that names no tier, and detection decides as if the variable were unset.
pub const TIER_ENV: &str = "CRC_TURBO_TIER";

#[cfg(any(
    target_arch = "aarch64",
    all(target_arch = "arm", feature = "std"),
    target_arch = "x86",
    target_arch = "x86_64"
))]
/// The tier a target string names, if any.
fn tier_from_target(target: &str) -> Option<PerformanceTier> {
    Some(match target.trim() {
        "aarch64-neon-pmull-sha3" => PerformanceTier::AArch64AesSha3,
        "aarch64-neon-pmull" => PerformanceTier::AArch64Aes,
        "x86_64-avx512-vpclmulqdq" => PerformanceTier::X86_64Avx512Vpclmulqdq,
        "x86_64-avx512-pclmulqdq" => PerformanceTier::X86_64Avx512Pclmulqdq,
        "x86_64-avx2-vpclmulqdq" | "x86-avx2-vpclmulqdq" => PerformanceTier::X86_64Avx2Vpclmulqdq,
        "x86_64-sse-pclmulqdq" => PerformanceTier::X86_64SsePclmulqdq,
        "x86-sse-pclmulqdq" => PerformanceTier::X86SsePclmulqdq,
        "arm-neon-pmull-crc" => PerformanceTier::ArmNeonPmullCrc,
        "arm-neon-pmull" => PerformanceTier::ArmNeonPmull,
        "arm-scalar-crc" => PerformanceTier::ArmCrc,
        "software-fallback-tables" => PerformanceTier::SoftwareTable,
        _ => return None,
    })
}

#[cfg(any(
    target_arch = "aarch64",
    all(target_arch = "arm", feature = "std"),
    target_arch = "x86",
    target_arch = "x86_64"
))]
/// Whether this build can run `tier` on a CPU with `capabilities`.
fn tier_supported(tier: PerformanceTier, capabilities: &ArchCapabilities) -> bool {
    match tier {
        PerformanceTier::AArch64AesSha3 => {
            cfg!(target_arch = "aarch64") && capabilities.has_aes && capabilities.has_sha3
        }
        PerformanceTier::AArch64Aes => cfg!(target_arch = "aarch64") && capabilities.has_aes,
        PerformanceTier::X86_64Avx512Vpclmulqdq => {
            cfg!(target_arch = "x86_64") && capabilities.has_avx512vl && capabilities.has_vpclmulqdq
        }
        PerformanceTier::X86_64Avx512Pclmulqdq => {
            cfg!(target_arch = "x86_64") && capabilities.has_avx512vl
        }
        PerformanceTier::X86_64Avx2Vpclmulqdq => {
            cfg!(any(target_arch = "x86", target_arch = "x86_64"))
                && capabilities.has_avx2
                && capabilities.has_vpclmulqdq
        }
        // Both names select the one SSE implementation, which runs on either x86 target.
        PerformanceTier::X86_64SsePclmulqdq | PerformanceTier::X86SsePclmulqdq => {
            cfg!(any(target_arch = "x86", target_arch = "x86_64")) && capabilities.has_pclmulqdq
        }
        PerformanceTier::ArmNeonPmullCrc => {
            cfg!(target_arch = "arm") && capabilities.has_aes && capabilities.has_crc
        }
        PerformanceTier::ArmNeonPmull => cfg!(target_arch = "arm") && capabilities.has_aes,
        PerformanceTier::ArmCrc => cfg!(target_arch = "arm") && capabilities.has_crc,
        PerformanceTier::SoftwareTable => true,
    }
}

#[cfg(any(
    target_arch = "aarch64",
    all(target_arch = "arm", feature = "std"),
    target_arch = "x86",
    target_arch = "x86_64"
))]
/// The tier to run: the forced one when it names a tier this CPU can run, otherwise the one
/// detection selects.
fn choose_tier(capabilities: &ArchCapabilities, forced: Option<&str>) -> PerformanceTier {
    forced
        .and_then(tier_from_target)
        .filter(|&tier| tier_supported(tier, capabilities))
        .unwrap_or_else(|| select_performance_tier(capabilities))
}

/// Helper function to create ArchOpsInstance from a performance tier
#[cfg(any(
    target_arch = "aarch64",
    all(target_arch = "arm", feature = "std"),
    target_arch = "x86",
    target_arch = "x86_64"
))]
fn create_arch_ops_from_tier(tier: PerformanceTier) -> ArchOpsInstance {
    match tier {
        #[cfg(target_arch = "aarch64")]
        PerformanceTier::AArch64AesSha3 => {
            use crate::arch::aarch64::aes_sha3::Aarch64AesSha3Ops;
            ArchOpsInstance::Aarch64AesSha3(Aarch64AesSha3Ops::new())
        }
        #[cfg(target_arch = "aarch64")]
        PerformanceTier::AArch64Aes => {
            use crate::arch::aarch64::aes::Aarch64AesOps;
            ArchOpsInstance::Aarch64Aes(Aarch64AesOps)
        }
        #[cfg(target_arch = "x86_64")]
        PerformanceTier::X86_64Avx512Vpclmulqdq => {
            use crate::arch::x86_64::avx512_vpclmulqdq::X86_64Avx512VpclmulqdqOps;
            ArchOpsInstance::X86_64Avx512Vpclmulqdq(X86_64Avx512VpclmulqdqOps::new())
        }
        #[cfg(target_arch = "x86_64")]
        PerformanceTier::X86_64Avx512Pclmulqdq => {
            use crate::arch::x86_64::avx512::X86_64Avx512PclmulqdqOps;
            ArchOpsInstance::X86_64Avx512Pclmulqdq(X86_64Avx512PclmulqdqOps::new())
        }
        #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
        PerformanceTier::X86_64Avx2Vpclmulqdq => {
            use crate::arch::x86::avx2_vpclmulqdq::X86_64Avx2VpclmulqdqOps;
            ArchOpsInstance::X86_64Avx2Vpclmulqdq(X86_64Avx2VpclmulqdqOps::new())
        }
        #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
        PerformanceTier::X86_64SsePclmulqdq | PerformanceTier::X86SsePclmulqdq => {
            create_x86_sse_pclmulqdq_ops()
        }
        #[cfg(target_arch = "arm")]
        PerformanceTier::ArmNeonPmullCrc => ArchOpsInstance::ArmNeonPmullCrc,
        #[cfg(target_arch = "arm")]
        PerformanceTier::ArmNeonPmull => ArchOpsInstance::ArmNeonPmull,
        #[cfg(target_arch = "arm")]
        PerformanceTier::ArmCrc => ArchOpsInstance::ArmCrc,
        PerformanceTier::SoftwareTable => {
            // Use software fallback
            ArchOpsInstance::SoftwareFallback
        }
        // Handle cases where the performance tier doesn't match the current architecture
        _ => {
            // This can happen when a tier is selected for a different architecture
            // Fall back to software implementation
            ArchOpsInstance::SoftwareFallback
        }
    }
}

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
fn create_x86_sse_pclmulqdq_ops() -> ArchOpsInstance {
    use crate::arch::x86::sse::X86SsePclmulqdqOps;
    ArchOpsInstance::X86SsePclmulqdq(X86SsePclmulqdqOps)
}
/// Test-specific tier selection that works across all architectures for comprehensive testing
#[cfg(test)]
pub fn select_performance_tier_for_test(capabilities: &ArchCapabilities) -> PerformanceTier {
    // AArch64 tier selection - SHA3 requires AES to be available
    if capabilities.has_sha3 && capabilities.has_aes {
        return PerformanceTier::AArch64AesSha3;
    }

    if capabilities.has_aes {
        return PerformanceTier::AArch64Aes;
    }

    // x86_64 tier selection - VPCLMULQDQ requires AVX512VL
    if capabilities.has_vpclmulqdq && capabilities.has_avx512vl {
        return PerformanceTier::X86_64Avx512Vpclmulqdq;
    }

    // AVX512VL requires PCLMULQDQ and SSE4.1
    if capabilities.has_avx512vl && capabilities.has_pclmulqdq {
        return PerformanceTier::X86_64Avx512Pclmulqdq;
    }

    // 256-bit VPCLMULQDQ with AVX2 requires PCLMULQDQ and SSE4.1
    if capabilities.has_vpclmulqdq
        && capabilities.has_avx2
        && capabilities.has_pclmulqdq
        && capabilities.has_sse41
    {
        return PerformanceTier::X86_64Avx2Vpclmulqdq;
    }

    // PCLMULQDQ requires SSE4.1
    if capabilities.has_pclmulqdq && capabilities.has_sse41 {
        return PerformanceTier::X86_64SsePclmulqdq;
    }

    // Fallback to software implementation
    PerformanceTier::SoftwareTable
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_aarch64_tier_selection() {
        // Test that aarch64 tier selection follows the expected hierarchy

        // Test SHA3 + AES (highest tier) - NEON is implicit with AES
        let capabilities_sha3 = ArchCapabilities {
            has_aes: true,
            has_crc: false,
            has_sha3: true,
            has_sse41: false,
            has_sse42: false,
            has_pclmulqdq: false,
            has_avx512vl: false,
            has_vpclmulqdq: false,
            has_avx2: false,
        };
        assert_eq!(
            select_performance_tier_for_test(&capabilities_sha3),
            PerformanceTier::AArch64AesSha3
        );

        // Test AES only (baseline tier) - NEON is implicit with AES
        let capabilities_aes = ArchCapabilities {
            has_aes: true,
            has_crc: false,
            has_sha3: false,
            has_sse41: false,
            has_sse42: false,
            has_pclmulqdq: false,
            has_avx512vl: false,
            has_vpclmulqdq: false,
            has_avx2: false,
        };
        assert_eq!(
            select_performance_tier_for_test(&capabilities_aes),
            PerformanceTier::AArch64Aes
        );

        // Test missing AES (should fall back to software)
        let capabilities_no_aes = ArchCapabilities {
            has_aes: false,
            has_crc: false,
            has_sha3: false,
            has_sse41: false,
            has_sse42: false,
            has_pclmulqdq: false,
            has_avx512vl: false,
            has_vpclmulqdq: false,
            has_avx2: false,
        };
        assert_eq!(
            select_performance_tier_for_test(&capabilities_no_aes),
            PerformanceTier::SoftwareTable
        );
    }

    #[test]
    fn test_aarch64_feature_hierarchy() {
        // Test that AArch64 feature hierarchy is properly maintained
        // NEON is always available on AArch64 and implicit with AES
        // AES provides PMULL instructions, SHA3 provides EOR3

        // Create test capabilities with AES support (NEON is implicit)
        let capabilities_with_aes = ArchCapabilities {
            has_aes: true,
            has_crc: false,
            has_sha3: false,
            has_sse41: false,
            has_sse42: false,
            has_pclmulqdq: false,
            has_avx512vl: false,
            has_vpclmulqdq: false,
            has_avx2: false,
        };

        // AES support means we have PMULL instructions available for CRC calculations
        assert!(capabilities_with_aes.has_aes);

        // SHA3 requires AES to be available first
        let capabilities_with_sha3 = ArchCapabilities {
            has_aes: true,
            has_crc: false,
            has_sha3: true,
            has_sse41: false,
            has_sse42: false,
            has_pclmulqdq: false,
            has_avx512vl: false,
            has_vpclmulqdq: false,
            has_avx2: false,
        };

        assert!(capabilities_with_sha3.has_aes);
        assert!(capabilities_with_sha3.has_sha3);
    }

    /// The x86_64 tier each CPU family gets, from the CPUID features it reports. VPCLMULQDQ is
    /// its own feature, not part of AVX-512, so it selects the 256-bit tier on parts with AVX2
    /// and no AVX-512VL, and the 512-bit tier on parts with both.
    #[test]
    fn test_x86_64_tier_selection_by_cpu() {
        // `avx512bw` is what the CPU reports; detection folds it into `has_avx512vl` through
        // `avx512_tiers_usable`, as both detection paths do.
        let x86_bw =
            |avx2: bool, avx512vl: bool, avx512bw: bool, vpclmulqdq: bool| ArchCapabilities {
                has_aes: false,
                has_crc: false,
                has_sha3: false,
                has_sse41: true,
                has_sse42: true,
                has_pclmulqdq: true,
                has_avx512vl: avx512_tiers_usable(true, avx512vl, avx512bw),
                has_vpclmulqdq: vpclmulqdq,
                has_avx2: avx2,
            };
        let x86 = |avx2: bool, avx512vl: bool, vpclmulqdq: bool| {
            x86_bw(avx2, avx512vl, avx512vl, vpclmulqdq)
        };

        let cpus = [
            // Westmere through Ivy Bridge: PCLMULQDQ, no AVX2
            (
                "Westmere",
                x86(false, false, false),
                PerformanceTier::X86_64SsePclmulqdq,
            ),
            // Haswell through Comet Lake, Zen 1 and Zen 2: AVX2, no VPCLMULQDQ
            (
                "Haswell",
                x86(true, false, false),
                PerformanceTier::X86_64SsePclmulqdq,
            ),
            (
                "Zen 2",
                x86(true, false, false),
                PerformanceTier::X86_64SsePclmulqdq,
            ),
            // Skylake-SP and Cascade Lake: AVX-512VL without VPCLMULQDQ
            (
                "Skylake-SP",
                x86(true, true, false),
                PerformanceTier::X86_64Avx512Pclmulqdq,
            ),
            // Zen 3, and Alder Lake through Arrow Lake with AVX-512 fused off: 256-bit VPCLMULQDQ
            (
                "Zen 3",
                x86(true, false, true),
                PerformanceTier::X86_64Avx2Vpclmulqdq,
            ),
            (
                "Alder Lake",
                x86(true, false, true),
                PerformanceTier::X86_64Avx2Vpclmulqdq,
            ),
            (
                "Arrow Lake",
                x86(true, false, true),
                PerformanceTier::X86_64Avx2Vpclmulqdq,
            ),
            // Ice Lake-SP onward, Zen 4 and Zen 5: AVX-512VL and VPCLMULQDQ
            (
                "Ice Lake-SP",
                x86(true, true, true),
                PerformanceTier::X86_64Avx512Vpclmulqdq,
            ),
            (
                "Zen 4",
                x86(true, true, true),
                PerformanceTier::X86_64Avx512Vpclmulqdq,
            ),
            // A hypervisor that passes VPCLMULQDQ through but masks AVX2 and AVX-512
            (
                "masked",
                x86(false, false, true),
                PerformanceTier::X86_64SsePclmulqdq,
            ),
            // An Ice Lake-SP guest whose hypervisor, or whose `no_std` target features, leave
            // out AVX512BW: the AVX-512 kernels' byte shuffles need it, so the tiers below run
            (
                "Ice Lake-SP without AVX512BW",
                x86_bw(true, true, false, true),
                PerformanceTier::X86_64Avx2Vpclmulqdq,
            ),
            (
                "Skylake-SP without AVX512BW",
                x86_bw(true, true, false, false),
                PerformanceTier::X86_64SsePclmulqdq,
            ),
        ];

        for (cpu, capabilities, tier) in cpus {
            assert_eq!(
                select_performance_tier_for_test(&capabilities),
                tier,
                "{cpu}"
            );
            #[cfg(target_arch = "x86_64")]
            assert_eq!(select_performance_tier(&capabilities), tier, "{cpu}");
        }
    }

    #[test]
    #[cfg(target_arch = "x86_64")]
    fn test_x86_64_tier_selection() {
        // Test that x86_64 tier selection follows the expected hierarchy

        // Test VPCLMULQDQ + AVX512 (highest tier)
        let capabilities_vpclmulqdq = ArchCapabilities {
            has_aes: false,
            has_crc: false,
            has_sha3: false,
            has_sse41: true,
            has_sse42: false,
            has_pclmulqdq: true,
            has_avx512vl: true,
            has_vpclmulqdq: true,
            has_avx2: false,
        };
        assert_eq!(
            select_performance_tier_for_test(&capabilities_vpclmulqdq),
            PerformanceTier::X86_64Avx512Vpclmulqdq
        );

        // Test AVX512 + PCLMULQDQ (mid-tier)
        let capabilities_avx512 = ArchCapabilities {
            has_aes: false,
            has_crc: false,
            has_sha3: false,
            has_sse41: true,
            has_sse42: false,
            has_pclmulqdq: true,
            has_avx512vl: true,
            has_vpclmulqdq: false,
            has_avx2: false,
        };
        assert_eq!(
            select_performance_tier_for_test(&capabilities_avx512),
            PerformanceTier::X86_64Avx512Pclmulqdq
        );

        // Test SSE + PCLMULQDQ (baseline tier)
        let capabilities_sse = ArchCapabilities {
            has_aes: false,
            has_crc: false,
            has_sha3: false,
            has_sse41: true,
            has_sse42: false,
            has_pclmulqdq: true,
            has_avx512vl: false,
            has_vpclmulqdq: false,
            has_avx2: false,
        };
        assert_eq!(
            select_performance_tier_for_test(&capabilities_sse),
            PerformanceTier::X86_64SsePclmulqdq
        );

        // Test missing PCLMULQDQ (should fall back to software)
        let capabilities_no_pclmul = ArchCapabilities {
            has_aes: false,
            has_crc: false,
            has_sha3: false,
            has_sse41: true,
            has_sse42: false,
            has_pclmulqdq: false,
            has_avx512vl: false,
            has_vpclmulqdq: false,
            has_avx2: false,
        };
        assert_eq!(
            select_performance_tier_for_test(&capabilities_no_pclmul),
            PerformanceTier::SoftwareTable
        );
    }

    #[test]
    #[cfg(target_arch = "x86")]
    fn test_x86_tier_selection() {
        // Test that x86 (32-bit) tier selection works correctly

        // Test SSE + PCLMULQDQ (only available tier for x86)
        let capabilities_sse = ArchCapabilities {
            has_aes: false,
            has_crc: false,
            has_sha3: false,
            has_sse41: true,
            has_sse42: false,
            has_pclmulqdq: true,
            has_avx512vl: false,
            has_vpclmulqdq: false,
            has_avx2: false,
        };
        assert_eq!(
            select_performance_tier_for_test(&capabilities_sse),
            PerformanceTier::X86_64SsePclmulqdq
        );

        // For x86 32-bit testing, we need a special case since AVX512VL indicates x86_64
        // Create capabilities without AVX512VL to simulate x86 32-bit
        let capabilities_x86_sse = ArchCapabilities {
            has_aes: false,
            has_crc: false,
            has_sha3: false,
            has_sse41: true,
            has_sse42: false,
            has_pclmulqdq: true,
            has_avx512vl: false, // No AVX512 on 32-bit x86
            has_vpclmulqdq: false,
            has_avx2: false,
        };
        // This should select x86_64 tier since we're testing the general case
        assert_eq!(
            select_performance_tier_for_test(&capabilities_x86_sse),
            PerformanceTier::X86_64SsePclmulqdq
        );

        // Test missing PCLMULQDQ (should fall back to software)
        let capabilities_no_pclmul = ArchCapabilities {
            has_aes: false,
            has_crc: false,
            has_sha3: false,
            has_sse41: true,
            has_sse42: false,
            has_pclmulqdq: false,
            has_avx512vl: false,
            has_vpclmulqdq: false,
            has_avx2: false,
        };
        assert_eq!(
            select_performance_tier_for_test(&capabilities_no_pclmul),
            PerformanceTier::SoftwareTable
        );
    }

    #[test]
    fn test_x86_feature_hierarchy() {
        // Test that x86 feature hierarchy is properly maintained
        // SSE4.1 is required for PCLMULQDQ
        // AVX512VL requires PCLMULQDQ
        // VPCLMULQDQ is used with AVX512VL (512-bit tier) or with AVX2 (256-bit tier)

        // Test feature dependencies are enforced
        let capabilities_full = ArchCapabilities {
            has_aes: false,
            has_crc: false,
            has_sha3: false,
            has_sse41: true,
            has_sse42: false,
            has_pclmulqdq: true,
            has_avx512vl: true,
            has_vpclmulqdq: true,
            has_avx2: false,
        };

        // All x86 features should be available when hierarchy is satisfied
        assert!(capabilities_full.has_sse41);
        assert!(capabilities_full.has_pclmulqdq);
        assert!(capabilities_full.has_avx512vl);
        assert!(capabilities_full.has_vpclmulqdq);
    }

    // Mock tests for compile-time and runtime feature agreement scenarios
    mod mock_feature_agreement_tests {
        use super::*;

        #[test]
        fn test_feature_dependency_validation() {
            // Test that feature dependencies are properly validated

            // SHA3 without AES should not be possible
            let invalid_sha3_caps = ArchCapabilities {
                has_aes: false, // Missing required dependency
                has_crc: false,
                has_sha3: true, // This should be impossible in real detection
                has_sse41: false,
                has_sse42: false,
                has_pclmulqdq: false,
                has_avx512vl: false,
                has_vpclmulqdq: false,
                has_avx2: false,
            };

            // Should fall back to software since AES is required for SHA3
            assert_eq!(
                select_performance_tier_for_test(&invalid_sha3_caps),
                PerformanceTier::SoftwareTable
            );

            // VPCLMULQDQ without AVX512VL and without AVX2 has no tier that can use it
            let invalid_vpclmul_caps = ArchCapabilities {
                has_aes: false,
                has_crc: false,
                has_sha3: false,
                has_sse41: true,
                has_sse42: false,
                has_pclmulqdq: true,
                has_avx512vl: false,  // Missing required dependency
                has_vpclmulqdq: true, // usable only with AVX512VL or AVX2
                has_avx2: false,
            };

            // Falls back to the SSE tier: neither VPCLMULQDQ tier can run
            assert_eq!(
                select_performance_tier_for_test(&invalid_vpclmul_caps),
                PerformanceTier::X86_64SsePclmulqdq
            );
        }
    }

    // Comprehensive tier selection tests across different hardware configurations
    mod tier_selection_comprehensive_tests {
        use super::*;

        #[test]
        fn test_all_aarch64_tier_combinations() {
            // Test all possible AArch64 capability combinations

            // No features - software fallback
            let no_features = ArchCapabilities {
                has_aes: false,
                has_crc: false,
                has_sha3: false,
                has_sse41: false,
                has_sse42: false,
                has_pclmulqdq: false,
                has_avx512vl: false,
                has_vpclmulqdq: false,
                has_avx2: false,
            };
            assert_eq!(
                select_performance_tier_for_test(&no_features),
                PerformanceTier::SoftwareTable
            );

            // AES only - baseline AArch64 tier
            let aes_only = ArchCapabilities {
                has_aes: true,
                has_crc: false,
                has_sha3: false,
                has_sse41: false,
                has_sse42: false,
                has_pclmulqdq: false,
                has_avx512vl: false,
                has_vpclmulqdq: false,
                has_avx2: false,
            };
            assert_eq!(
                select_performance_tier_for_test(&aes_only),
                PerformanceTier::AArch64Aes
            );

            // AES + SHA3 - highest AArch64 tier
            let aes_sha3 = ArchCapabilities {
                has_aes: true,
                has_crc: false,
                has_sha3: true,
                has_sse41: false,
                has_sse42: false,
                has_pclmulqdq: false,
                has_avx512vl: false,
                has_vpclmulqdq: false,
                has_avx2: false,
            };
            assert_eq!(
                select_performance_tier_for_test(&aes_sha3),
                PerformanceTier::AArch64AesSha3
            );
        }

        #[test]
        fn test_all_x86_64_tier_combinations() {
            // Test all possible x86_64 capability combinations

            // No features - software fallback
            let no_features = ArchCapabilities {
                has_aes: false,
                has_crc: false,
                has_sha3: false,
                has_sse41: false,
                has_sse42: false,
                has_pclmulqdq: false,
                has_avx512vl: false,
                has_vpclmulqdq: false,
                has_avx2: false,
            };
            assert_eq!(
                select_performance_tier_for_test(&no_features),
                PerformanceTier::SoftwareTable
            );

            // SSE4.1 only - software fallback (PCLMULQDQ required)
            let sse_only = ArchCapabilities {
                has_aes: false,
                has_crc: false,
                has_sha3: false,
                has_sse41: true,
                has_sse42: false,
                has_pclmulqdq: false,
                has_avx512vl: false,
                has_vpclmulqdq: false,
                has_avx2: false,
            };
            assert_eq!(
                select_performance_tier_for_test(&sse_only),
                PerformanceTier::SoftwareTable
            );

            // SSE4.1 + PCLMULQDQ - baseline x86_64 tier
            let sse_pclmul = ArchCapabilities {
                has_aes: false,
                has_crc: false,
                has_sha3: false,
                has_sse41: true,
                has_sse42: false,
                has_pclmulqdq: true,
                has_avx512vl: false,
                has_vpclmulqdq: false,
                has_avx2: false,
            };
            assert_eq!(
                select_performance_tier_for_test(&sse_pclmul),
                PerformanceTier::X86_64SsePclmulqdq
            );

            // SSE4.1 + PCLMULQDQ + AVX512VL - mid-tier
            let avx512_pclmul_new_rust = ArchCapabilities {
                has_aes: false,
                has_crc: false,
                has_sha3: false,
                has_sse41: true,
                has_sse42: false,
                has_pclmulqdq: true,
                has_avx512vl: true,
                has_vpclmulqdq: false,
                has_avx2: false,
            };
            assert_eq!(
                select_performance_tier_for_test(&avx512_pclmul_new_rust),
                PerformanceTier::X86_64Avx512Pclmulqdq
            );

            // All features - highest tier
            let all_features_new_rust = ArchCapabilities {
                has_aes: false,
                has_crc: false,
                has_sha3: false,
                has_sse41: true,
                has_sse42: false,
                has_pclmulqdq: true,
                has_avx512vl: true,
                has_vpclmulqdq: true,
                has_avx2: false,
            };
            assert_eq!(
                select_performance_tier_for_test(&all_features_new_rust),
                PerformanceTier::X86_64Avx512Vpclmulqdq
            );
        }

        #[test]
        fn test_x86_32bit_tier_combinations() {
            // Test x86 (32-bit) capability combinations

            // No features - software fallback
            let no_features = ArchCapabilities {
                has_aes: false,
                has_crc: false,
                has_sha3: false,
                has_sse41: false,
                has_sse42: false,
                has_pclmulqdq: false,
                has_avx512vl: false,
                has_vpclmulqdq: false,
                has_avx2: false,
            };
            assert_eq!(
                select_performance_tier_for_test(&no_features),
                PerformanceTier::SoftwareTable
            );

            // SSE4.1 + PCLMULQDQ - for x86 32-bit testing, we expect x86_64 tier in our test function
            // since the test function doesn't distinguish between x86 and x86_64 architectures
            let sse_pclmul = ArchCapabilities {
                has_aes: false,
                has_crc: false,
                has_sha3: false,
                has_sse41: true,
                has_sse42: false,
                has_pclmulqdq: true,
                has_avx512vl: false, // AVX512 not available on 32-bit x86
                has_vpclmulqdq: false,
                has_avx2: false,
            };
            // The test function will return x86_64 tier since it doesn't distinguish architectures
            assert_eq!(
                select_performance_tier_for_test(&sse_pclmul),
                PerformanceTier::X86_64SsePclmulqdq
            );
        }

        #[test]
        fn test_target_string_consistency() {
            // Test that target strings are consistent with selected tiers

            let test_cases = [
                (PerformanceTier::AArch64AesSha3, "aarch64-neon-pmull-sha3"),
                (PerformanceTier::AArch64Aes, "aarch64-neon-pmull"),
                (
                    PerformanceTier::X86_64Avx512Vpclmulqdq,
                    "x86_64-avx512-vpclmulqdq",
                ),
                (
                    PerformanceTier::X86_64Avx512Pclmulqdq,
                    "x86_64-avx512-pclmulqdq",
                ),
                (
                    PerformanceTier::X86_64Avx2Vpclmulqdq,
                    if cfg!(target_arch = "x86") {
                        "x86-avx2-vpclmulqdq"
                    } else {
                        "x86_64-avx2-vpclmulqdq"
                    },
                ),
                (PerformanceTier::X86_64SsePclmulqdq, "x86_64-sse-pclmulqdq"),
                (PerformanceTier::X86SsePclmulqdq, "x86-sse-pclmulqdq"),
                (PerformanceTier::SoftwareTable, "software-fallback-tables"),
            ];

            for (tier, expected_string) in test_cases {
                assert_eq!(tier_to_target_string(tier), expected_string);
            }
        }
    }

    // Tests for graceful degradation between performance tiers
    mod graceful_degradation_tests {
        use super::*;

        #[test]
        fn test_aarch64_degradation_path() {
            // Test the degradation path for AArch64: SHA3+AES -> AES -> Software

            // Start with highest tier capabilities
            let mut capabilities = ArchCapabilities {
                has_aes: true,
                has_crc: false,
                has_sha3: true,
                has_sse41: false,
                has_sse42: false,
                has_pclmulqdq: false,
                has_avx512vl: false,
                has_vpclmulqdq: false,
                has_avx2: false,
            };

            // Should select highest tier
            assert_eq!(
                select_performance_tier_for_test(&capabilities),
                PerformanceTier::AArch64AesSha3
            );

            // Remove SHA3 - should degrade to AES tier
            capabilities.has_sha3 = false;
            assert_eq!(
                select_performance_tier_for_test(&capabilities),
                PerformanceTier::AArch64Aes
            );

            // Remove AES - should degrade to software
            capabilities.has_aes = false;
            assert_eq!(
                select_performance_tier_for_test(&capabilities),
                PerformanceTier::SoftwareTable
            );
        }

        #[test]
        fn test_x86_64_degradation_path() {
            // Test the degradation path for x86_64: VPCLMULQDQ -> AVX512 -> SSE -> Software

            // Start with highest tier capabilities
            let mut capabilities = ArchCapabilities {
                has_aes: false,
                has_crc: false,
                has_sha3: false,
                has_sse41: true,
                has_sse42: false,
                has_pclmulqdq: true,
                has_avx512vl: true,
                has_vpclmulqdq: true,
                has_avx2: false,
            };

            // Should select highest tier
            assert_eq!(
                select_performance_tier_for_test(&capabilities),
                PerformanceTier::X86_64Avx512Vpclmulqdq
            );

            // Remove VPCLMULQDQ - should degrade to AVX512 tier
            capabilities.has_vpclmulqdq = false;
            assert_eq!(
                select_performance_tier_for_test(&capabilities),
                PerformanceTier::X86_64Avx512Pclmulqdq
            );

            // Remove AVX512VL - should degrade to SSE tier
            capabilities.has_avx512vl = false;
            assert_eq!(
                select_performance_tier_for_test(&capabilities),
                PerformanceTier::X86_64SsePclmulqdq
            );

            // Remove PCLMULQDQ - should degrade to software
            capabilities.has_pclmulqdq = false;
            assert_eq!(
                select_performance_tier_for_test(&capabilities),
                PerformanceTier::SoftwareTable
            );

            // Remove SSE4.1 - should still be software (already at lowest tier)
            capabilities.has_sse41 = false;
            assert_eq!(
                select_performance_tier_for_test(&capabilities),
                PerformanceTier::SoftwareTable
            );
        }

        #[test]
        fn test_partial_feature_availability() {
            // Test scenarios where only some features in a tier are available

            // AArch64: SHA3 available but AES not (impossible in real hardware, but test safety)
            let aarch64_partial = ArchCapabilities {
                has_aes: false,
                has_crc: false,
                has_sha3: true, // This would be impossible in real detection
                has_sse41: false,
                has_sse42: false,
                has_pclmulqdq: false,
                has_avx512vl: false,
                has_vpclmulqdq: false,
                has_avx2: false,
            };
            // Should fall back to software since AES is required for SHA3
            assert_eq!(
                select_performance_tier_for_test(&aarch64_partial),
                PerformanceTier::SoftwareTable
            );

            // x86_64: VPCLMULQDQ without AVX512VL or AVX2, which no tier can use
            let x86_64_partial = ArchCapabilities {
                has_aes: false,
                has_crc: false,
                has_sha3: false,
                has_sse41: true,
                has_sse42: false,
                has_pclmulqdq: true,
                has_avx512vl: false,
                has_vpclmulqdq: true, // usable only with AVX512VL or AVX2
                has_avx2: false,
            };
            // Falls back to the SSE tier: neither VPCLMULQDQ tier can run
            assert_eq!(
                select_performance_tier_for_test(&x86_64_partial),
                PerformanceTier::X86_64SsePclmulqdq
            );
        }
    }
}

#[cfg(test)]
mod software_fallback_tests {
    use super::*;
    #[test]
    fn test_aarch64_without_aes_falls_back_to_software() {
        // Test that AArch64 without AES support falls back to software implementation
        let capabilities_no_aes = ArchCapabilities {
            has_aes: false, // No AES support
            has_crc: false,
            has_sha3: false, // SHA3 requires AES, so also false
            has_sse41: false,
            has_sse42: false,
            has_pclmulqdq: false,
            has_avx512vl: false,
            has_vpclmulqdq: false,
            has_avx2: false,
        };

        let tier = select_performance_tier_for_test(&capabilities_no_aes);
        assert_eq!(
            tier,
            PerformanceTier::SoftwareTable,
            "AArch64 without AES should fall back to software implementation"
        );
    }

    #[test]
    fn test_x86_without_pclmulqdq_falls_back_to_software() {
        // Test that x86 without SSE4.1/PCLMULQDQ falls back to software implementation
        let capabilities_no_pclmul = ArchCapabilities {
            has_aes: false,
            has_crc: false,
            has_sha3: false,
            has_sse41: true, // SSE4.1 available
            has_sse42: false,
            has_pclmulqdq: false, // But PCLMULQDQ not available
            has_avx512vl: false,
            has_vpclmulqdq: false,
            has_avx2: false,
        };

        let tier = select_performance_tier_for_test(&capabilities_no_pclmul);
        assert_eq!(
            tier,
            PerformanceTier::SoftwareTable,
            "x86 without PCLMULQDQ should fall back to software implementation"
        );

        // Test x86 without SSE4.1
        let capabilities_no_sse = ArchCapabilities {
            has_aes: false,
            has_crc: false,
            has_sha3: false,
            has_sse41: false, // No SSE4.1 support
            has_sse42: false,
            has_pclmulqdq: false, // PCLMULQDQ requires SSE4.1
            has_avx512vl: false,
            has_vpclmulqdq: false,
            has_avx2: false,
        };

        let tier = select_performance_tier_for_test(&capabilities_no_sse);
        assert_eq!(
            tier,
            PerformanceTier::SoftwareTable,
            "x86 without SSE4.1 should fall back to software implementation"
        );
    }

    #[test]
    fn test_conditional_compilation_coverage() {
        // Test that software fallback is properly conditionally compiled
        // This test ensures the conditional compilation logic is working correctly

        // Software fallback should be available when needed
        #[cfg(any(
            not(any(target_arch = "x86", target_arch = "x86_64", target_arch = "aarch64")),
            target_arch = "x86",
            all(target_arch = "aarch64", not(target_feature = "aes"))
        ))]
        {
            // Software fallback should be compiled in these cases
            use crate::arch::software;
            let _test_fn = software::update;
            // This test passes if it compiles successfully
        }

        // For x86_64, software fallback should not be needed since SSE4.1/PCLMULQDQ are always available
        // But it may still be compiled for testing purposes
    }
}

#[cfg(all(
    test,
    any(
        target_arch = "aarch64",
        all(target_arch = "arm", feature = "std"),
        target_arch = "x86",
        target_arch = "x86_64"
    )
))]
mod forced_tier_tests {
    use super::*;

    const NONE: ArchCapabilities = ArchCapabilities {
        has_aes: false,
        has_crc: false,
        has_sha3: false,
        has_sse41: false,
        has_sse42: false,
        has_pclmulqdq: false,
        has_avx512vl: false,
        has_vpclmulqdq: false,
        has_avx2: false,
    };

    #[test]
    fn every_tier_string_round_trips() {
        for tier in [
            PerformanceTier::AArch64AesSha3,
            PerformanceTier::AArch64Aes,
            PerformanceTier::X86_64Avx512Vpclmulqdq,
            PerformanceTier::X86_64Avx512Pclmulqdq,
            PerformanceTier::X86_64Avx2Vpclmulqdq,
            PerformanceTier::X86_64SsePclmulqdq,
            PerformanceTier::X86SsePclmulqdq,
            PerformanceTier::ArmNeonPmullCrc,
            PerformanceTier::ArmNeonPmull,
            PerformanceTier::ArmCrc,
            PerformanceTier::SoftwareTable,
        ] {
            assert_eq!(tier_from_target(&tier_to_target_string(tier)), Some(tier));
        }
        assert_eq!(tier_from_target("x86_64-avx3"), None);
        assert_eq!(tier_from_target(""), None);
    }

    #[test]
    fn forcing_narrows_and_never_widens() {
        // software is always available, and an unknown value is ignored
        assert_eq!(
            choose_tier(&NONE, Some("software-fallback-tables")),
            PerformanceTier::SoftwareTable
        );
        assert_eq!(
            choose_tier(&NONE, Some("bogus")),
            select_performance_tier(&NONE)
        );
        // a tier the CPU lacks is ignored
        assert_eq!(
            choose_tier(&NONE, Some("x86_64-avx512-vpclmulqdq")),
            PerformanceTier::SoftwareTable
        );
        assert_eq!(
            choose_tier(&NONE, Some("aarch64-neon-pmull-sha3")),
            PerformanceTier::SoftwareTable
        );
    }

    /// The E-core plan is taken on the `x86_64-avx2-vpclmulqdq` tier and nowhere else: not by
    /// the CPUs beside it on that tier (Zen 3, a hybrid part's P-cores), and not by an E-core
    /// part on another tier (Alder Lake-N has no VPCLMULQDQ; a forced tier stays forced).
    #[test]
    #[cfg(target_arch = "x86_64")]
    fn the_ecore_plan_is_the_avx2_tier_on_ecore_parts_only() {
        assert!(ecore_generic_plan(
            PerformanceTier::X86_64Avx2Vpclmulqdq,
            true
        ));
        assert!(!ecore_generic_plan(
            PerformanceTier::X86_64Avx2Vpclmulqdq,
            false
        ));
        for tier in [
            PerformanceTier::X86_64SsePclmulqdq,
            PerformanceTier::X86_64Avx512Pclmulqdq,
            PerformanceTier::X86_64Avx512Vpclmulqdq,
            PerformanceTier::SoftwareTable,
        ] {
            assert!(!ecore_generic_plan(tier, true), "{tier:?}");
        }
    }

    #[test]
    #[cfg(target_arch = "x86_64")]
    fn forcing_selects_any_tier_the_x86_64_cpu_has() {
        let zen4 = ArchCapabilities {
            has_sse41: true,
            has_sse42: true,
            has_pclmulqdq: true,
            has_avx512vl: true,
            has_vpclmulqdq: true,
            has_avx2: true,
            ..NONE
        };
        assert_eq!(
            choose_tier(&zen4, None),
            PerformanceTier::X86_64Avx512Vpclmulqdq
        );
        for tier in [
            PerformanceTier::X86_64Avx512Pclmulqdq,
            PerformanceTier::X86_64Avx2Vpclmulqdq,
            PerformanceTier::X86_64SsePclmulqdq,
            PerformanceTier::SoftwareTable,
        ] {
            assert_eq!(choose_tier(&zen4, Some(&tier_to_target_string(tier))), tier);
        }
        // an aarch64 tier on x86_64 is ignored
        assert_eq!(
            choose_tier(&zen4, Some("aarch64-neon-pmull")),
            PerformanceTier::X86_64Avx512Vpclmulqdq
        );

        let arrow_lake = ArchCapabilities {
            has_avx512vl: false,
            ..zen4
        };
        assert_eq!(
            choose_tier(&arrow_lake, Some("x86_64-avx512-pclmulqdq")),
            PerformanceTier::X86_64Avx2Vpclmulqdq
        );
    }

    #[test]
    #[cfg(target_arch = "aarch64")]
    fn forcing_selects_any_tier_the_aarch64_cpu_has() {
        let sha3 = ArchCapabilities {
            has_aes: true,
            has_crc: true,
            has_sha3: true,
            ..NONE
        };
        assert_eq!(choose_tier(&sha3, None), PerformanceTier::AArch64AesSha3);
        assert_eq!(
            choose_tier(&sha3, Some("aarch64-neon-pmull")),
            PerformanceTier::AArch64Aes
        );
        assert_eq!(
            choose_tier(&sha3, Some("x86_64-sse-pclmulqdq")),
            PerformanceTier::AArch64AesSha3
        );
    }

    /// Each 32-bit arm CPU shape picks its best tier, can be pinned to any tier below it, and
    /// ignores a pin to a tier it lacks.
    #[test]
    #[cfg(target_arch = "arm")]
    fn forcing_selects_any_tier_the_arm_cpu_has() {
        let both = ArchCapabilities {
            has_aes: true,
            has_crc: true,
            ..NONE
        };
        let pmull = ArchCapabilities {
            has_crc: false,
            ..both
        };
        let crc = ArchCapabilities {
            has_aes: false,
            ..both
        };
        assert_eq!(choose_tier(&both, None), PerformanceTier::ArmNeonPmullCrc);
        assert_eq!(choose_tier(&pmull, None), PerformanceTier::ArmNeonPmull);
        assert_eq!(choose_tier(&crc, None), PerformanceTier::ArmCrc);
        assert_eq!(choose_tier(&NONE, None), PerformanceTier::SoftwareTable);

        for tier in [
            PerformanceTier::ArmNeonPmull,
            PerformanceTier::ArmCrc,
            PerformanceTier::SoftwareTable,
        ] {
            assert_eq!(choose_tier(&both, Some(&tier_to_target_string(tier))), tier);
        }
        assert_eq!(
            choose_tier(&pmull, Some("arm-scalar-crc")),
            PerformanceTier::ArmNeonPmull
        );
        assert_eq!(
            choose_tier(&crc, Some("arm-neon-pmull")),
            PerformanceTier::ArmCrc
        );
        assert_eq!(
            choose_tier(&both, Some("aarch64-neon-pmull")),
            PerformanceTier::ArmNeonPmullCrc
        );
    }
}
