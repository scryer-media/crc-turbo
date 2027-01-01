//! The PMULL fold for every CRC of up to 32 bits and CRC-64, reflected and forward, with the fold
//! keys of the algorithm's `CrcParams`: eight 128-bit lanes folded 128 bytes at a time, folded into
//! one with the keys for 112 down to 16 bytes, which then folds 16 bytes at a time, as
//! `algorithm.rs` does.
//!
//! The kernel returns that lane, which stands for a 16-byte message with the same CRC as the
//! bytes it folded. The table path finishes from there: the lane's bytes, then the bytes past the
//! last whole 16, from state 0.
//!
//! Forward CRCs reverse each 16 bytes of data in the register, as the other architectures do,
//! so one kernel body serves both bit orders and every width: only the keys and where the state
//! sits differ.

use crate::CrcParams;

/// The shortest buffer the fold takes for a CRC of `width` bits; shorter ones take the table
/// path. On a Graviton3 in AArch32 state, by CPU time in ARM and Thumb code, the fold beat the
/// table from 48 bytes for CRC-64 and from 96 for CRC-32 and CRC-16, whose tables are faster.
/// CRC-5, CRC-8 and CRC-31 use the CRC-32 length: their tables have the same shape.
pub(super) const fn min_len(width: u8) -> usize {
    if width == 64 {
        48
    } else {
        96
    }
}

/// What the kernels read and write, at the offsets the assembly names.
#[repr(C)]
struct FoldArgs {
    /// The data, `len` bytes, a multiple of 16 and at least 16.
    buf: *const u8,
    len: usize,
    /// Key pairs for lanes 128, 112, 96, 80, 64, 48, 32 and 16 bytes apart, each the multiplier
    /// of the lane's low half and then of its high half.
    keys: *const [[u64; 2]; 8],
    _pad: u32,
    /// The state, where it sits in the first lane.
    mask: [u64; 2],
    /// The folded lane.
    out: [u64; 2],
}

/// The CRC state after `bytes`, at least 16 of them.
///
/// # Safety
/// The CPU has NEON and PMULL.
#[inline]
pub(super) unsafe fn update(state: u64, bytes: &[u8], params: &CrcParams) -> u64 {
    debug_assert!(bytes.len() >= 16);
    // A forward state is shifted to the top of its lane, which leaves no room for other bits.
    let state = state & crate::combine::mask(params.width);
    let k = params.keys.fold_keys();
    let reflected = params.refin;
    // A reflected lane's low half takes the key `algorithm.rs` names high, a forward lane's the
    // one it names low.
    let pair = |high: usize, low: usize| {
        if reflected {
            [k[high], k[low]]
        } else {
            [k[low], k[high]]
        }
    };
    let keys = [
        pair(4, 3),
        pair(10, 9),
        pair(12, 11),
        pair(14, 13),
        pair(16, 15),
        pair(18, 17),
        pair(20, 19),
        pair(2, 1),
    ];
    let folded = bytes.len() & !15;
    let mask = if reflected {
        [state, 0]
    } else {
        [0, state << (64 - u32::from(params.width))]
    };
    let mut args = FoldArgs {
        buf: bytes.as_ptr(),
        len: folded,
        keys: &keys,
        _pad: 0,
        mask,
        out: [0; 2],
    };
    if reflected {
        fold_reflected(&mut args);
    } else {
        fold_forward(&mut args);
    }

    let [low, high] = args.out;
    let tail = &bytes[folded..];
    let mut block = [0u8; 32];
    if reflected {
        block[..8].copy_from_slice(&low.to_le_bytes());
        block[8..16].copy_from_slice(&high.to_le_bytes());
    } else {
        block[..8].copy_from_slice(&high.to_be_bytes());
        block[8..16].copy_from_slice(&low.to_be_bytes());
    }
    block[16..16 + tail.len()].copy_from_slice(tail);
    crate::arch::software::update(0, &block[..16 + tail.len()], params)
}

