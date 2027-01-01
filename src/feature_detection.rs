// Copyright 2025 Don MacAskill. Licensed under MIT or Apache-2.0.

//! Feature detection system for safe and efficient hardware acceleration across different
//! platforms.

#[cfg(all(
    not(feature = "std"),
    any(
        crc_turbo_arch = "aarch64",
        crc_turbo_arch = "x86",
        crc_turbo_arch = "x86_64"
    )
))]
use crate::once::Once;
#[cfg(all(
    feature = "std",
    any(
        crc_turbo_arch = "aarch64",
        crc_turbo_arm_kernels,
        crc_turbo_arch = "x86",
        crc_turbo_arch = "x86_64"
    )
))]
use std::sync::OnceLock;

#[cfg(all(feature = "alloc", not(feature = "std")))]
extern crate alloc;
#[cfg(all(
    feature = "alloc",
    not(feature = "std"),
    not(test),
    any(
        crc_turbo_arch = "aarch64",
        crc_turbo_arm_kernels,
        crc_turbo_arch = "x86",
        crc_turbo_arch = "x86_64"
    )
))]
use alloc::string::{String, ToString};
#[cfg(any(
    test,
    all(
        feature = "std",
        any(
            crc_turbo_arch = "aarch64",
            crc_turbo_arm_kernels,
            crc_turbo_arch = "x86",
            crc_turbo_arch = "x86_64"
        )
    )
))]
use std::string::{String, ToString};

/// CPU features a caller vouches for, to [`assume_cpu_features`].
///
/// The constants exist on every architecture, and the ones for another architecture than the
/// build's are ignored, so naming them needs no `cfg`. Each names one feature and not the ones it
/// builds on, so a set lists every feature the tier it is after needs:
///
/// | Tier | Features |
/// |------|----------|
/// | `aarch64-neon-pmull` | `AES` |
/// | `aarch64-neon-pmull-sha3` | `AES`, `SHA3` |
/// | `arm-neon-pmull-crc` | `AES`, `CRC` |
/// | `arm-neon-pmull` | `AES` |
/// | `arm-scalar-crc` | `CRC` |
/// | `x86-sse-pclmulqdq`, `x86_64-sse-pclmulqdq` | `SSE4_1`, `PCLMULQDQ` |
/// | `x86-avx2-vpclmulqdq`, `x86_64-avx2-vpclmulqdq` | the SSE tier's, `AVX2`, `VPCLMULQDQ` |
/// | `x86_64-avx512-pclmulqdq` | the SSE tier's, `AVX512F`, `AVX512BW`, `AVX512VL` |
/// | `x86_64-avx512-vpclmulqdq` | the tier above's, `VPCLMULQDQ` |
///
/// On top of a tier, `CRC` on aarch64 gives CRC-32/ISCSI and CRC-32/ISO-HDLC the kernels that use
/// the CRC32 instructions, `SSE4_2` on x86 does so for CRC-32/ISCSI, with a wider build of them
/// under `AVX2`, and `AVX` gives the SSE tier's CRC-32/ISO-HDLC the AVX encoding.
///
/// The `arm` tiers are for 32-bit code on the A and R profiles, on little-endian targets. A
/// Cortex-M has neither feature, and a build for one ignores both.
///
/// On an Arm CPU, code that runs at a privilege level that can read the ID registers can build
/// the set from them, with [`from_id_aa64isar0`](Self::from_id_aa64isar0) on aarch64 and
/// [`from_id_isar5`](Self::from_id_isar5) on 32-bit arm.
///
/// # Examples
///
/// ```rust
/// use crc_turbo::CpuFeatures;
///
/// const CORTEX_A72: CpuFeatures = CpuFeatures::AES.union(CpuFeatures::CRC);
///
/// assert!(CORTEX_A72.contains(CpuFeatures::AES));
/// assert!(!CORTEX_A72.contains(CpuFeatures::SHA3));
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CpuFeatures(u32);

impl CpuFeatures {
    /// No features.
    pub const NONE: Self = Self(0);

    /// aarch64 `aes`, and 32-bit arm: NEON with PMULL, the 64-bit carry-less multiply, which
    /// 32-bit arm calls `VMULL.P64`. The AES instructions without it are not enough.
    pub const AES: Self = Self(1 << 0);
    /// aarch64 `crc`, and 32-bit arm: the CRC32 instructions.
    pub const CRC: Self = Self(1 << 1);
    /// aarch64 `sha3`: the three-way XOR, EOR3.
    pub const SHA3: Self = Self(1 << 2);

    /// x86 `sse4.1`.
    pub const SSE4_1: Self = Self(1 << 3);
    /// x86 `sse4.2`: the CRC32 instruction.
    pub const SSE4_2: Self = Self(1 << 4);
    /// x86 `pclmulqdq`: the 128-bit carry-less multiply.
    pub const PCLMULQDQ: Self = Self(1 << 5);
    /// x86 `avx`.
    pub const AVX: Self = Self(1 << 6);
    /// x86 `avx2`.
    pub const AVX2: Self = Self(1 << 7);
    /// x86 `vpclmulqdq`: the 256-bit and 512-bit carry-less multiply.
    pub const VPCLMULQDQ: Self = Self(1 << 8);
    /// x86 `avx512f`.
    pub const AVX512F: Self = Self(1 << 9);
    /// x86 `avx512bw`.
    pub const AVX512BW: Self = Self(1 << 10);
    /// x86 `avx512vl`.
    pub const AVX512VL: Self = Self(1 << 11);

    /// The features of either set.
    #[must_use]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Whether this set has every feature of `other`.
    #[must_use]
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    /// The features a CPU reports in `ID_ISAR5`, the AArch32 Instruction Set Attribute Register
    /// 5: [`AES`](Self::AES) and [`CRC`](Self::CRC), as the 32-bit arm tiers use them.
    ///
    /// | Bits | Field | Read as |
    /// |------|-------|---------|
    /// | `[7:4]` | AES | 1: the AES instructions; 2: those and `VMULL.P64`, which is `AES` here |
    /// | `[19:16]` | CRC32 | 1: the CRC32 instructions |
    ///
    /// A field's higher values include its lower ones. The register is readable at PL1 and above,
    /// with `MRC p15, 0, <Rt>, c0, c2, 5`; the caller reads it and passes the value in. It says
    /// what the CPU has and not whether NEON is enabled, which [`assume_cpu_features`] requires.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use crc_turbo::CpuFeatures;
    ///
    /// let features = CpuFeatures::from_id_isar5(0x0001_1121);
    /// assert_eq!(features, CpuFeatures::AES.union(CpuFeatures::CRC));
    /// ```
    #[must_use]
    pub const fn from_id_isar5(value: u32) -> Self {
        let value = value as u64;
        Self::NONE
            .with_id_field(value, 4, 2, Self::AES)
            .with_id_field(value, 16, 1, Self::CRC)
    }

    /// The features a CPU reports in `ID_AA64ISAR0_EL1`, the AArch64 Instruction Set Attribute
    /// Register 0: [`AES`](Self::AES), [`CRC`](Self::CRC) and [`SHA3`](Self::SHA3), as the
    /// aarch64 tiers use them.
    ///
    /// | Bits | Field | Read as |
    /// |------|-------|---------|
    /// | `[7:4]` | AES | 1: the AES instructions; 2: those and 64-bit `PMULL`, which is `AES` here |
    /// | `[19:16]` | CRC32 | 1: the CRC32 instructions |
    /// | `[35:32]` | SHA3 | 1: the SHA3 instructions, `EOR3` among them |
    ///
    /// A field's higher values include its lower ones. The register is readable at EL1 and above,
    /// with `MRS <Xt>, ID_AA64ISAR0_EL1`; the caller reads it and passes the value in. It says
    /// what the CPU has and not whether NEON is enabled, which [`assume_cpu_features`] requires.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use crc_turbo::CpuFeatures;
    ///
    /// let features = CpuFeatures::from_id_aa64isar0(0x0000_0000_0001_1120);
    /// assert_eq!(features, CpuFeatures::AES.union(CpuFeatures::CRC));
    /// ```
    #[must_use]
    pub const fn from_id_aa64isar0(value: u64) -> Self {
        Self::NONE
            .with_id_field(value, 4, 2, Self::AES)
            .with_id_field(value, 16, 1, Self::CRC)
            .with_id_field(value, 32, 1, Self::SHA3)
    }

    /// This set, with `feature` if the 4-bit field of an ID register `value` that starts at bit
    /// `shift` is at least `min`.
    const fn with_id_field(self, value: u64, shift: u32, min: u64, feature: Self) -> Self {
        if (value >> shift) & 0xf >= min {
            self.union(feature)
        } else {
            self
        }
    }
}

/// The types of the auxiliary vector's entries that hold the CPU's features, from Linux's
/// `include/uapi/linux/auxvec.h`.
#[cfg(any(
    test,
    all(
        any(
            crc_turbo_arm_kernels,
            all(crc_turbo_arch = "aarch64", not(feature = "std"))
        ),
        any(target_os = "linux", target_os = "android"),
        not(miri)
    )
))]
const AT_HWCAPS: (u64, u64) = (16, 26);

/// The process's `AT_HWCAP` and `AT_HWCAP2` from libc, 0 for one the auxiliary vector does not
/// have.
#[cfg(all(
    any(target_os = "linux", target_os = "android"),
    any(
        all(
            crc_turbo_arm_kernels,
            any(test, feature = "std", feature = "getauxval")
        ),
        all(
            crc_turbo_arch = "aarch64",
            not(feature = "std"),
            feature = "getauxval"
        )
    ),
    not(miri)
))]
pub(crate) fn libc_hwcaps() -> (u64, u64) {
    use core::ffi::c_ulong;

    extern "C" {
        fn getauxval(kind: c_ulong) -> c_ulong;
    }
    // SAFETY: getauxval reads the process's auxiliary vector and returns 0 for a type it does
    // not hold
    let entry = |kind: u64| unsafe { getauxval(kind as c_ulong) as u64 };
    (entry(AT_HWCAPS.0), entry(AT_HWCAPS.1))
}

/// What [`assume_cpu_features`] was given, as [`CpuFeatures`] bits. Only the architectures that
/// read it have it, so a target without 32-bit atomics needs none.
#[cfg(any(
    crc_turbo_arch = "aarch64",
    crc_turbo_arm_kernels,
    crc_turbo_arch = "x86",
    crc_turbo_arch = "x86_64"
))]
static ASSUMED_CPU_FEATURES: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);

/// Adds `features` to the CPU features the library detects, for a program that knows its CPU and
/// runs where the library cannot ask it.
///
/// Without the `std` feature, detection on 32-bit x86 without SSE2 (`i586`), and on aarch64
/// outside Linux and Android, finds only the features the build enabled, and on 32-bit arm
/// outside them it finds none. There this call, not a
/// `-C target-feature` for the whole program, is what selects a faster tier. It adds to what is detected and never removes from it, with or without `std`.
/// Features of another architecture are ignored, and the call does nothing on an architecture
/// other than aarch64, arm, x86 and x86_64, on a Cortex-M, on big-endian 32-bit arm and aarch64, and on a
/// soft-float x86, x86_64 or aarch64 target such as `x86_64-unknown-none`, whose code may not use
/// the vector registers.
///
/// Call it once at start-up, before the first CRC is computed and before other threads compute
/// any: the library chooses its kernels once, on first use, and does not choose again, so a later
/// call may have no effect or reach only some algorithms. Calls add up, but two made at the same
/// time may lose one's features.
///
/// # Safety
///
/// The CPU has every feature in `features`, and this code may use the registers they need: the
/// operating system or the program itself has enabled them, and saves and restores them wherever
/// it switches contexts, interrupt handlers included. On a system whose CPUs differ, every CPU
/// that computes a CRC has the features.
///
/// # Examples
///
/// ```rust,no_run
/// use crc_turbo::{assume_cpu_features, checksum, CpuFeatures, CrcAlgorithm::Crc32IsoHdlc};
///
/// // SAFETY: this program runs only on a Cortex-A76, and its start-up code has enabled NEON
/// unsafe { assume_cpu_features(CpuFeatures::AES.union(CpuFeatures::CRC)) };
///
/// assert_eq!(checksum(Crc32IsoHdlc, b"123456789"), 0xcbf43926);
/// ```
pub unsafe fn assume_cpu_features(features: CpuFeatures) {
    #[cfg(any(
        crc_turbo_arch = "aarch64",
        crc_turbo_arm_kernels,
        crc_turbo_arch = "x86",
        crc_turbo_arch = "x86_64"
    ))]
    {
        use core::sync::atomic::Ordering;

        // A load and a store, not `fetch_or`: a target may have no compare-and-swap
        let assumed = assumed_cpu_features().union(features);
        ASSUMED_CPU_FEATURES.store(assumed.0, Ordering::Relaxed);
    }
    #[cfg(not(any(
        crc_turbo_arch = "aarch64",
        crc_turbo_arm_kernels,
        crc_turbo_arch = "x86",
        crc_turbo_arch = "x86_64"
    )))]
    let _ = features;
}

