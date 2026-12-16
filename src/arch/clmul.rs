// Copyright 2026 the crc-turbo authors. Licensed under MIT or Apache-2.0.

//! The carry-less multiply behind the combine operator's field arithmetic: one PCLMULQDQ or
//! PMULL product and a Barrett reduction, reached only through [`Clmul`], which exists only
//! after detection.

/// Proof that the selected tier has a carry-less multiply instruction.
///
/// Built only by [`Clmul::detect`], so [`Clmul::mul_mod`] runs its intrinsic only on a CPU that
/// detection has selected a tier with the instruction for. On other architectures the type is
/// uninhabited and `detect` is always `None`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg(any(
    target_arch = "x86_64",
    target_arch = "aarch64",
    all(target_arch = "arm", feature = "std")
))]
pub(crate) struct Clmul(());

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg(not(any(
    target_arch = "x86_64",
    target_arch = "aarch64",
    all(target_arch = "arm", feature = "std")
)))]
pub(crate) enum Clmul {}

#[cfg(not(any(
    target_arch = "x86_64",
    target_arch = "aarch64",
    all(target_arch = "arm", feature = "std")
)))]
impl Clmul {
    #[inline]
    pub(crate) fn detect() -> Option<Self> {
        None
    }

    #[inline]
    pub(crate) fn mul_mod(self, _a: u64, _b: u64, _poly: u64, _mu: u64, _width: u8) -> u64 {
        match self {}
    }
}

#[cfg(any(
    target_arch = "x86_64",
    target_arch = "aarch64",
    all(target_arch = "arm", feature = "std")
))]
impl Clmul {
    /// `Some` when the selected tier has the instruction.
    ///
    /// Follows the selected tier, so the software tier (detected or forced) keeps combining in
    /// software too. Every accelerated x86_64 tier requires PCLMULQDQ and every aarch64 one
    /// requires PMULL (`tier_supported` in `feature_detection`), which is what makes the
    /// instruction safe to run.
    #[inline]
    pub(crate) fn detect() -> Option<Self> {
        use crate::feature_detection::{get_arch_ops, PerformanceTier};

        match get_arch_ops().get_tier() {
            PerformanceTier::SoftwareTable => None,
            // the arm tier with the CRC32 instructions alone has no PMULL
            #[cfg(target_arch = "arm")]
            PerformanceTier::ArmCrc => None,
            _ => Some(Self(())),
        }
    }

    /// `a * b mod P(x)` for the polynomial `poly` (without its leading `x^width` term) of degree
    /// `width`, with `mu` its Barrett constant `floor(x^(2 * width) / P(x))`.
    #[inline]
    pub(crate) fn mul_mod(self, a: u64, b: u64, poly: u64, mu: u64, width: u8) -> u64 {
        // SAFETY: `self` exists only when the tier selected after detection has the instruction
        // `mul_mod_clmul` is compiled for.
        #[cfg(not(target_arch = "arm"))]
        unsafe {
            mul_mod_clmul(a, b, poly, mu, width)
        }
        // SAFETY: as above; every arm tier `detect` admits has NEON and PMULL.
        #[cfg(target_arch = "arm")]
        unsafe {
            mul_mod_arm(a, b, poly, mu, u32::from(width))
        }
    }
}

/// The full 128-bit carry-less product of two 64-bit polynomials.
///
/// # Safety
/// The CPU must support PCLMULQDQ.
#[cfg(target_arch = "x86_64")]
#[inline]
#[target_feature(enable = "pclmulqdq,sse2")]
unsafe fn clmul(a: u64, b: u64) -> u128 {
    use core::arch::x86_64::*;

    let product = _mm_clmulepi64_si128(_mm_set_epi64x(0, a as i64), _mm_set_epi64x(0, b as i64), 0);
    let low = _mm_cvtsi128_si64(product) as u64;
    let high = _mm_cvtsi128_si64(_mm_srli_si128::<8>(product)) as u64;

    ((high as u128) << 64) | low as u128
}