/// One fold kernel; `$rev` is what turns a loaded `q` register's bytes into the register order
/// (nothing for reflected CRCs, a full reversal for forward ones).
macro_rules! fold_kernel {
    ($(#[$meta:meta])* $name:ident, $rev:ident) => {
        $(#[$meta])*
        ///
        /// # Safety
        /// `args` is valid as [`FoldArgs`] describes, and the CPU has NEON and PMULL.
        #[unsafe(naked)]
        unsafe extern "C" fn $name(args: *mut FoldArgs) {
            core::arch::naked_asm!(
                ".arch armv8-a",
                ".arch_extension crypto",
                "vpush {{d8-d15}}",
                "ldr r1, [r0]",
                "ldr r2, [r0, #4]",
                "ldr r3, [r0, #8]",
                "add r12, r0, #16",
                "vld1.64 {{d30, d31}}, [r12]",
                "cmp r2, #128",
                "blo 5f",
                // Eight lanes.
                "vld1.8 {{d0, d1}}, [r1]!", $rev!(q0, d0, d1),
                "vld1.8 {{d2, d3}}, [r1]!", $rev!(q1, d2, d3),
                "vld1.8 {{d4, d5}}, [r1]!", $rev!(q2, d4, d5),
                "vld1.8 {{d6, d7}}, [r1]!", $rev!(q3, d6, d7),
                "vld1.8 {{d8, d9}}, [r1]!", $rev!(q4, d8, d9),
                "vld1.8 {{d10, d11}}, [r1]!", $rev!(q5, d10, d11),
                "vld1.8 {{d12, d13}}, [r1]!", $rev!(q6, d12, d13),
                "vld1.8 {{d14, d15}}, [r1]!", $rev!(q7, d14, d15),
                "veor q0, q0, q15",
                "sub r2, r2, #128",
                "vld1.64 {{d28, d29}}, [r3]!",
                "2:",
                "cmp r2, #128",
                "blo 3f",
                "vld1.8 {{d16, d17}}, [r1]!", $rev!(q8, d16, d17),
                "vld1.8 {{d18, d19}}, [r1]!", $rev!(q9, d18, d19),
                "vmull.p64 q10, d0, d28",
                "vmull.p64 q11, d1, d29",
                "vmull.p64 q12, d2, d28",
                "vmull.p64 q13, d3, d29",
                "veor q0, q10, q8",
                "veor q1, q12, q9",
                "veor q0, q0, q11",
                "veor q1, q1, q13",
                "vld1.8 {{d16, d17}}, [r1]!", $rev!(q8, d16, d17),
                "vld1.8 {{d18, d19}}, [r1]!", $rev!(q9, d18, d19),
                "vmull.p64 q10, d4, d28",
                "vmull.p64 q11, d5, d29",
                "vmull.p64 q12, d6, d28",
                "vmull.p64 q13, d7, d29",
                "veor q2, q10, q8",
                "veor q3, q12, q9",
                "veor q2, q2, q11",
                "veor q3, q3, q13",
                "vld1.8 {{d16, d17}}, [r1]!", $rev!(q8, d16, d17),
                "vld1.8 {{d18, d19}}, [r1]!", $rev!(q9, d18, d19),
                "vmull.p64 q10, d8, d28",
                "vmull.p64 q11, d9, d29",
                "vmull.p64 q12, d10, d28",
                "vmull.p64 q13, d11, d29",
                "veor q4, q10, q8",
                "veor q5, q12, q9",
                "veor q4, q4, q11",
                "veor q5, q5, q13",
                "vld1.8 {{d16, d17}}, [r1]!", $rev!(q8, d16, d17),
                "vld1.8 {{d18, d19}}, [r1]!", $rev!(q9, d18, d19),
                "vmull.p64 q10, d12, d28",
                "vmull.p64 q11, d13, d29",
                "vmull.p64 q12, d14, d28",
                "vmull.p64 q13, d15, d29",
                "veor q6, q10, q8",
                "veor q7, q12, q9",
                "veor q6, q6, q11",
                "veor q7, q7, q13",
                "sub r2, r2, #128",
                "b 2b",
                // Lanes 0 to 6 into lane 7, 112 down to 16 bytes ahead of it.
                "3:",
                "vld1.64 {{d28, d29}}, [r3]!",
                "vmull.p64 q10, d0, d28",
                "vmull.p64 q11, d1, d29",
                "veor q7, q7, q10",
                "veor q7, q7, q11",
                "vld1.64 {{d28, d29}}, [r3]!",
                "vmull.p64 q10, d2, d28",
                "vmull.p64 q11, d3, d29",
                "veor q7, q7, q10",
                "veor q7, q7, q11",
                "vld1.64 {{d28, d29}}, [r3]!",
                "vmull.p64 q10, d4, d28",
                "vmull.p64 q11, d5, d29",
                "veor q7, q7, q10",
                "veor q7, q7, q11",
                "vld1.64 {{d28, d29}}, [r3]!",
                "vmull.p64 q10, d6, d28",
                "vmull.p64 q11, d7, d29",
                "veor q7, q7, q10",
                "veor q7, q7, q11",
                "vld1.64 {{d28, d29}}, [r3]!",
                "vmull.p64 q10, d8, d28",
                "vmull.p64 q11, d9, d29",
                "veor q7, q7, q10",
                "veor q7, q7, q11",
                "vld1.64 {{d28, d29}}, [r3]!",
                "vmull.p64 q10, d10, d28",
                "vmull.p64 q11, d11, d29",
                "veor q7, q7, q10",
                "veor q7, q7, q11",
                "vld1.64 {{d28, d29}}, [r3]!",
                "vmull.p64 q10, d12, d28",
                "vmull.p64 q11, d13, d29",
                "veor q7, q7, q10",
                "veor q0, q7, q11",
                "b 6f",
                // Under 128 bytes: one lane.
                "5:",
                "vld1.8 {{d0, d1}}, [r1]!", $rev!(q0, d0, d1),
                "veor q0, q0, q15",
                "sub r2, r2, #16",
                "add r3, r3, #112",
                "vld1.64 {{d28, d29}}, [r3]",
                // 16 bytes at a time; d28 and d29 hold the 16-byte keys.
                "6:",
                "cmp r2, #16",
                "blo 7f",
                "vld1.8 {{d16, d17}}, [r1]!", $rev!(q8, d16, d17),
                "vmull.p64 q10, d0, d28",
                "vmull.p64 q11, d1, d29",
                "veor q0, q10, q8",
                "veor q0, q0, q11",
                "sub r2, r2, #16",
                "b 6b",
                "7:",
                "add r12, r0, #32",
                "vst1.64 {{d0, d1}}, [r12]",
                "vpop {{d8-d15}}",
                "bx lr",
                arm_kernel_end!(),
            )
        }
    };
}

/// Reflected data is in register order as loaded.
macro_rules! keep {
    ($q:ident, $lo:ident, $hi:ident) => {
        ""
    };
}

/// Forward data, all 16 bytes reversed: each half's bytes, then the halves.
macro_rules! reverse {
    ($q:ident, $lo:ident, $hi:ident) => {
        concat!(
            "vrev64.8 ",
            stringify!($q),
            ", ",
            stringify!($q),
            "\n",
            "vswp ",
            stringify!($lo),
            ", ",
            stringify!($hi)
        )
    };
}

fold_kernel!(
    /// The fold for reflected CRCs.
    fold_reflected,
    keep
);
fold_kernel!(
    /// The fold for forward CRCs.
    fold_forward,
    reverse
);