/// What [`assume_cpu_features`] was given so far.
#[cfg(any(
    crc_turbo_arch = "aarch64",
    crc_turbo_arm_kernels,
    crc_turbo_arch = "x86",
    crc_turbo_arch = "x86_64"
))]
fn assumed_cpu_features() -> CpuFeatures {
    CpuFeatures(ASSUMED_CPU_FEATURES.load(core::sync::atomic::Ordering::Relaxed))
}

/// Whether dispatch may use an x86 feature, named as `is_x86_feature_detected!` names it: the
/// CPU has it, or the caller vouched for it. For the choices made once, not for each checksum.
#[cfg(any(crc_turbo_arch = "x86", crc_turbo_arch = "x86_64"))]
macro_rules! x86_detected {
    ("sse4.2") => {
        $crate::feature_detection::X86Cpu::usable().sse42
    };
    ("avx") => {
        $crate::feature_detection::X86Cpu::usable().avx
    };
    ("avx2") => {
        $crate::feature_detection::X86Cpu::usable().avx2
    };
}

#[cfg(any(crc_turbo_arch = "x86", crc_turbo_arch = "x86_64"))]
pub(crate) use x86_detected;

/// Whether dispatch may use an aarch64 feature, named as `is_aarch64_feature_detected!` names
/// it: the CPU has it, or the caller vouched for it. For the choices made once, not for each
/// checksum.
#[cfg(crc_turbo_arch = "aarch64")]
macro_rules! aarch64_detected {
    ("crc") => {
        $crate::feature_detection::detect_aarch64_features().has_crc
    };
}

#[cfg(crc_turbo_arch = "aarch64")]
pub(crate) use aarch64_detected;

/// The x86 features dispatch reads.
#[cfg(any(test, crc_turbo_arch = "x86", crc_turbo_arch = "x86_64"))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct X86Cpu {
    pub(crate) sse41: bool,
    pub(crate) sse42: bool,
    pub(crate) pclmulqdq: bool,
    pub(crate) avx: bool,
    pub(crate) avx2: bool,
    pub(crate) vpclmulqdq: bool,
    pub(crate) avx512f: bool,
    pub(crate) avx512bw: bool,
    pub(crate) avx512vl: bool,
}

#[cfg(any(test, crc_turbo_arch = "x86", crc_turbo_arch = "x86_64"))]
impl X86Cpu {
    /// The features of a CPU from its CPUID leaves and the operating system's `XCR0`:
    /// `max_leaf` is leaf 0's EAX, `leaf1_ecx` and `leaf1_edx` are leaf 1's, `leaf7_ebx` and
    /// `leaf7_ecx` leaf 7 subleaf 0's, a leaf above `max_leaf` is read as zero, and `xcr0` is
    /// `None` where the CPU does not report OSXSAVE.
    ///
    /// Every feature needs its own CPUID bit. SSE4.1 and SSE4.2 need nothing else, and the
    /// others need what they build on, which a hypervisor may have masked:
    ///
    /// - PCLMULQDQ: SSE and SSE2.
    /// - AVX: SSE through SSE4.2, XSAVE and OSXSAVE, and `XCR0`'s SSE and AVX state bits, by
    ///   which the operating system saves the registers.
    /// - AVX2: AVX. VPCLMULQDQ: AVX and PCLMULQDQ.
    /// - AVX512F: AVX2, FMA, F16C, and `XCR0`'s opmask and ZMM state bits. AVX512BW and
    ///   AVX512VL: AVX512F.
    ///
    /// These rules are stricter than `is_x86_feature_detected!`'s, which leaves most of the
    /// prerequisites out, so no feature is reported that it would not report.
    #[cfg(any(test, not(feature = "std")))]
    #[cfg_attr(not(any(test, target_feature = "sse2")), allow(dead_code))]
    pub(crate) const fn from_leaves(
        max_leaf: u32,
        leaf1_ecx: u32,
        leaf1_edx: u32,
        leaf7_ebx: u32,
        leaf7_ecx: u32,
        xcr0: Option<u64>,
    ) -> Self {
        // Leaf 1, EDX: SSE and SSE2
        const SSE_SSE2: u32 = 1 << 25 | 1 << 26;
        // Leaf 1, ECX
        const PCLMULQDQ: u32 = 1 << 1;
        const SSE41: u32 = 1 << 19;
        const SSE42: u32 = 1 << 20;
        const SSE3_TO_SSE42: u32 = 1 << 0 | 1 << 9 | SSE41 | SSE42;
        const FMA_F16C: u32 = 1 << 12 | 1 << 29;
        const XSAVE_OSXSAVE: u32 = 1 << 26 | 1 << 27;
        const AVX: u32 = 1 << 28;
        // Leaf 7, EBX and ECX
        const AVX2: u32 = 1 << 5;
        const AVX512F: u32 = 1 << 16;
        const AVX512BW: u32 = 1 << 30;
        const AVX512VL: u32 = 1 << 31;
        const VPCLMULQDQ: u32 = 1 << 10;
        // `XCR0`: SSE and AVX state, then opmask and ZMM state
        const YMM_STATE: u64 = 0x06;
        const ZMM_STATE: u64 = 0xe0;

        const fn has(register: u32, bits: u32) -> bool {
            register & bits == bits
        }

        let (leaf1_ecx, leaf1_edx) = if max_leaf >= 1 {
            (leaf1_ecx, leaf1_edx)
        } else {
            (0, 0)
        };
        let (leaf7_ebx, leaf7_ecx) = if max_leaf >= 7 {
            (leaf7_ebx, leaf7_ecx)
        } else {
            (0, 0)
        };
        let xcr0 = match xcr0 {
            Some(xcr0) if has(leaf1_ecx, XSAVE_OSXSAVE) => xcr0,
            _ => 0,
        };

        let sse2 = has(leaf1_edx, SSE_SSE2);
        let pclmulqdq = sse2 && has(leaf1_ecx, PCLMULQDQ);
        let avx = sse2 && has(leaf1_ecx, SSE3_TO_SSE42 | AVX) && xcr0 & YMM_STATE == YMM_STATE;
        let avx2 = avx && has(leaf7_ebx, AVX2);
        let avx512f = avx2
            && has(leaf1_ecx, FMA_F16C)
            && has(leaf7_ebx, AVX512F)
            && xcr0 & ZMM_STATE == ZMM_STATE;

        Self {
            pclmulqdq,
            sse41: has(leaf1_ecx, SSE41),
            sse42: has(leaf1_ecx, SSE42),
            avx,
            avx2,
            vpclmulqdq: avx && pclmulqdq && has(leaf7_ecx, VPCLMULQDQ),
            avx512f,
            avx512bw: avx512f && has(leaf7_ebx, AVX512BW),
            avx512vl: avx512f && has(leaf7_ebx, AVX512VL),
        }
    }

    /// The features the build enabled, which every CPU it runs on has.
    #[cfg(all(
        not(feature = "std"),
        any(crc_turbo_arch = "x86", crc_turbo_arch = "x86_64")
    ))]
    const fn compiled() -> Self {
        Self {
            sse41: cfg!(target_feature = "sse4.1"),
            sse42: cfg!(target_feature = "sse4.2"),
            pclmulqdq: cfg!(target_feature = "pclmulqdq"),
            avx: cfg!(target_feature = "avx"),
            avx2: cfg!(target_feature = "avx2"),
            vpclmulqdq: cfg!(target_feature = "vpclmulqdq"),
            avx512f: cfg!(target_feature = "avx512f"),
            avx512bw: cfg!(target_feature = "avx512bw"),
            avx512vl: cfg!(target_feature = "avx512vl"),
        }
    }

    /// This CPU's features, as `is_x86_feature_detected!` finds them.
    #[cfg(all(
        feature = "std",
        any(crc_turbo_arch = "x86", crc_turbo_arch = "x86_64")
    ))]
    fn detect() -> Self {
        use std::arch::is_x86_feature_detected;

        Self {
            sse41: is_x86_feature_detected!("sse4.1"),
            sse42: is_x86_feature_detected!("sse4.2"),
            pclmulqdq: is_x86_feature_detected!("pclmulqdq"),
            avx: is_x86_feature_detected!("avx"),
            avx2: is_x86_feature_detected!("avx2"),
            vpclmulqdq: is_x86_feature_detected!("vpclmulqdq"),
            avx512f: is_x86_feature_detected!("avx512f"),
            avx512bw: is_x86_feature_detected!("avx512bw"),
            avx512vl: is_x86_feature_detected!("avx512vl"),
        }
    }

    /// This CPU's features, from CPUID and `XCR0`, with the ones the build enabled.
    ///
    /// Only a target that runs SSE2 asks the CPU. On 32-bit x86 without it (`i586`) the features
    /// are the build's alone, and a wider tier is the builder's to enable or the caller's to
    /// vouch for ([`assume_cpu_features`]). Miri does not run CPUID.
    #[cfg(all(
        not(feature = "std"),
        any(crc_turbo_arch = "x86", crc_turbo_arch = "x86_64")
    ))]
    fn detect() -> Self {
        #[cfg(all(target_feature = "sse2", not(miri)))]
        {
            Self::from_cpuid().or(Self::compiled())
        }
        #[cfg(not(all(target_feature = "sse2", not(miri))))]
        {
            Self::compiled()
        }
    }

    /// This CPU's features from CPUID and `XCR0`.
    #[cfg(all(
        any(test, not(feature = "std")),
        any(crc_turbo_arch = "x86", crc_turbo_arch = "x86_64"),
        target_feature = "sse2",
        not(miri)
    ))]
    fn from_cpuid() -> Self {
        #[cfg(crc_turbo_arch = "x86")]
        use core::arch::x86::{__cpuid, __cpuid_count, _xgetbv};
        #[cfg(crc_turbo_arch = "x86_64")]
        use core::arch::x86_64::{__cpuid, __cpuid_count, _xgetbv};

        /// `XCR0`.
        ///
        /// # Safety
        /// The CPU reports OSXSAVE, which is what makes XGETBV an instruction it has.
        #[target_feature(enable = "xsave")]
        unsafe fn xcr0() -> u64 {
            _xgetbv(0)
        }

        // SAFETY: a target with SSE2 runs on CPUs that have CPUID, which is why current
        // compilers declare `__cpuid` safe. Rust 1.89, the minimum, still declares it unsafe.
        #[allow(unused_unsafe)]
        let (max_leaf, leaf1) = unsafe { (__cpuid(0).eax, __cpuid(1)) };
        #[allow(unused_unsafe)]
        let leaf7 = if max_leaf >= 7 {
            let leaf = unsafe { __cpuid_count(7, 0) };
            (leaf.ebx, leaf.ecx)
        } else {
            (0, 0)
        };
        let xcr0 = if leaf1.ecx & (1 << 27) != 0 {
            // SAFETY: the CPU reports OSXSAVE
            Some(unsafe { xcr0() })
        } else {
            None
        };

        Self::from_leaves(max_leaf, leaf1.ecx, leaf1.edx, leaf7.0, leaf7.1, xcr0)
    }

    /// The features of either.
    #[cfg(all(
        not(feature = "std"),
        any(crc_turbo_arch = "x86", crc_turbo_arch = "x86_64"),
        target_feature = "sse2",
        not(miri)
    ))]
    const fn or(self, other: Self) -> Self {
        Self {
            sse41: self.sse41 || other.sse41,
            sse42: self.sse42 || other.sse42,
            pclmulqdq: self.pclmulqdq || other.pclmulqdq,
            avx: self.avx || other.avx,
            avx2: self.avx2 || other.avx2,
            vpclmulqdq: self.vpclmulqdq || other.vpclmulqdq,
            avx512f: self.avx512f || other.avx512f,
            avx512bw: self.avx512bw || other.avx512bw,
            avx512vl: self.avx512vl || other.avx512vl,
        }
    }

    /// These features with the ones the caller vouched for.
    const fn with_assumed(self, assumed: CpuFeatures) -> Self {
        Self {
            sse41: self.sse41 || assumed.contains(CpuFeatures::SSE4_1),
            sse42: self.sse42 || assumed.contains(CpuFeatures::SSE4_2),
            pclmulqdq: self.pclmulqdq || assumed.contains(CpuFeatures::PCLMULQDQ),
            avx: self.avx || assumed.contains(CpuFeatures::AVX),
            avx2: self.avx2 || assumed.contains(CpuFeatures::AVX2),
            vpclmulqdq: self.vpclmulqdq || assumed.contains(CpuFeatures::VPCLMULQDQ),
            avx512f: self.avx512f || assumed.contains(CpuFeatures::AVX512F),
            avx512bw: self.avx512bw || assumed.contains(CpuFeatures::AVX512BW),
            avx512vl: self.avx512vl || assumed.contains(CpuFeatures::AVX512VL),
        }
    }

    /// The features dispatch may use: this CPU's, and the ones the caller vouched for.
    #[cfg(any(crc_turbo_arch = "x86", crc_turbo_arch = "x86_64"))]
    pub(crate) fn usable() -> Self {
        Self::detect().with_assumed(assumed_cpu_features())
    }

    /// What dispatch selects a tier from.
    pub(crate) const fn capabilities(self) -> ArchCapabilities {
        // SSE 4.1 and PCLMULQDQ support are the baseline for hardware acceleration
        let has_pclmulqdq = self.sse41 && self.pclmulqdq;

        ArchCapabilities {
            has_aes: false,
            has_crc: false,
            has_sha3: false,
            has_sse41: self.sse41,
            // SSE 4.2 provides native CRC32C instructions for fusion techniques
            has_sse42: self.sse42,
            has_pclmulqdq,
            has_avx512vl: avx512_tiers_usable(
                has_pclmulqdq,
                self.avx512f && self.avx512vl,
                self.avx512bw,
            ),
            // VPCLMULQDQ is its own CPUID feature, not part of AVX-512: AMD Zen 3 and Intel
            // Alder Lake through Arrow Lake have it with AVX2 and no AVX-512, and use the
            // 256-bit tier.
            has_vpclmulqdq: has_pclmulqdq && self.vpclmulqdq,
            has_avx2: self.avx2,
        }
    }
}