/// The full 128-bit carry-less product of two 64-bit polynomials.
///
/// # Safety
/// The CPU must support PMULL (the `aes` feature).
#[cfg(target_arch = "aarch64")]
#[inline]
#[target_feature(enable = "aes")]
unsafe fn clmul(a: u64, b: u64) -> u128 {
    core::arch::aarch64::vmull_p64(a, b)
}

/// `a * b mod P(x)` by a carry-less multiply and a Barrett reduction.
///
/// With `T = a * b` (degree below `2 * width - 1`), `upper = floor(T / x^width)` and
/// `mu = floor(x^(2 * width) / P(x))`, the quotient `floor(T / P(x))` is exactly
/// `floor(upper * mu / x^width)`: GF(2) has no carries for the discarded low terms to lift. The
/// remainder is then the low `width` bits of `T + quotient * P(x)`, where only `poly` reaches
/// them.
///
/// # Safety
/// The CPU must support the carry-less multiply `clmul` is compiled for.
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
#[inline]
#[cfg_attr(target_arch = "x86_64", target_feature(enable = "pclmulqdq,sse2"))]
#[cfg_attr(target_arch = "aarch64", target_feature(enable = "aes"))]
unsafe fn mul_mod_clmul(a: u64, b: u64, poly: u64, mu: u64, width: u8) -> u64 {
    let mask = u64::MAX >> (64 - u32::from(width));
    let width = u32::from(width);

    let product = clmul(a, b);
    let upper = (product >> width) as u64;
    let lower = product as u64 & mask;

    // mu's implicit x^width term contributes `upper` itself.
    let quotient = (clmul(upper, mu) >> width) as u64 ^ upper;

    lower ^ (clmul(quotient, poly) as u64 & mask)
}

/// [`mul_mod_clmul`] for 32-bit arm, the three PMULL products and their shifts in one kernel.
/// A shift of a 64-bit lane by `-width` is a right shift, and by `-64` clears it, so one sequence
/// serves every width.
///
/// # Safety
/// The CPU must have NEON and PMULL.
#[cfg(all(target_arch = "arm", feature = "std"))]
#[unsafe(naked)]
unsafe extern "C" fn mul_mod_arm(a: u64, b: u64, poly: u64, mu: u64, width: u32) -> u64 {
    core::arch::naked_asm!(
        ".arch armv8-a",
        ".arch_extension crypto",
        "vmov d0, r0, r1",
        "vmov d1, r2, r3",
        "vld1.64 {{d2, d3}}, [sp]",
        "ldr r12, [sp, #16]",
        // d4 = -width, d5 = 64 - width, d6 = width - 64, d7 = the width's mask
        "rsb r0, r12, #0",
        "rsb r1, r12, #64",
        "rsb r2, r1, #0",
        "mov r3, #0",
        "vmov d4, r0, r3",
        "vmov d5, r1, r3",
        "vmov d6, r2, r3",
        "vmov.i8 d7, #0xff",
        "vshl.u64 d7, d7, d6",
        // T = a * b; upper = T >> width; lower = T & mask
        "vmull.p64 q8, d0, d1",
        "vshl.u64 d18, d16, d4",
        "vshl.u64 d19, d17, d5",
        "vorr d18, d18, d19",
        "vand d16, d16, d7",
        // quotient = ((upper * mu) >> width) ^ upper
        "vmull.p64 q10, d18, d3",
        "vshl.u64 d20, d20, d4",
        "vshl.u64 d21, d21, d5",
        "vorr d20, d20, d21",
        "veor d20, d20, d18",
        // lower ^ ((quotient * poly) & mask)
        "vmull.p64 q11, d20, d2",
        "vand d22, d22, d7",
        "veor d16, d16, d22",
        "vmov r0, r1, d16",
        "bx lr",
        arm_kernel_end!(),
    )
}
