// Copyright 2025 Don MacAskill. Licensed under MIT or Apache-2.0.

//! This module provides x86_64-specific implementations of the ArchOps trait.

#![cfg(target_arch = "x86_64")]

/// The AVX2 and VPCLMULQDQ tier's operations, which also run on x86.
pub mod avx2_vpclmulqdq {
    pub use crate::arch::x86::avx2_vpclmulqdq::X86_64Avx2VpclmulqdqOps;
}
pub mod avx512;
pub mod avx512_vpclmulqdq;
#[cfg(feature = "std")]
pub(crate) mod iso_hdlc_fold512;