/// Global ArchOps instance cache - initialized once based on feature detection results
#[cfg(all(
    feature = "std",
    any(
        crc_turbo_arch = "aarch64",
        crc_turbo_arm_kernels,
        crc_turbo_arch = "x86",
        crc_turbo_arch = "x86_64"
    )
))]
static ARCH_OPS_INSTANCE: OnceLock<ArchOpsInstance> = OnceLock::new();
#[cfg(all(
    not(feature = "std"),
    any(
        crc_turbo_arch = "aarch64",
        crc_turbo_arch = "x86",
        crc_turbo_arch = "x86_64"
    )
))]
static ARCH_OPS_INSTANCE: Once<ArchOpsInstance> = Once::new();

/// The tier chosen on 32-bit arm without `std`: 0 before the choice, then one of the `ARM_*`
/// values. Every thread that chooses stores the same value, so a plain store is enough and needs
/// no lock, which an interrupt handler could find held by the code it interrupted.
#[cfg(all(not(feature = "std"), crc_turbo_arm_kernels))]
static ARM_TIER: core::sync::atomic::AtomicU8 = core::sync::atomic::AtomicU8::new(0);
#[cfg(all(not(feature = "std"), crc_turbo_arm_kernels))]
const ARM_SOFTWARE: u8 = 1;
#[cfg(all(not(feature = "std"), crc_turbo_arm_kernels))]
const ARM_CRC: u8 = 2;
#[cfg(all(not(feature = "std"), crc_turbo_arm_kernels))]
const ARM_NEON_PMULL: u8 = 3;
#[cfg(all(not(feature = "std"), crc_turbo_arm_kernels))]
const ARM_NEON_PMULL_CRC: u8 = 4;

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
            crc_turbo_arch = "aarch64",
            crc_turbo_arm_kernels,
            crc_turbo_arch = "x86",
            crc_turbo_arch = "x86_64"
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
        PerformanceTier::X86_64Avx2Vpclmulqdq if cfg!(crc_turbo_arch = "x86") => {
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
    crc_turbo_arch = "aarch64",
    crc_turbo_arm_kernels,
    crc_turbo_arch = "x86",
    crc_turbo_arch = "x86_64"
))]
unsafe fn detect_arch_capabilities() -> ArchCapabilities {
    #[cfg(crc_turbo_arch = "aarch64")]
    {
        detect_aarch64_features()
    }

    #[cfg(crc_turbo_arm_kernels)]
    {
        arm_capabilities(crate::arch::arm::detect(), assumed_cpu_features())
    }

    #[cfg(any(crc_turbo_arch = "x86", crc_turbo_arch = "x86_64"))]
    {
        X86Cpu::usable().capabilities()
    }

    #[cfg(not(any(
        crc_turbo_arch = "aarch64",
        crc_turbo_arm_kernels,
        crc_turbo_arch = "x86",
        crc_turbo_arch = "x86_64"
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

/// AArch64-specific feature detection, with the features the caller vouched for
///
/// Note: NEON is always available on AArch64 and is implicitly enabled by AES support.
/// AES support provides the PMULL instructions needed for CRC calculations.
#[cfg(crc_turbo_arch = "aarch64")]
pub(crate) fn detect_aarch64_features() -> ArchCapabilities {
    #[cfg(feature = "std")]
    use std::arch::is_aarch64_feature_detected as has;
    #[cfg(not(feature = "std"))]
    let assumed = assumed_cpu_features().union(aarch64_auxval_features());
    #[cfg(feature = "std")]
    let assumed = assumed_cpu_features();
    /// Without `std`, whether the build enabled the feature
    #[cfg(not(feature = "std"))]
    macro_rules! has {
        ($feature:tt) => {
            cfg!(target_feature = $feature)
        };
    }

    aarch64_capabilities(
        // AES is available on essentially all AArch64 CPUs and provides the PMULL instructions
        has!("aes"),
        // CRC provides native CRC32 instructions for fusion techniques
        has!("crc"),
        // SHA3 is available on modern Aarch64 CPUs, and provides the EOR3 instruction for
        // efficient XOR3 operations.
        has!("sha3"),
        assumed,
    )
}

/// The features the kernel reports to a build without `std` on Linux and Android, from libc's
/// `getauxval` with the feature of that name and from `/proc/self/auxv` without it. None on other
/// systems, or where the file cannot be read.
///
/// The file is read once, by the first call. A build that enables every feature dispatch looks
/// for has nothing to learn from it, and does not open it.
#[cfg(all(crc_turbo_arch = "aarch64", not(feature = "std")))]
fn aarch64_auxval_features() -> CpuFeatures {
    #[cfg(all(
        not(feature = "getauxval"),
        any(target_os = "linux", target_os = "android"),
        not(miri)
    ))]
    {
        static FEATURES: Once<CpuFeatures> = Once::new();

        if cfg!(all(
            target_feature = "aes",
            target_feature = "crc",
            target_feature = "sha3"
        )) {
            return CpuFeatures::NONE;
        }
        *FEATURES.call_once(|| aarch64_hwcap_features(crate::arch::linux::hwcaps().0))
    }
    #[cfg(all(
        feature = "getauxval",
        any(target_os = "linux", target_os = "android"),
        not(miri)
    ))]
    {
        aarch64_hwcap_features(libc_hwcaps().0)
    }
    #[cfg(not(all(any(target_os = "linux", target_os = "android"), not(miri))))]
    {
        CpuFeatures::NONE
    }
}

/// `AT_HWCAP` and `AT_HWCAP2` in an auxiliary vector as `/proc/self/auxv` holds it: pairs of
/// native-endian words of `WORD` bytes, a type and its value, up to the type `AT_NULL`. An entry
/// not found by then is 0, as from `getauxval`.
///
/// `read` fills the start of a buffer that is never empty and gives the number of bytes, which
/// may end anywhere in an entry, 0 at the end of the file, or `None` for an error, after either
/// of which it is not called again.
#[cfg(any(
    test,
    all(
        any(crc_turbo_arch = "aarch64", crc_turbo_arm_kernels),
        not(any(feature = "std", feature = "getauxval")),
        any(target_os = "linux", target_os = "android"),
        not(miri)
    )
))]
pub(crate) fn hwcaps_from_auxv<const WORD: usize>(
    mut read: impl FnMut(&mut [u8]) -> Option<usize>,
) -> (u64, u64) {
    const AT_NULL: u64 = 0;

    let word = |bytes: &[u8]| {
        let push = |value: u64, &byte: &u8| value << 8 | u64::from(byte);
        if cfg!(target_endian = "big") {
            bytes.iter().fold(0, push)
        } else {
            bytes.iter().rev().fold(0, push)
        }
    };

    let (mut hwcap, mut hwcap2) = (0, 0);
    // Holds a whole vector, which is some twenty to thirty entries
    let mut buffer = [0u8; 512];
    let mut held = 0;
    while let Some(read @ 1..) = read(&mut buffer[held..]) {
        held += read;
        let whole = held - held % (2 * WORD);
        for entry in buffer[..whole].chunks_exact(2 * WORD) {
            let (kind, value) = entry.split_at(WORD);
            match word(kind) {
                AT_NULL => return (hwcap, hwcap2),
                kind if kind == AT_HWCAPS.0 => hwcap = word(value),
                kind if kind == AT_HWCAPS.1 => hwcap2 = word(value),
                _ => {}
            }
        }
        // An entry the read ended in goes to the front, for the next one to complete
        buffer.copy_within(whole..held, 0);
        held -= whole;
    }
    (hwcap, hwcap2)
}

/// The value in `text`, a `MIDR_EL1` file as Linux writes it in sysfs: `0x`, hexadecimal digits
/// and a newline. The prefix and the newline may be missing, and anything else that is not a
/// 64-bit value's 1 to 16 digits gives 0, which names no core.
#[cfg(any(
    test,
    all(
        crc_turbo_arch = "aarch64",
        any(target_os = "linux", target_os = "android"),
        not(miri)
    )
))]
pub(crate) fn midr_from_sysfs(text: &[u8]) -> u64 {
    let digits = text.strip_suffix(b"\n").unwrap_or(text);
    let digits = digits.strip_prefix(b"0x").unwrap_or(digits);
    if digits.len() > 16 {
        return 0;
    }
    digits
        .iter()
        .try_fold(0, |value, &digit| {
            let digit = char::from(digit).to_digit(16)?;
            Some(value << 4 | u64::from(digit))
        })
        .unwrap_or(0)
}

/// The features in 32-bit arm's `AT_HWCAP` and `AT_HWCAP2` bits, from Linux's
/// `arch/arm/include/uapi/asm/hwcap.h`. PMULL needs NEON.
#[cfg(any(
    test,
    all(
        crc_turbo_arm_kernels,
        any(target_os = "linux", target_os = "android"),
        not(miri)
    )
))]
pub(crate) const fn arm_hwcap_features(hwcap: u64, hwcap2: u64) -> CpuFeatures {
    const HWCAP_NEON: u64 = 1 << 12;
    const HWCAP2_PMULL: u64 = 1 << 1;
    const HWCAP2_CRC32: u64 = 1 << 4;

    let mut features = CpuFeatures::NONE;
    if hwcap & HWCAP_NEON != 0 && hwcap2 & HWCAP2_PMULL != 0 {
        features = features.union(CpuFeatures::AES);
    }
    if hwcap2 & HWCAP2_CRC32 != 0 {
        features = features.union(CpuFeatures::CRC);
    }
    features
}

/// The features in aarch64's `AT_HWCAP` bits, by the rules `is_aarch64_feature_detected!`
/// follows: the vector ones need NEON, and SHA3 needs the SHA1, SHA2 and SHA512 instructions,
/// which the compiler's `sha3` includes. The bits are from Linux's
/// `arch/arm64/include/uapi/asm/hwcap.h`.
#[cfg(any(
    test,
    all(
        crc_turbo_arch = "aarch64",
        not(feature = "std"),
        any(target_os = "linux", target_os = "android"),
        not(miri)
    )
))]
pub(crate) const fn aarch64_hwcap_features(hwcap: u64) -> CpuFeatures {
    const HWCAP_ASIMD: u64 = 1 << 1;
    const HWCAP_AES: u64 = 1 << 3;
    const HWCAP_PMULL: u64 = 1 << 4;
    const HWCAP_SHA1: u64 = 1 << 5;
    const HWCAP_SHA2: u64 = 1 << 6;
    const HWCAP_CRC32: u64 = 1 << 7;
    const HWCAP_SHA3: u64 = 1 << 17;
    const HWCAP_SHA512: u64 = 1 << 21;
    const AES: u64 = HWCAP_ASIMD | HWCAP_AES | HWCAP_PMULL;
    const SHA3: u64 = HWCAP_ASIMD | HWCAP_SHA1 | HWCAP_SHA2 | HWCAP_SHA3 | HWCAP_SHA512;

    let mut features = CpuFeatures::NONE;
    if hwcap & AES == AES {
        features = features.union(CpuFeatures::AES);
    }
    if hwcap & HWCAP_CRC32 != 0 {
        features = features.union(CpuFeatures::CRC);
    }
    if hwcap & SHA3 == SHA3 {
        features = features.union(CpuFeatures::SHA3);
    }
    features
}

/// What dispatch selects a 32-bit arm tier from: the features detection found, and the ones the
/// caller vouched for.
#[cfg(any(test, crc_turbo_arm_kernels))]
const fn arm_capabilities(detected: CpuFeatures, assumed: CpuFeatures) -> ArchCapabilities {
    let features = detected.union(assumed);
    ArchCapabilities {
        has_aes: features.contains(CpuFeatures::AES),
        has_crc: features.contains(CpuFeatures::CRC),
        has_sha3: false,
        has_sse41: false,
        has_sse42: false,
        has_pclmulqdq: false,
        has_avx512vl: false,
        has_vpclmulqdq: false,
        has_avx2: false,
    }
}

/// The 32-bit arm tier for `capabilities`.
#[cfg(any(test, crc_turbo_arm_kernels))]
const fn select_arm_tier(capabilities: &ArchCapabilities) -> PerformanceTier {
    match (capabilities.has_aes, capabilities.has_crc) {
        (true, true) => PerformanceTier::ArmNeonPmullCrc,
        (true, false) => PerformanceTier::ArmNeonPmull,
        (false, true) => PerformanceTier::ArmCrc,
        (false, false) => PerformanceTier::SoftwareTable,
    }
}

/// What dispatch selects an aarch64 tier from: the features detection found, and the ones the
/// caller vouched for.
#[cfg(any(test, crc_turbo_arch = "aarch64"))]
const fn aarch64_capabilities(
    aes: bool,
    crc: bool,
    sha3: bool,
    assumed: CpuFeatures,
) -> ArchCapabilities {
    ArchCapabilities {
        has_aes: aes || assumed.contains(CpuFeatures::AES),
        has_crc: crc || assumed.contains(CpuFeatures::CRC),
        has_sha3: sha3 || assumed.contains(CpuFeatures::SHA3),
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
/// alone, gets the tiers below.
#[inline(always)]
#[cfg(any(crc_turbo_arch = "x86", crc_turbo_arch = "x86_64", test))]
const fn avx512_tiers_usable(has_pclmulqdq: bool, has_avx512vl: bool, has_avx512bw: bool) -> bool {
    has_pclmulqdq && has_avx512vl && has_avx512bw
}

/// The 32-bit x86 tier for `capabilities`. The AVX-512 tiers are x86_64's: a CPU that has them
/// takes the 256-bit tier here with VPCLMULQDQ, and the SSE tier without.
#[cfg(any(test, crc_turbo_arch = "x86"))]
const fn select_x86_tier(capabilities: &ArchCapabilities) -> PerformanceTier {
    if capabilities.has_vpclmulqdq && capabilities.has_avx2 {
        PerformanceTier::X86_64Avx2Vpclmulqdq
    } else if capabilities.has_pclmulqdq {
        PerformanceTier::X86SsePclmulqdq
    } else {
        PerformanceTier::SoftwareTable
    }
}

/// Select the appropriate performance tier based on detected capabilities
#[inline(always)]
#[allow(unused)]
pub(crate) fn select_performance_tier(capabilities: &ArchCapabilities) -> PerformanceTier {
    #[cfg(crc_turbo_arch = "aarch64")]
    {
        if capabilities.has_sha3 && capabilities.has_aes {
            return PerformanceTier::AArch64AesSha3;
        }

        if capabilities.has_aes {
            return PerformanceTier::AArch64Aes;
        }
    }

    #[cfg(crc_turbo_arch = "x86_64")]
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

    #[cfg(crc_turbo_arch = "x86")]
    {
        return select_x86_tier(capabilities);
    }

    #[cfg(crc_turbo_arm_kernels)]
    {
        return select_arm_tier(capabilities);
    }

    // Fallback to software implementation
    PerformanceTier::SoftwareTable
}

/// Enum that holds the different ArchOps implementations for compile-time dispatch
/// This avoids the need for trait objects while still providing factory-based selection
#[cfg(any(
    crc_turbo_arch = "aarch64",
    crc_turbo_arm_kernels,
    crc_turbo_arch = "x86",
    crc_turbo_arch = "x86_64"
))]
#[derive(Debug, Clone, Copy)]
pub enum ArchOpsInstance {
    #[cfg(crc_turbo_arch = "aarch64")]
    Aarch64Aes(crate::arch::aarch64::aes::Aarch64AesOps),
    #[cfg(crc_turbo_arch = "aarch64")]
    Aarch64AesSha3(crate::arch::aarch64::aes_sha3::Aarch64AesSha3Ops),
    #[cfg(any(crc_turbo_arch = "x86", crc_turbo_arch = "x86_64"))]
    X86SsePclmulqdq(crate::arch::x86::sse::X86SsePclmulqdqOps),
    #[cfg(crc_turbo_arch = "x86_64")]
    X86_64Avx512Pclmulqdq(crate::arch::x86_64::avx512::X86_64Avx512PclmulqdqOps),
    #[cfg(crc_turbo_arch = "x86_64")]
    X86_64Avx512Vpclmulqdq(crate::arch::x86_64::avx512_vpclmulqdq::X86_64Avx512VpclmulqdqOps),
    /// The AVX2 and VPCLMULQDQ tier, on either x86 target
    #[cfg(any(crc_turbo_arch = "x86", crc_turbo_arch = "x86_64"))]
    X86_64Avx2Vpclmulqdq(crate::arch::x86::avx2_vpclmulqdq::X86_64Avx2VpclmulqdqOps),
    /// 32-bit arm with NEON, PMULL and the CRC32 instructions; its kernels are in `arch::arm`
    #[cfg(crc_turbo_arm_kernels)]
    ArmNeonPmullCrc,
    /// 32-bit arm with NEON and PMULL
    #[cfg(crc_turbo_arm_kernels)]
    ArmNeonPmull,
    /// 32-bit arm with the CRC32 instructions alone
    #[cfg(crc_turbo_arm_kernels)]
    ArmCrc,
    /// Software fallback - no ArchOps struct needed
    SoftwareFallback,
}

#[cfg(any(
    crc_turbo_arch = "aarch64",
    crc_turbo_arm_kernels,
    crc_turbo_arch = "x86",
    crc_turbo_arch = "x86_64"
))]
impl ArchOpsInstance {
    #[inline(always)]
    #[cfg_attr(not(feature = "alloc"), allow(dead_code))]
    pub fn get_tier(&self) -> PerformanceTier {
        match self {
            #[cfg(crc_turbo_arch = "aarch64")]
            ArchOpsInstance::Aarch64Aes(_) => PerformanceTier::AArch64Aes,
            #[cfg(crc_turbo_arch = "aarch64")]
            ArchOpsInstance::Aarch64AesSha3(_) => PerformanceTier::AArch64AesSha3,
            #[cfg(any(crc_turbo_arch = "x86", crc_turbo_arch = "x86_64"))]
            ArchOpsInstance::X86SsePclmulqdq(_) => PerformanceTier::X86SsePclmulqdq,
            #[cfg(crc_turbo_arch = "x86_64")]
            ArchOpsInstance::X86_64Avx512Pclmulqdq(_) => PerformanceTier::X86_64Avx512Pclmulqdq,
            #[cfg(crc_turbo_arch = "x86_64")]
            ArchOpsInstance::X86_64Avx512Vpclmulqdq(_) => PerformanceTier::X86_64Avx512Vpclmulqdq,
            #[cfg(any(crc_turbo_arch = "x86", crc_turbo_arch = "x86_64"))]
            ArchOpsInstance::X86_64Avx2Vpclmulqdq(_) => PerformanceTier::X86_64Avx2Vpclmulqdq,
            #[cfg(crc_turbo_arm_kernels)]
            ArchOpsInstance::ArmNeonPmullCrc => PerformanceTier::ArmNeonPmullCrc,
            #[cfg(crc_turbo_arm_kernels)]
            ArchOpsInstance::ArmNeonPmull => PerformanceTier::ArmNeonPmull,
            #[cfg(crc_turbo_arm_kernels)]
            ArchOpsInstance::ArmCrc => PerformanceTier::ArmCrc,
            ArchOpsInstance::SoftwareFallback => PerformanceTier::SoftwareTable,
        }
    }

    /// Get a human-readable target string describing the active configuration
    #[cfg(all(
        feature = "alloc",
        any(
            crc_turbo_arch = "aarch64",
            crc_turbo_arm_kernels,
            crc_turbo_arch = "x86",
            crc_turbo_arch = "x86_64"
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
        crc_turbo_arch = "aarch64",
        crc_turbo_arm_kernels,
        crc_turbo_arch = "x86",
        crc_turbo_arch = "x86_64"
    )
))]
#[inline]
pub fn get_arch_ops() -> &'static ArchOpsInstance {
    ARCH_OPS_INSTANCE.get_or_init(create_arch_ops)
}

#[cfg(all(
    not(feature = "std"),
    any(
        crc_turbo_arch = "aarch64",
        crc_turbo_arch = "x86",
        crc_turbo_arch = "x86_64"
    )
))]
#[inline]
pub fn get_arch_ops() -> &'static ArchOpsInstance {
    ARCH_OPS_INSTANCE.call_once(create_arch_ops)
}

#[cfg(all(not(feature = "std"), crc_turbo_arm_kernels))]
#[inline]
pub fn get_arch_ops() -> &'static ArchOpsInstance {
    match ARM_TIER.load(core::sync::atomic::Ordering::Relaxed) {
        ARM_SOFTWARE => &ArchOpsInstance::SoftwareFallback,
        ARM_CRC => &ArchOpsInstance::ArmCrc,
        ARM_NEON_PMULL => &ArchOpsInstance::ArmNeonPmull,
        ARM_NEON_PMULL_CRC => &ArchOpsInstance::ArmNeonPmullCrc,
        _ => choose_arm_tier(),
    }
}

/// Makes 32-bit arm's choice and stores it in [`ARM_TIER`].
#[cfg(all(not(feature = "std"), crc_turbo_arm_kernels))]
#[cold]
fn choose_arm_tier() -> &'static ArchOpsInstance {
    let (tier, ops) = match create_arch_ops() {
        ArchOpsInstance::SoftwareFallback => (ARM_SOFTWARE, &ArchOpsInstance::SoftwareFallback),
        ArchOpsInstance::ArmCrc => (ARM_CRC, &ArchOpsInstance::ArmCrc),
        ArchOpsInstance::ArmNeonPmull => (ARM_NEON_PMULL, &ArchOpsInstance::ArmNeonPmull),
        ArchOpsInstance::ArmNeonPmullCrc => (ARM_NEON_PMULL_CRC, &ArchOpsInstance::ArmNeonPmullCrc),
    };
    ARM_TIER.store(tier, core::sync::atomic::Ordering::Relaxed);
    ops
}

/// Factory function that creates the appropriate ArchOps struct based on cached feature detection
///
/// This function uses the cached feature detection results to select the optimal
/// architecture-specific implementation at library initialization time, eliminating
/// runtime feature detection overhead from hot paths.
#[cfg(any(
    crc_turbo_arch = "aarch64",
    crc_turbo_arm_kernels,
    crc_turbo_arch = "x86",
    crc_turbo_arch = "x86_64"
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
    // Miri does not run the CPUID instruction, and its CPU is not one of these parts.
    #[cfg(all(crc_turbo_arch = "x86_64", not(miri)))]
    if ecore_generic_plan(tier, crate::crc32::fusion::is_intel_ecore()) {
        crate::arch::set_ecore_generic_plan();
    }

    create_arch_ops_from_tier(tier)
}

/// Whether the generic fold takes the E-core plan, `crate::arch::fold_x86_64_avx2_ecore`: on
/// Intel's E-core parts, and only when the tier is `x86_64-avx2-vpclmulqdq`. The tier itself
/// does not change, and neither does anything below 128 bytes.
#[cfg(crc_turbo_arch = "x86_64")]
#[cfg_attr(miri, allow(dead_code))]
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
    crc_turbo_arch = "aarch64",
    crc_turbo_arm_kernels,
    crc_turbo_arch = "x86",
    crc_turbo_arch = "x86_64"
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
    crc_turbo_arch = "aarch64",
    crc_turbo_arm_kernels,
    crc_turbo_arch = "x86",
    crc_turbo_arch = "x86_64"
))]
/// Whether this build can run `tier` on a CPU with `capabilities`.
fn tier_supported(tier: PerformanceTier, capabilities: &ArchCapabilities) -> bool {
    match tier {
        PerformanceTier::AArch64AesSha3 => {
            cfg!(crc_turbo_arch = "aarch64") && capabilities.has_aes && capabilities.has_sha3
        }
        PerformanceTier::AArch64Aes => cfg!(crc_turbo_arch = "aarch64") && capabilities.has_aes,
        PerformanceTier::X86_64Avx512Vpclmulqdq => {
            cfg!(crc_turbo_arch = "x86_64")
                && capabilities.has_avx512vl
                && capabilities.has_vpclmulqdq
        }
        PerformanceTier::X86_64Avx512Pclmulqdq => {
            cfg!(crc_turbo_arch = "x86_64") && capabilities.has_avx512vl
        }
        PerformanceTier::X86_64Avx2Vpclmulqdq => {
            cfg!(any(crc_turbo_arch = "x86", crc_turbo_arch = "x86_64"))
                && capabilities.has_avx2
                && capabilities.has_vpclmulqdq
        }
        // Both names select the one SSE implementation, which runs on either x86 target.
        PerformanceTier::X86_64SsePclmulqdq | PerformanceTier::X86SsePclmulqdq => {
            cfg!(any(crc_turbo_arch = "x86", crc_turbo_arch = "x86_64"))
                && capabilities.has_pclmulqdq
        }
        PerformanceTier::ArmNeonPmullCrc => {
            cfg!(crc_turbo_arm_kernels) && capabilities.has_aes && capabilities.has_crc
        }
        PerformanceTier::ArmNeonPmull => cfg!(crc_turbo_arm_kernels) && capabilities.has_aes,
        PerformanceTier::ArmCrc => cfg!(crc_turbo_arm_kernels) && capabilities.has_crc,
        PerformanceTier::SoftwareTable => true,
    }
}

#[cfg(any(
    crc_turbo_arch = "aarch64",
    crc_turbo_arm_kernels,
    crc_turbo_arch = "x86",
    crc_turbo_arch = "x86_64"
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
    crc_turbo_arch = "aarch64",
    crc_turbo_arm_kernels,
    crc_turbo_arch = "x86",
    crc_turbo_arch = "x86_64"
))]
fn create_arch_ops_from_tier(tier: PerformanceTier) -> ArchOpsInstance {
    match tier {
        #[cfg(crc_turbo_arch = "aarch64")]
        PerformanceTier::AArch64AesSha3 => {
            use crate::arch::aarch64::aes_sha3::Aarch64AesSha3Ops;
            ArchOpsInstance::Aarch64AesSha3(Aarch64AesSha3Ops::new())
        }
        #[cfg(crc_turbo_arch = "aarch64")]
        PerformanceTier::AArch64Aes => {
            use crate::arch::aarch64::aes::Aarch64AesOps;
            ArchOpsInstance::Aarch64Aes(Aarch64AesOps)
        }
        #[cfg(crc_turbo_arch = "x86_64")]
        PerformanceTier::X86_64Avx512Vpclmulqdq => {
            use crate::arch::x86_64::avx512_vpclmulqdq::X86_64Avx512VpclmulqdqOps;
            ArchOpsInstance::X86_64Avx512Vpclmulqdq(X86_64Avx512VpclmulqdqOps::new())
        }
        #[cfg(crc_turbo_arch = "x86_64")]
        PerformanceTier::X86_64Avx512Pclmulqdq => {
            use crate::arch::x86_64::avx512::X86_64Avx512PclmulqdqOps;
            ArchOpsInstance::X86_64Avx512Pclmulqdq(X86_64Avx512PclmulqdqOps::new())
        }
        #[cfg(any(crc_turbo_arch = "x86", crc_turbo_arch = "x86_64"))]
        PerformanceTier::X86_64Avx2Vpclmulqdq => {
            use crate::arch::x86::avx2_vpclmulqdq::X86_64Avx2VpclmulqdqOps;
            ArchOpsInstance::X86_64Avx2Vpclmulqdq(X86_64Avx2VpclmulqdqOps::new())
        }
        #[cfg(any(crc_turbo_arch = "x86", crc_turbo_arch = "x86_64"))]
        PerformanceTier::X86_64SsePclmulqdq | PerformanceTier::X86SsePclmulqdq => {
            create_x86_sse_pclmulqdq_ops()
        }
        #[cfg(crc_turbo_arm_kernels)]
        PerformanceTier::ArmNeonPmullCrc => ArchOpsInstance::ArmNeonPmullCrc,
        #[cfg(crc_turbo_arm_kernels)]
        PerformanceTier::ArmNeonPmull => ArchOpsInstance::ArmNeonPmull,
        #[cfg(crc_turbo_arm_kernels)]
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

#[cfg(any(crc_turbo_arch = "x86", crc_turbo_arch = "x86_64"))]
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
            #[cfg(crc_turbo_arch = "x86_64")]
            assert_eq!(select_performance_tier(&capabilities), tier, "{cpu}");
        }
    }

    #[test]
    #[cfg(crc_turbo_arch = "x86_64")]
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
    #[cfg(crc_turbo_arch = "x86")]
    fn test_x86_tier_selection() {
        // Test that x86 (32-bit) tier selection works correctly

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
                    if cfg!(crc_turbo_arch = "x86") {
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
            not(any(
                crc_turbo_arch = "x86",
                crc_turbo_arch = "x86_64",
                crc_turbo_arch = "aarch64"
            )),
            crc_turbo_arch = "x86",
            all(crc_turbo_arch = "aarch64", not(target_feature = "aes"))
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
        crc_turbo_arch = "aarch64",
        crc_turbo_arm_kernels,
        crc_turbo_arch = "x86",
        crc_turbo_arch = "x86_64"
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
    #[cfg(crc_turbo_arch = "x86_64")]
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
    #[cfg(crc_turbo_arch = "x86_64")]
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

    /// 32-bit x86 has the AVX2 and SSE tiers, whatever AVX-512 the CPU has, and ignores a pin to
    /// an AVX-512 tier.
    #[test]
    #[cfg(crc_turbo_arch = "x86")]
    fn forcing_selects_any_tier_the_x86_cpu_has() {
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
            PerformanceTier::X86_64Avx2Vpclmulqdq
        );
        for tier in [
            PerformanceTier::X86SsePclmulqdq,
            PerformanceTier::SoftwareTable,
        ] {
            assert_eq!(choose_tier(&zen4, Some(&tier_to_target_string(tier))), tier);
        }
        for pin in ["x86_64-avx512-vpclmulqdq", "x86_64-avx512-pclmulqdq"] {
            assert_eq!(
                choose_tier(&zen4, Some(pin)),
                PerformanceTier::X86_64Avx2Vpclmulqdq
            );
        }

        let haswell = ArchCapabilities {
            has_avx512vl: false,
            has_vpclmulqdq: false,
            ..zen4
        };
        assert_eq!(
            choose_tier(&haswell, Some("x86-avx2-vpclmulqdq")),
            PerformanceTier::X86SsePclmulqdq
        );
    }

    #[test]
    #[cfg(crc_turbo_arch = "aarch64")]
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
    #[cfg(crc_turbo_arm_kernels)]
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

/// What a build without `std` reads from CPUID, and the tier it selects from it.
#[cfg(test)]
mod x86_cpu_tests {
    use super::*;

    // CPUID leaf 1, EDX
    const SSE: u32 = 1 << 25;
    const SSE2: u32 = 1 << 26;
    // CPUID leaf 1, ECX
    const SSE3: u32 = 1 << 0;
    const PCLMULQDQ: u32 = 1 << 1;
    const SSSE3: u32 = 1 << 9;
    const FMA: u32 = 1 << 12;
    const SSE41: u32 = 1 << 19;
    const SSE42: u32 = 1 << 20;
    const XSAVE: u32 = 1 << 26;
    const OSXSAVE: u32 = 1 << 27;
    const AVX: u32 = 1 << 28;
    const F16C: u32 = 1 << 29;
    // CPUID leaf 7, EBX and ECX
    const AVX2: u32 = 1 << 5;
    const AVX512F: u32 = 1 << 16;
    const AVX512BW: u32 = 1 << 30;
    const AVX512VL: u32 = 1 << 31;
    const VPCLMULQDQ: u32 = 1 << 10;
    // XCR0: x87 and SSE state, AVX state, and the opmask and ZMM state
    const XCR0_SSE: u64 = 0x03;
    const XCR0_AVX: u64 = 0x07;
    const XCR0_AVX512: u64 = 0xe7;

    const SSE_EDX: u32 = SSE | SSE2;
    const SSE_CPU: u32 = SSE3 | PCLMULQDQ | SSSE3 | SSE41 | SSE42;
    const AVX_CPU: u32 = SSE_CPU | FMA | XSAVE | OSXSAVE | AVX | F16C;
    const AVX512_EBX: u32 = AVX2 | AVX512F | AVX512BW | AVX512VL;

    /// Checks the tier `cpu` gets in x86_64 code and the one it gets in 32-bit code, on any
    /// host, and through dispatch's own choice on the architecture each is for.
    #[track_caller]
    fn assert_tiers(cpu: X86Cpu, x86_64: PerformanceTier, x86: PerformanceTier) {
        let capabilities = cpu.capabilities();
        assert_eq!(select_performance_tier_for_test(&capabilities), x86_64);
        assert_eq!(select_x86_tier(&capabilities), x86);
        if cfg!(crc_turbo_arch = "x86_64") {
            assert_eq!(select_performance_tier(&capabilities), x86_64);
        }
        if cfg!(crc_turbo_arch = "x86") {
            assert_eq!(select_performance_tier(&capabilities), x86);
        }
    }

    /// A Westmere: SSE4.2 and PCLMULQDQ, no XSAVE.
    #[test]
    fn an_sse_cpu_has_the_sse_features_alone() {
        let cpu = X86Cpu::from_leaves(0xb, SSE_CPU, SSE_EDX, 0, 0, None);
        assert!(cpu.sse41 && cpu.sse42 && cpu.pclmulqdq);
        assert!(!cpu.avx && !cpu.avx2 && !cpu.vpclmulqdq);
        assert!(!cpu.avx512f && !cpu.avx512bw && !cpu.avx512vl);
        assert_tiers(
            cpu,
            PerformanceTier::X86_64SsePclmulqdq,
            PerformanceTier::X86SsePclmulqdq,
        );
    }

    /// A Haswell: AVX2 without VPCLMULQDQ stays on the SSE tier, with AVX for its entries.
    #[test]
    fn an_avx2_cpu_without_vpclmulqdq() {
        let cpu = X86Cpu::from_leaves(0xd, AVX_CPU, SSE_EDX, AVX2, 0, Some(XCR0_AVX));
        assert!(cpu.avx && cpu.avx2 && !cpu.vpclmulqdq && !cpu.avx512vl);
        assert_tiers(
            cpu,
            PerformanceTier::X86_64SsePclmulqdq,
            PerformanceTier::X86SsePclmulqdq,
        );
    }

    /// A Zen 3 or an Alder Lake: VPCLMULQDQ with AVX2 and no AVX-512.
    #[test]
    fn an_avx2_cpu_with_vpclmulqdq() {
        let cpu = X86Cpu::from_leaves(0xd, AVX_CPU, SSE_EDX, AVX2, VPCLMULQDQ, Some(XCR0_AVX));
        assert!(cpu.avx2 && cpu.vpclmulqdq && !cpu.avx512f);
        assert_tiers(
            cpu,
            PerformanceTier::X86_64Avx2Vpclmulqdq,
            PerformanceTier::X86_64Avx2Vpclmulqdq,
        );
    }

    /// An Ice Lake, and a Skylake-SP, which has AVX-512 without VPCLMULQDQ.
    #[test]
    fn an_avx512_cpu() {
        let cpu = X86Cpu::from_leaves(
            0x1b,
            AVX_CPU,
            SSE_EDX,
            AVX512_EBX,
            VPCLMULQDQ,
            Some(XCR0_AVX512),
        );
        assert!(cpu.avx512f && cpu.avx512bw && cpu.avx512vl && cpu.vpclmulqdq);
        assert_tiers(
            cpu,
            PerformanceTier::X86_64Avx512Vpclmulqdq,
            PerformanceTier::X86_64Avx2Vpclmulqdq,
        );

        let cpu = X86Cpu::from_leaves(0x16, AVX_CPU, SSE_EDX, AVX512_EBX, 0, Some(XCR0_AVX512));
        assert!(cpu.avx512vl && !cpu.vpclmulqdq);
        assert_tiers(
            cpu,
            PerformanceTier::X86_64Avx512Pclmulqdq,
            PerformanceTier::X86SsePclmulqdq,
        );
    }

    /// AVX-512 without AVX512BW, or without AVX512F's state, is not an AVX-512 tier.
    #[test]
    fn avx512_needs_all_three_extensions() {
        for missing in [AVX512F, AVX512BW, AVX512VL] {
            let cpu = X86Cpu::from_leaves(
                0x1b,
                AVX_CPU,
                SSE_EDX,
                AVX512_EBX & !missing,
                VPCLMULQDQ,
                Some(XCR0_AVX512),
            );
            assert!(!cpu.capabilities().has_avx512vl, "without {missing:#x}");
            assert_tiers(
                cpu,
                PerformanceTier::X86_64Avx2Vpclmulqdq,
                PerformanceTier::X86_64Avx2Vpclmulqdq,
            );
        }
    }

    /// An operating system that saves the YMM registers and not the ZMM ones: the same CPU
    /// runs the 256-bit tier.
    #[test]
    fn avx512_needs_the_operating_system_to_save_its_registers() {
        let cpu = X86Cpu::from_leaves(
            0x1b,
            AVX_CPU,
            SSE_EDX,
            AVX512_EBX,
            VPCLMULQDQ,
            Some(XCR0_AVX),
        );
        assert!(cpu.avx && cpu.avx2 && cpu.vpclmulqdq);
        assert!(!cpu.avx512f && !cpu.avx512bw && !cpu.avx512vl);
        assert_tiers(
            cpu,
            PerformanceTier::X86_64Avx2Vpclmulqdq,
            PerformanceTier::X86_64Avx2Vpclmulqdq,
        );
    }

    /// An operating system that saves no YMM registers, one that has not set OSXSAVE, and a CPU
    /// whose XSAVE bit a hypervisor cleared: the SSE tier, without AVX.
    #[test]
    fn avx_needs_the_operating_system_to_save_its_registers() {
        let no_ymm = X86Cpu::from_leaves(
            0x1b,
            AVX_CPU,
            SSE_EDX,
            AVX512_EBX,
            VPCLMULQDQ,
            Some(XCR0_SSE),
        );
        let no_osxsave = X86Cpu::from_leaves(
            0x1b,
            AVX_CPU & !OSXSAVE,
            SSE_EDX,
            AVX512_EBX,
            VPCLMULQDQ,
            Some(XCR0_AVX512),
        );
        let no_xcr0 = X86Cpu::from_leaves(0x1b, AVX_CPU, SSE_EDX, AVX512_EBX, VPCLMULQDQ, None);
        let no_xsave = X86Cpu::from_leaves(
            0x1b,
            AVX_CPU & !XSAVE,
            SSE_EDX,
            AVX512_EBX,
            VPCLMULQDQ,
            Some(XCR0_AVX512),
        );
        for cpu in [no_ymm, no_osxsave, no_xcr0, no_xsave] {
            assert!(cpu.sse41 && cpu.sse42 && cpu.pclmulqdq);
            assert!(!cpu.avx && !cpu.avx2 && !cpu.vpclmulqdq && !cpu.avx512vl);
            assert_tiers(
                cpu,
                PerformanceTier::X86_64SsePclmulqdq,
                PerformanceTier::X86SsePclmulqdq,
            );
        }
    }

    /// Leaf 7 is read only where the CPU has it.
    #[test]
    fn a_cpu_without_leaf_7_has_none_of_its_features() {
        let cpu = X86Cpu::from_leaves(
            6,
            AVX_CPU,
            SSE_EDX,
            AVX512_EBX,
            VPCLMULQDQ,
            Some(XCR0_AVX512),
        );
        assert!(cpu.avx && !cpu.avx2 && !cpu.vpclmulqdq && !cpu.avx512vl);
    }

    const NO_FEATURES: X86Cpu = X86Cpu {
        sse41: false,
        sse42: false,
        pclmulqdq: false,
        avx: false,
        avx2: false,
        vpclmulqdq: false,
        avx512f: false,
        avx512bw: false,
        avx512vl: false,
    };

    const ALL_FEATURES: X86Cpu = X86Cpu {
        sse41: true,
        sse42: true,
        pclmulqdq: true,
        avx: true,
        avx2: true,
        vpclmulqdq: true,
        avx512f: true,
        avx512bw: true,
        avx512vl: true,
    };

    /// An Ice Lake whose hypervisor masks the given bits of leaf 1's ECX and EDX and of leaf 7's
    /// EBX, and still reports the features that build on them.
    fn masked(leaf1_ecx: u32, leaf1_edx: u32, leaf7_ebx: u32) -> X86Cpu {
        X86Cpu::from_leaves(
            0x1b,
            AVX_CPU & !leaf1_ecx,
            SSE_EDX & !leaf1_edx,
            AVX512_EBX & !leaf7_ebx,
            VPCLMULQDQ,
            Some(XCR0_AVX512),
        )
    }

    /// Leaf 1 is read only where the CPU has it.
    #[test]
    fn a_cpu_without_leaf_1_has_no_features() {
        let cpu = X86Cpu::from_leaves(
            0,
            AVX_CPU,
            SSE_EDX,
            AVX512_EBX,
            VPCLMULQDQ,
            Some(XCR0_AVX512),
        );
        assert_eq!(cpu, NO_FEATURES);
    }

    #[test]
    fn nothing_masked_is_every_feature() {
        assert_eq!(masked(0, 0, 0), ALL_FEATURES);
    }

    /// Without AVX or an SSE extension below it, no feature on the YMM or ZMM registers. The SSE
    /// tier stays, except without SSE4.1, which it needs.
    #[test]
    fn avx_and_the_features_above_it_need_the_ones_below() {
        for missing in [SSE3, SSSE3, SSE41, SSE42, AVX] {
            let cpu = masked(missing, 0, 0);
            let want = X86Cpu {
                sse41: missing != SSE41,
                sse42: missing != SSE42,
                pclmulqdq: true,
                ..NO_FEATURES
            };
            assert_eq!(cpu, want, "without {missing:#x}");
            if missing == SSE41 {
                assert_tiers(
                    cpu,
                    PerformanceTier::SoftwareTable,
                    PerformanceTier::SoftwareTable,
                );
            } else {
                assert_tiers(
                    cpu,
                    PerformanceTier::X86_64SsePclmulqdq,
                    PerformanceTier::X86SsePclmulqdq,
                );
            }
        }
    }

    /// Without SSE or SSE2, neither PCLMULQDQ nor AVX, and so no tier.
    #[test]
    fn pclmulqdq_and_avx_need_sse2() {
        for missing in [SSE, SSE2] {
            let cpu = masked(0, missing, 0);
            let want = X86Cpu {
                sse41: true,
                sse42: true,
                ..NO_FEATURES
            };
            assert_eq!(cpu, want, "without {missing:#x}");
            assert_tiers(
                cpu,
                PerformanceTier::SoftwareTable,
                PerformanceTier::SoftwareTable,
            );
        }
    }

    #[test]
    fn vpclmulqdq_needs_pclmulqdq() {
        let cpu = masked(PCLMULQDQ, 0, 0);
        let want = X86Cpu {
            pclmulqdq: false,
            vpclmulqdq: false,
            ..ALL_FEATURES
        };
        assert_eq!(cpu, want);
        assert_tiers(
            cpu,
            PerformanceTier::SoftwareTable,
            PerformanceTier::SoftwareTable,
        );
    }

    /// Without FMA, F16C or AVX512F, no AVX-512 feature: the 256-bit tier.
    #[test]
    fn avx512_needs_fma_f16c_and_avx512f() {
        for (leaf1_ecx, leaf7_ebx) in [(FMA, 0), (F16C, 0), (0, AVX512F)] {
            let cpu = masked(leaf1_ecx, 0, leaf7_ebx);
            let want = X86Cpu {
                avx512f: false,
                avx512bw: false,
                avx512vl: false,
                ..ALL_FEATURES
            };
            assert_eq!(cpu, want, "without {leaf1_ecx:#x}, {leaf7_ebx:#x}");
            assert_tiers(
                cpu,
                PerformanceTier::X86_64Avx2Vpclmulqdq,
                PerformanceTier::X86_64Avx2Vpclmulqdq,
            );
        }
    }

    /// Without AVX2, no AVX-512 feature, and the 256-bit tier needs AVX2 itself: the SSE tier.
    #[test]
    fn avx512_needs_avx2() {
        let cpu = masked(0, 0, AVX2);
        let want = X86Cpu {
            avx2: false,
            avx512f: false,
            avx512bw: false,
            avx512vl: false,
            ..ALL_FEATURES
        };
        assert_eq!(cpu, want);
        assert_tiers(
            cpu,
            PerformanceTier::X86_64SsePclmulqdq,
            PerformanceTier::X86SsePclmulqdq,
        );
    }

    /// PCLMULQDQ without SSE4.1 is no tier, as with `std`.
    #[test]
    fn pclmulqdq_needs_sse41() {
        let cpu = X86Cpu::from_leaves(0xb, PCLMULQDQ | SSE42, SSE_EDX, 0, 0, None);
        assert!(!cpu.capabilities().has_pclmulqdq);
        assert_tiers(
            cpu,
            PerformanceTier::SoftwareTable,
            PerformanceTier::SoftwareTable,
        );
    }

    /// On the CPU the tests run on, CPUID read here agrees with `is_x86_feature_detected!`.
    #[test]
    #[cfg(all(
        any(crc_turbo_arch = "x86", crc_turbo_arch = "x86_64"),
        target_feature = "sse2",
        not(miri)
    ))]
    fn cpuid_agrees_with_the_standard_library() {
        use std::arch::is_x86_feature_detected;

        let cpu = X86Cpu::from_cpuid();
        assert_eq!(cpu.sse41, is_x86_feature_detected!("sse4.1"));
        assert_eq!(cpu.sse42, is_x86_feature_detected!("sse4.2"));
        assert_eq!(cpu.pclmulqdq, is_x86_feature_detected!("pclmulqdq"));
        assert_eq!(cpu.avx, is_x86_feature_detected!("avx"));
        assert_eq!(cpu.avx2, is_x86_feature_detected!("avx2"));
        assert_eq!(cpu.vpclmulqdq, is_x86_feature_detected!("vpclmulqdq"));
        assert_eq!(cpu.avx512f, is_x86_feature_detected!("avx512f"));
        assert_eq!(cpu.avx512bw, is_x86_feature_detected!("avx512bw"));
        assert_eq!(cpu.avx512vl, is_x86_feature_detected!("avx512vl"));
    }
}

/// What [`assume_cpu_features`] adds to detection, on each side of every tier it can reach. The
/// features are passed in rather than assumed, as the tests share one process and one choice.
#[cfg(test)]
mod assumed_feature_tests {
    use super::*;

    const ALL: [CpuFeatures; 12] = [
        CpuFeatures::AES,
        CpuFeatures::CRC,
        CpuFeatures::SHA3,
        CpuFeatures::SSE4_1,
        CpuFeatures::SSE4_2,
        CpuFeatures::PCLMULQDQ,
        CpuFeatures::AVX,
        CpuFeatures::AVX2,
        CpuFeatures::VPCLMULQDQ,
        CpuFeatures::AVX512F,
        CpuFeatures::AVX512BW,
        CpuFeatures::AVX512VL,
    ];

    fn set(features: &[CpuFeatures]) -> CpuFeatures {
        features
            .iter()
            .fold(CpuFeatures::NONE, |set, &feature| set.union(feature))
    }

    /// The tier `capabilities` select, on any host, and through dispatch's own choice on the
    /// architecture it is for.
    fn tier(capabilities: ArchCapabilities, own_arch: bool) -> PerformanceTier {
        let tier = select_performance_tier_for_test(&capabilities);
        if own_arch {
            assert_eq!(select_performance_tier(&capabilities), tier);
        }
        tier
    }

    fn aarch64_tier(aes: bool, sha3: bool, assumed: &[CpuFeatures]) -> PerformanceTier {
        tier(
            aarch64_capabilities(aes, false, sha3, set(assumed)),
            cfg!(crc_turbo_arch = "aarch64"),
        )
    }

    fn x86_64_tier(cpu: X86Cpu, assumed: &[CpuFeatures]) -> PerformanceTier {
        tier(
            cpu.with_assumed(set(assumed)).capabilities(),
            cfg!(crc_turbo_arch = "x86_64"),
        )
    }

    /// A CPU nothing is known of, as on `i586` without `std`.
    const UNKNOWN: X86Cpu = X86Cpu {
        sse41: false,
        sse42: false,
        pclmulqdq: false,
        avx: false,
        avx2: false,
        vpclmulqdq: false,
        avx512f: false,
        avx512bw: false,
        avx512vl: false,
    };

    const SSE: X86Cpu = X86Cpu {
        sse41: true,
        sse42: true,
        pclmulqdq: true,
        ..UNKNOWN
    };

    #[test]
    fn union_and_contains() {
        assert_eq!(CpuFeatures::default(), CpuFeatures::NONE);
        for (i, a) in ALL.into_iter().enumerate() {
            assert!(a.contains(a) && a.contains(CpuFeatures::NONE));
            assert!(!CpuFeatures::NONE.contains(a));
            assert_eq!(a.union(a), a);
            assert_eq!(a.union(CpuFeatures::NONE), a);
            for b in ALL.into_iter().skip(i + 1) {
                let both = a.union(b);
                assert_eq!(both, b.union(a));
                assert!(!a.contains(b) && !b.contains(a));
                assert!(both.contains(a) && both.contains(b) && both.contains(both));
                assert!(!a.contains(both) && !b.contains(both));
            }
        }
    }

    #[test]
    fn aarch64_tiers() {
        use CpuFeatures as F;
        use PerformanceTier::{AArch64Aes, AArch64AesSha3, SoftwareTable};

        assert_eq!(aarch64_tier(false, false, &[]), SoftwareTable);
        assert_eq!(aarch64_tier(false, false, &[F::CRC]), SoftwareTable);
        assert_eq!(aarch64_tier(false, false, &[F::SHA3]), SoftwareTable);
        assert_eq!(aarch64_tier(false, false, &[F::AES]), AArch64Aes);
        assert_eq!(
            aarch64_tier(false, false, &[F::AES, F::SHA3]),
            AArch64AesSha3
        );
        // Added to what is detected, and never taken from it
        assert_eq!(aarch64_tier(true, false, &[]), AArch64Aes);
        assert_eq!(aarch64_tier(true, false, &[F::SHA3]), AArch64AesSha3);
        assert_eq!(aarch64_tier(true, true, &[F::CRC]), AArch64AesSha3);
    }

    /// Every 32-bit arm tier from both sources, alone and together, through dispatch's own
    /// choice.
    #[test]
    fn arm_tiers() {
        use CpuFeatures as F;
        use PerformanceTier::{ArmCrc, ArmNeonPmull, ArmNeonPmullCrc, SoftwareTable};

        let tier = |detected: &[F], assumed: &[F]| {
            let capabilities = arm_capabilities(set(detected), set(assumed));
            let tier = select_arm_tier(&capabilities);
            #[cfg(crc_turbo_arm_kernels)]
            assert_eq!(choose_tier(&capabilities, None), tier);
            tier
        };

        assert_eq!(tier(&[], &[]), SoftwareTable);
        assert_eq!(tier(&[], &[F::CRC]), ArmCrc);
        assert_eq!(tier(&[], &[F::AES]), ArmNeonPmull);
        assert_eq!(tier(&[], &[F::AES, F::CRC]), ArmNeonPmullCrc);
        // Added to what is detected, and never taken from it
        assert_eq!(tier(&[F::CRC], &[]), ArmCrc);
        assert_eq!(tier(&[F::AES], &[]), ArmNeonPmull);
        assert_eq!(tier(&[F::CRC], &[F::AES]), ArmNeonPmullCrc);
        assert_eq!(tier(&[F::AES], &[F::CRC]), ArmNeonPmullCrc);
        assert_eq!(tier(&[F::AES, F::CRC], &[]), ArmNeonPmullCrc);
        // SHA3 has no 32-bit instructions, and the x86 features are another architecture's
        assert_eq!(tier(&[], &ALL[2..]), SoftwareTable);
    }

    /// `ID_ISAR5` of a Cortex-A72 with and without its cryptography extension, then each field
    /// alone.
    #[test]
    fn id_isar5() {
        use CpuFeatures as F;

        assert_eq!(F::from_id_isar5(0x0001_1121), F::AES.union(F::CRC));
        assert_eq!(F::from_id_isar5(0x0001_0001), F::CRC);
        assert_eq!(F::from_id_isar5(0), F::NONE);
        // The AES instructions without PMULL
        assert_eq!(F::from_id_isar5(0x0001_1111), F::CRC);
        assert_eq!(F::from_id_isar5(0x0000_0010), F::NONE);
        assert_eq!(F::from_id_isar5(0x0000_0020), F::AES);
        assert_eq!(F::from_id_isar5(0x0001_0000), F::CRC);
        // Every other field at its highest
        assert_eq!(F::from_id_isar5(!0x000f_00f0), F::NONE);
    }

    /// `ID_AA64ISAR0_EL1` of a Cortex-A72 with and without its cryptography extension and of a
    /// Neoverse N1, then a CPU with SHA3, then each field alone.
    #[test]
    fn id_aa64isar0() {
        use CpuFeatures as F;

        let aes_crc = F::AES.union(F::CRC);
        assert_eq!(F::from_id_aa64isar0(0x0000_0000_0001_1120), aes_crc);
        assert_eq!(F::from_id_aa64isar0(0x0000_0000_0001_0000), F::CRC);
        assert_eq!(F::from_id_aa64isar0(0x0000_1000_1021_1120), aes_crc);
        assert_eq!(
            F::from_id_aa64isar0(0x0000_1001_1021_2120),
            aes_crc.union(F::SHA3)
        );
        assert_eq!(F::from_id_aa64isar0(0), F::NONE);
        // The AES instructions without PMULL
        assert_eq!(F::from_id_aa64isar0(0x0000_0000_0001_1110), F::CRC);
        assert_eq!(F::from_id_aa64isar0(0x0000_0000_0000_0010), F::NONE);
        assert_eq!(F::from_id_aa64isar0(0x0000_0000_0000_0020), F::AES);
        assert_eq!(F::from_id_aa64isar0(0x0000_0001_0000_0000), F::SHA3);
        // Every other field at its highest
        assert_eq!(F::from_id_aa64isar0(!0x0000_000f_000f_00f0), F::NONE);
    }

    /// The kernel's bits, each needed feature missing in turn.
    #[test]
    fn aarch64_hwcap() {
        use CpuFeatures as F;

        let bits = |bits: &[u32]| bits.iter().fold(0u64, |hwcap, bit| hwcap | 1 << bit);
        let all = F::AES.union(F::CRC).union(F::SHA3);
        // asimd, aes, pmull, sha1, sha2, crc32, sha3 and sha512
        let every = [1, 3, 4, 5, 6, 7, 17, 21];
        assert_eq!(aarch64_hwcap_features(0), F::NONE);
        assert_eq!(aarch64_hwcap_features(bits(&every)), all);
        assert_eq!(aarch64_hwcap_features(!bits(&every)), F::NONE);
        assert_eq!(aarch64_hwcap_features(bits(&[1, 3, 4])), F::AES);
        assert_eq!(aarch64_hwcap_features(bits(&[7])), F::CRC);
        assert_eq!(aarch64_hwcap_features(bits(&[1, 5, 6, 17, 21])), F::SHA3);
        for (missing, left) in [
            (1, F::CRC),
            (3, F::CRC.union(F::SHA3)),
            (4, F::CRC.union(F::SHA3)),
            (5, F::AES.union(F::CRC)),
            (6, F::AES.union(F::CRC)),
            (7, F::AES.union(F::SHA3)),
            (17, F::AES.union(F::CRC)),
            (21, F::AES.union(F::CRC)),
        ] {
            let hwcap = bits(&every) & !(1 << missing);
            assert_eq!(aarch64_hwcap_features(hwcap), left, "without bit {missing}");
        }
    }

    /// 32-bit arm's features and tier for the kernel's bits, each bit a tier needs missing in turn.
    #[test]
    fn arm_hwcap() {
        use CpuFeatures as F;
        use PerformanceTier::{ArmCrc, ArmNeonPmull, ArmNeonPmullCrc, SoftwareTable};

        // neon in the first word, pmull and crc32 in the second
        const NEON: u64 = 1 << 12;
        const PMULL: u64 = 1 << 1;
        const CRC32: u64 = 1 << 4;
        let both = F::AES.union(F::CRC);
        for (hwcap, hwcap2, features, tier) in [
            (0, 0, F::NONE, SoftwareTable),
            (NEON, PMULL | CRC32, both, ArmNeonPmullCrc),
            (NEON, PMULL, F::AES, ArmNeonPmull),
            (NEON, CRC32, F::CRC, ArmCrc),
            (NEON, 0, F::NONE, SoftwareTable),
            (0, PMULL | CRC32, F::CRC, ArmCrc),
            (0, PMULL, F::NONE, SoftwareTable),
            (!NEON, !(PMULL | CRC32), F::NONE, SoftwareTable),
            // Each word's bits in the other
            (PMULL | CRC32, NEON, F::NONE, SoftwareTable),
        ] {
            let got = arm_hwcap_features(hwcap, hwcap2);
            assert_eq!(got, features, "{hwcap:#x} {hwcap2:#x}");
            assert_eq!(select_arm_tier(&arm_capabilities(got, F::NONE)), tier);
        }
    }

    /// The tier for the kernel's bits, each bit a tier needs missing in turn.
    #[test]
    fn aarch64_hwcap_tiers() {
        use PerformanceTier::{AArch64Aes, AArch64AesSha3, SoftwareTable};

        let tier = |hwcap| aarch64_tier(false, false, &[aarch64_hwcap_features(hwcap)]);
        // asimd, aes, pmull, sha1, sha2, crc32, sha3 and sha512
        let every = [1, 3, 4, 5, 6, 7, 17, 21]
            .iter()
            .fold(0u64, |hwcap, bit| hwcap | 1 << bit);
        assert_eq!(tier(0), SoftwareTable);
        assert_eq!(tier(every), AArch64AesSha3);
        for (missing, left) in [
            (1, SoftwareTable),
            (3, SoftwareTable),
            (4, SoftwareTable),
            (5, AArch64Aes),
            (6, AArch64Aes),
            (7, AArch64AesSha3),
            (17, AArch64Aes),
            (21, AArch64Aes),
        ] {
            assert_eq!(tier(every & !(1 << missing)), left, "without bit {missing}");
        }
    }

    /// On the CPU the tests run on, what a build without `std` detects, and the tier it runs,
    /// agree with `is_aarch64_feature_detected!`.
    #[test]
    #[cfg(all(
        crc_turbo_arch = "aarch64",
        not(feature = "std"),
        any(target_os = "linux", target_os = "android"),
        not(miri)
    ))]
    fn detection_agrees_with_the_standard_library() {
        use std::arch::is_aarch64_feature_detected;

        let aes = is_aarch64_feature_detected!("aes") && is_aarch64_feature_detected!("pmull");
        let sha3 = is_aarch64_feature_detected!("sha3");
        let detected = detect_aarch64_features();
        assert_eq!(detected.has_aes, aes);
        assert_eq!(detected.has_crc, is_aarch64_feature_detected!("crc"));
        assert_eq!(detected.has_sha3, sha3);
        assert_eq!(get_arch_ops().get_tier(), aarch64_tier(aes, sha3, &[]));
    }

    /// The CRC32 instructions, which pick the fusion kernel and not the tier.
    #[test]
    fn aarch64_crc() {
        let crc = |crc, assumed| aarch64_capabilities(true, crc, true, assumed).has_crc;
        assert!(!crc(false, CpuFeatures::NONE));
        assert!(!crc(false, CpuFeatures::AES.union(CpuFeatures::SHA3)));
        assert!(crc(false, CpuFeatures::CRC));
        assert!(crc(true, CpuFeatures::NONE));
    }

    #[test]
    fn x86_64_tiers() {
        use CpuFeatures as F;
        use PerformanceTier::{
            SoftwareTable, X86_64Avx2Vpclmulqdq, X86_64Avx512Pclmulqdq, X86_64Avx512Vpclmulqdq,
            X86_64SsePclmulqdq,
        };

        assert_eq!(x86_64_tier(UNKNOWN, &[]), SoftwareTable);
        assert_eq!(x86_64_tier(UNKNOWN, &[F::SSE4_1]), SoftwareTable);
        assert_eq!(x86_64_tier(UNKNOWN, &[F::PCLMULQDQ]), SoftwareTable);
        assert_eq!(
            x86_64_tier(UNKNOWN, &[F::SSE4_1, F::PCLMULQDQ]),
            X86_64SsePclmulqdq
        );

        assert_eq!(x86_64_tier(SSE, &[]), X86_64SsePclmulqdq);
        assert_eq!(x86_64_tier(SSE, &[F::AVX2]), X86_64SsePclmulqdq);
        assert_eq!(x86_64_tier(SSE, &[F::VPCLMULQDQ]), X86_64SsePclmulqdq);
        assert_eq!(
            x86_64_tier(SSE, &[F::AVX2, F::VPCLMULQDQ]),
            X86_64Avx2Vpclmulqdq
        );

        let avx512 = [F::AVX512F, F::AVX512BW, F::AVX512VL];
        assert_eq!(x86_64_tier(SSE, &avx512), X86_64Avx512Pclmulqdq);
        let with_avx2 = |avx512: &[F]| [avx512, &[F::AVX2, F::VPCLMULQDQ]].concat();
        assert_eq!(
            x86_64_tier(SSE, &with_avx2(&avx512)),
            X86_64Avx512Vpclmulqdq
        );
        for missing in avx512 {
            let two: Vec<F> = avx512.into_iter().filter(|&f| f != missing).collect();
            assert_eq!(x86_64_tier(SSE, &two), X86_64SsePclmulqdq);
            assert_eq!(x86_64_tier(SSE, &with_avx2(&two)), X86_64Avx2Vpclmulqdq);
        }
    }

    /// Every 32-bit x86 tier. AVX-512, whole or in part, changes none of them.
    #[test]
    fn x86_tiers() {
        use CpuFeatures as F;
        use PerformanceTier::{SoftwareTable, X86SsePclmulqdq, X86_64Avx2Vpclmulqdq};

        let tier = |cpu: X86Cpu, assumed: &[F]| {
            let capabilities = cpu.with_assumed(set(assumed)).capabilities();
            let tier = select_x86_tier(&capabilities);
            if cfg!(crc_turbo_arch = "x86") {
                assert_eq!(select_performance_tier(&capabilities), tier);
            }
            tier
        };

        for avx512 in [
            &[][..],
            &[F::AVX512BW, F::AVX512VL],
            &[F::AVX512F, F::AVX512BW, F::AVX512VL],
        ] {
            let tier = |cpu, assumed: &[F]| tier(cpu, &[assumed, avx512].concat());
            let wide = [F::AVX2, F::VPCLMULQDQ];
            assert_eq!(tier(UNKNOWN, &[]), SoftwareTable);
            assert_eq!(tier(UNKNOWN, &[F::SSE4_1]), SoftwareTable);
            assert_eq!(tier(UNKNOWN, &[F::PCLMULQDQ]), SoftwareTable);
            // The 256-bit tier's kernels use the SSE tier's features too
            assert_eq!(tier(UNKNOWN, &wide), SoftwareTable);
            assert_eq!(tier(UNKNOWN, &[F::SSE4_1, F::PCLMULQDQ]), X86SsePclmulqdq);
            assert_eq!(tier(SSE, &[]), X86SsePclmulqdq);
            assert_eq!(tier(SSE, &[F::AVX2]), X86SsePclmulqdq);
            assert_eq!(tier(SSE, &[F::VPCLMULQDQ]), X86SsePclmulqdq);
            assert_eq!(tier(SSE, &wide), X86_64Avx2Vpclmulqdq);
        }
    }

    /// Each x86 feature sets itself and nothing else, SSE4.2 and AVX included, which pick
    /// kernels and not the tier; and nothing assumed takes nothing away.
    #[test]
    fn x86_features_one_by_one() {
        let fields = |cpu: X86Cpu| {
            [
                cpu.sse41,
                cpu.sse42,
                cpu.pclmulqdq,
                cpu.avx,
                cpu.avx2,
                cpu.vpclmulqdq,
                cpu.avx512f,
                cpu.avx512bw,
                cpu.avx512vl,
            ]
        };
        for (i, feature) in ALL[3..].iter().enumerate() {
            let mut want = [false; 9];
            want[i] = true;
            assert_eq!(fields(UNKNOWN.with_assumed(*feature)), want, "{feature:?}");
        }
        assert_eq!(SSE.with_assumed(CpuFeatures::NONE), SSE);
    }

    /// A feature of the other architecture changes nothing.
    #[test]
    fn the_other_architectures_features_are_ignored() {
        assert_eq!(UNKNOWN.with_assumed(set(&ALL[..3])), UNKNOWN);
        let aarch64 = aarch64_capabilities(false, false, false, set(&ALL[3..]));
        assert!(!aarch64.has_aes && !aarch64.has_crc && !aarch64.has_sha3);
    }
}

/// A `MIDR_EL1` file, whole and malformed.
#[cfg(test)]
mod midr_tests {
    use super::midr_from_sysfs;

    #[test]
    fn reads_the_value_linux_writes() {
        // Graviton 4's Neoverse V2, two revisions
        for (text, midr) in [
            ("0x00000000410fd4f1", 0x410f_d4f1),
            ("0x00000000410fd4f0", 0x410f_d4f0),
            ("0x00000000410FD4F1", 0x410f_d4f1),
            ("0x410fd4f1", 0x410f_d4f1),
            ("0xffffffffffffffff", u64::MAX),
        ] {
            let bare = &text[2..];
            for text in [text, bare] {
                assert_eq!(midr_from_sysfs(text.as_bytes()), midr, "{text:?}");
                let line = format!("{text}\n");
                assert_eq!(midr_from_sysfs(line.as_bytes()), midr, "{line:?}");
            }
        }
    }

    #[test]
    fn anything_else_is_0() {
        for text in [
            &b""[..],
            b"\n",
            b"0x",
            b"0x\n",
            b"0x410fd4g1\n",
            b"0x410f d4f1\n",
            b"0x410fd4f1\n\n",
            b"0x410fd4f1\n0x410fd4f1\n",
            b"0x410fd4f1\0",
            b" 0x410fd4f1\n",
            b"+410fd4f1\n",
            b"-410fd4f1\n",
            b"0x0x410fd4f1\n",
            b"\xff\xfe\n",
            // 17 digits, one more than a register has
            b"0x000000000410fd4f1\n",
            b"0x10000000000000000\n",
            // As much as the reader without `std` holds
            &[b'1'; 32],
        ] {
            assert_eq!(midr_from_sysfs(text), 0, "{:?}", text.escape_ascii());
        }
    }
}

/// `AT_HWCAP` and `AT_HWCAP2` out of an auxiliary vector, read in pieces of any size, with 32-bit
/// and 64-bit words.
#[cfg(test)]
mod auxv_tests {
    use super::hwcaps_from_auxv;

    const AT_NULL: u64 = 0;
    const AT_PAGESZ: u64 = 6;
    const AT_HWCAP: u64 = 16;
    const AT_HWCAP2: u64 = 26;
    /// A value with every byte its own, in either size of word.
    const HWCAP: u64 = 0x8192_a3b4;
    const HWCAP2: u64 = 0x1526_3748;
    /// One that only a 64-bit word holds.
    const WIDE: u64 = 0x8192_a3b4_c5d6_e7f8;

    fn auxv<const WORD: usize>(entries: &[(u64, u64)]) -> Vec<u8> {
        let word = |value: u64| match WORD {
            4 => u32::try_from(value).unwrap().to_ne_bytes().to_vec(),
            _ => value.to_ne_bytes().to_vec(),
        };
        entries
            .iter()
            .flat_map(|&(kind, value)| [word(kind), word(value)].concat())
            .collect()
    }

    /// A vector as the kernel lays one out, with values equal to the types looked for.
    fn whole<const WORD: usize>() -> Vec<u8> {
        auxv::<WORD>(&[
            (33, AT_HWCAP),
            (AT_HWCAP, HWCAP),
            (AT_PAGESZ, AT_HWCAP2),
            (AT_HWCAP2, HWCAP2),
            (AT_NULL, 0),
        ])
    }

    /// Reads `file` at most `chunk` bytes at a time, then gives `end`: `Some(0)`, the end of the
    /// file, or `None`, an error.
    fn read_by<const WORD: usize>(file: &[u8], chunk: usize, end: Option<usize>) -> (u64, u64) {
        let mut rest = file;
        let mut ended = false;
        hwcaps_from_auxv::<WORD>(|buffer| {
            assert!(!buffer.is_empty() && !ended);
            if rest.is_empty() {
                ended = true;
                return end;
            }
            let (now, later) = rest.split_at(chunk.min(buffer.len()).min(rest.len()));
            buffer[..now.len()].copy_from_slice(now);
            rest = later;
            Some(now.len())
        })
    }

    fn parse<const WORD: usize>(entries: &[(u64, u64)]) -> (u64, u64) {
        read_by::<WORD>(&auxv::<WORD>(entries), usize::MAX, Some(0))
    }

    #[test]
    fn finds_the_entries_in_either_order() {
        fn check<const WORD: usize>() {
            let (one, two) = ((AT_HWCAP, HWCAP), (AT_HWCAP2, HWCAP2));
            let end = (AT_NULL, 0);
            assert_eq!(parse::<WORD>(&[one, two, end]), (HWCAP, HWCAP2));
            assert_eq!(parse::<WORD>(&[two, one, end]), (HWCAP, HWCAP2));
        }
        check::<4>();
        check::<8>();
        assert_eq!(parse::<8>(&[(AT_HWCAP, WIDE), (AT_NULL, 0)]), (WIDE, 0));
    }

    /// Every size of read, so an entry is split at each of its bytes, and a file longer than the
    /// parser's buffer, with entries across the buffer's end.
    #[test]
    fn finds_entries_split_across_reads() {
        fn check<const WORD: usize>() {
            let short = whole::<WORD>();
            for chunk in 1..=short.len() {
                let got = read_by::<WORD>(&short, chunk, Some(0));
                assert_eq!(got, (HWCAP, HWCAP2), "{WORD} by {chunk}");
            }
            let mut long = auxv::<WORD>(&[(AT_PAGESZ, 4096); 70]);
            long.extend(short);
            assert!(long.len() > 512);
            for chunk in [7, 16, 509, usize::MAX] {
                let got = read_by::<WORD>(&long, chunk, Some(0));
                assert_eq!(got, (HWCAP, HWCAP2), "{WORD}, long, by {chunk}");
            }
        }
        check::<4>();
        check::<8>();
    }

    #[test]
    fn a_missing_entry_is_zero() {
        fn check<const WORD: usize>() {
            let (one, two) = ((AT_HWCAP, HWCAP), (AT_HWCAP2, HWCAP2));
            let (other, end) = ((AT_PAGESZ, AT_HWCAP), (AT_NULL, 0));
            assert_eq!(parse::<WORD>(&[]), (0, 0));
            assert_eq!(parse::<WORD>(&[end]), (0, 0));
            assert_eq!(parse::<WORD>(&[other, end]), (0, 0));
            assert_eq!(parse::<WORD>(&[other, one, end]), (HWCAP, 0));
            assert_eq!(parse::<WORD>(&[other, two, end]), (0, HWCAP2));
        }
        check::<4>();
        check::<8>();
    }

    /// The vector ends at `AT_NULL`, whatever follows it.
    #[test]
    fn an_entry_past_the_end_is_not_read() {
        fn check<const WORD: usize>() {
            let past = auxv::<WORD>(&[(AT_HWCAP2, HWCAP2), (AT_NULL, 0), (AT_HWCAP, HWCAP)]);
            for chunk in 1..=past.len() {
                let got = read_by::<WORD>(&past, chunk, Some(0));
                assert_eq!(got, (0, HWCAP2), "{WORD} by {chunk}");
            }
        }
        check::<4>();
        check::<8>();
    }

    /// Where the file ends or a read fails, the entries that were whole by then count.
    #[test]
    fn a_truncated_vector_or_a_failed_read() {
        fn check<const WORD: usize>() {
            let file = whole::<WORD>();
            for end in [Some(0), None] {
                for len in 0..=file.len() {
                    let entry =
                        |index: usize, value| if len >= index * 2 * WORD { value } else { 0 };
                    let want = (entry(2, HWCAP), entry(4, HWCAP2));
                    for chunk in [1, 7, 16, usize::MAX] {
                        let got = read_by::<WORD>(&file[..len], chunk, end);
                        assert_eq!(got, want, "{WORD}: {len} by {chunk}");
                    }
                }
            }
        }
        check::<4>();
        check::<8>();
    }
}
