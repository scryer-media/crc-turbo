//! CRC-32/ISO-HDLC and CRC-32/ISCSI with the CRC32 instructions, which AArch32 has for bytes,
//! halfwords and words only.
//!
//! - Without PMULL, [`streams`]: three independent CRC32 chains over consecutive runs of
//!   `STREAM` bytes, so the core overlaps the instructions' latency, joined after each block by a
//!   shift of `STREAM` bytes read from four byte tables; then blocks of three `SHORT_STREAM`
//!   runs, then one chain.
//! - With PMULL, [`lanes`]: four 128-bit lanes folded 64 bytes at a time and then 16 at a time,
//!   reduced to 32 bits by four CRC32 instructions, as aarch64's `v4` lane kernel is; shorter
//!   buffers take [`streams`].

use crate::crc32::consts::{CRC32_ISCSI, CRC32_ISO_HDLC};
use crate::crc32::powers::{iscsi_fold_keys, iso_hdlc_fold_keys, times, x_to_the};

/// The bytes each of the three streams covers per block.
const STREAM: usize = 256;

/// The same for the blocks after the last of `STREAM`: three streams beat one from 192 bytes on
/// a Graviton3 in AArch32 state, and `STREAM` beat shorter runs on long buffers.
const SHORT_STREAM: usize = 64;

/// The shortest buffer the lane kernel takes: one stride of its four lanes.
const LANES_MIN: usize = 64;

/// `SHIFT[j][b]` is the register holding byte `b` at byte `j`, moved past `n` zero bytes:
/// `(b << 8j) * x^(8n) mod P`, in the reflected order where `x^0` is the top bit.
type ShiftTable = [[u32; 256]; 4];

/// The shift tables for `STREAM` and for `SHORT_STREAM`, in that order.
type ShiftTables = [ShiftTable; 2];

const fn shift_table(poly: u32, n: usize) -> ShiftTable {
    let k = x_to_the(8 * n as u64, poly);
    let mut table = [[0u32; 256]; 4];
    let mut j = 0;
    while j < 4 {
        let mut b = 0;
        while b < 256 {
            table[j][b] = times((b as u32) << (8 * j), k, poly);
            b += 1;
        }
        j += 1;
    }
    table
}

const ISO_HDLC_POLY: u32 = (CRC32_ISO_HDLC.poly as u32).reverse_bits();
const ISCSI_POLY: u32 = (CRC32_ISCSI.poly as u32).reverse_bits();

static ISO_HDLC_SHIFT: ShiftTables = [
    shift_table(ISO_HDLC_POLY, STREAM),
    shift_table(ISO_HDLC_POLY, SHORT_STREAM),
];
static ISCSI_SHIFT: ShiftTables = [
    shift_table(ISCSI_POLY, STREAM),
    shift_table(ISCSI_POLY, SHORT_STREAM),
];

/// The lane kernel's key pairs: lanes 64 bytes apart, then 16 and 32 for the reduction.
type LaneKeys = [[u64; 2]; 3];

static ISO_HDLC_LANE_KEYS: LaneKeys = [
    iso_hdlc_fold_keys(64),
    iso_hdlc_fold_keys(16),
    iso_hdlc_fold_keys(32),
];
static ISCSI_LANE_KEYS: LaneKeys = [
    iscsi_fold_keys(64),
    iscsi_fold_keys(16),
    iscsi_fold_keys(32),
];

/// CRC-32/ISO-HDLC's state after `data`, without the final XOR.
///
/// # Safety
/// The CPU has the CRC32 instructions, and PMULL with NEON if `pmull`.
#[inline(always)]
pub(super) unsafe fn iso_hdlc(state: u32, data: &[u8], pmull: bool) -> u32 {
    if pmull && data.len() >= LANES_MIN {
        iso_hdlc_lanes(state, data.as_ptr(), data.len(), &ISO_HDLC_LANE_KEYS)
    } else {
        iso_hdlc_streams(state, data.as_ptr(), data.len(), &ISO_HDLC_SHIFT)
    }
}

/// CRC-32/ISCSI's state after `data`, without the final XOR.
///
/// # Safety
/// The CPU has the CRC32 instructions, and PMULL with NEON if `pmull`.
#[inline(always)]
pub(super) unsafe fn iscsi(state: u32, data: &[u8], pmull: bool) -> u32 {
    if pmull && data.len() >= LANES_MIN {
        iscsi_lanes(state, data.as_ptr(), data.len(), &ISCSI_LANE_KEYS)
    } else {
        iscsi_streams(state, data.as_ptr(), data.len(), &ISCSI_SHIFT)
    }
}

/// `r0` moved past one stream's bytes with the shift table at `r3`, into `r0`.
macro_rules! shift {
    () => {
        concat!(
            "uxtb r11, r0\n",
            "ldr r11, [r3, r11, lsl #2]\n",
            "uxtb r12, r0, ror #8\n",
            "add r12, r12, #256\n",
            "ldr r12, [r3, r12, lsl #2]\n",
            "eor r11, r11, r12\n",
            "uxtb r12, r0, ror #16\n",
            "add r12, r12, #512\n",
            "ldr r12, [r3, r12, lsl #2]\n",
            "eor r11, r11, r12\n",
            "lsr r12, r0, #24\n",
            "add r12, r12, #768\n",
            "ldr r12, [r3, r12, lsl #2]\n",
            "eor r0, r11, r12\n",
        )
    };
}

/// Blocks of three streams of `{$stream}` bytes while `r2` holds a block: streams at `r1`, `r4`
/// and `r5`, states `r0`, `r6` and `r8`, joined by the shift table at `r3`. `$top` and `$inner`
/// are the loops' labels.
macro_rules! blocks {
    ($w:literal, $top:literal, $inner:literal, $stream:literal) => {
        concat!(
            $top,
            ":\n",
            "add r4, r1, #{",
            $stream,
            "}\n",
            "add r5, r1, #{",
            $stream,
            "2}\n",
            "mov r6, #0\n",
            "mov r8, #0\n",
            "mov r10, #{",
            $stream,
            "_steps}\n",
            $inner,
            ":\n",
            "ldr r11, [r1], #4\n",
            "ldr r12, [r4], #4\n",
            "ldr lr, [r5], #4\n",
            $w,
            " r0, r0, r11\n",
            $w,
            " r6, r6, r12\n",
            $w,
            " r8, r8, lr\n",
            "ldr r11, [r1], #4\n",
            "ldr r12, [r4], #4\n",
            "ldr lr, [r5], #4\n",
            $w,
            " r0, r0, r11\n",
            $w,
            " r6, r6, r12\n",
            $w,
            " r8, r8, lr\n",
            "subs r10, r10, #1\n",
            "bne ",
            $inner,
            "b\n",
            // r0 = shift(shift(r0) ^ r6) ^ r8
            shift!(),
            "eor r0, r0, r6\n",
            shift!(),
            "eor r0, r0, r8\n",
            "mov r1, r5\n",
            "sub r2, r2, #{",
            $stream,
            "_block}\n",
            "cmp r2, #{",
            $stream,
            "_block}\n",
            "bhs ",
            $top,
            "b\n",
        )
    };
}

/// One CRC32 stream kernel. `r0` is the state, `r1` and `r2` the buffer, `r3` the shift tables.
macro_rules! streams {
    ($(#[$meta:meta])* $name:ident, $b:literal, $h:literal, $w:literal) => {
        $(#[$meta])*
        ///
        /// # Safety
        /// `buf` holds `len` readable bytes, and the CPU has the CRC32 instructions.
        #[unsafe(naked)]
        unsafe extern "C" fn $name(
            crc: u32,
            buf: *const u8,
            len: usize,
            tables: &ShiftTables,
        ) -> u32 {
            core::arch::naked_asm!(
                ".arch armv8-a",
                ".arch_extension crc",
                "push {{r4, r5, r6, r8, r10, r11, r12, lr}}",
                // Bytes up to a word boundary.
                "1:",
                "tst r1, #3",
                "beq 2f",
                "cmp r2, #0",
                "beq 9f",
                "ldrb r12, [r1], #1",
                concat!($b, " r0, r0, r12"),
                "sub r2, r2, #1",
                "b 1b",
                "2:",
                "cmp r2, #{long_block}",
                "blo 5f",
                blocks!($w, "3", "4", "long"),
                "5:",
                "cmp r2, #{short_block}",
                "blo 8f",
                "add r3, r3, #{table}",
                blocks!($w, "10", "11", "short"),
                // Words, then a halfword and a byte.
                "8:",
                "cmp r2, #4",
                "blo 6f",
                "ldr r12, [r1], #4",
                concat!($w, " r0, r0, r12"),
                "sub r2, r2, #4",
                "b 8b",
                "6:",
                "cmp r2, #2",
                "blo 7f",
                "ldrh r12, [r1], #2",
                concat!($h, " r0, r0, r12"),
                "sub r2, r2, #2",
                "7:",
                "cmp r2, #0",
                "beq 9f",
                "ldrb r12, [r1]",
                concat!($b, " r0, r0, r12"),
                "9:",
                "pop {{r4, r5, r6, r8, r10, r11, r12, pc}}",
                arm_kernel_end!(),
                long = const STREAM,
                long2 = const 2 * STREAM,
                long_block = const 3 * STREAM,
                long_steps = const STREAM / 8,
                short = const SHORT_STREAM,
                short2 = const 2 * SHORT_STREAM,
                short_block = const 3 * SHORT_STREAM,
                short_steps = const SHORT_STREAM / 8,
                table = const core::mem::size_of::<ShiftTable>(),
            )
        }
    };
}

streams!(
    /// CRC-32/ISO-HDLC, three CRC32 streams.
    iso_hdlc_streams, "crc32b", "crc32h", "crc32w"
);
streams!(
    /// CRC-32/ISCSI, three CRC32C streams.
    iscsi_streams, "crc32cb", "crc32ch", "crc32cw"
);

/// One PMULL lane kernel. `r0` is the state, `r1` and `r2` the buffer, at least
/// [`LANES_MIN`] bytes, `r3` the key pairs.
macro_rules! lanes {
    ($(#[$meta:meta])* $name:ident, $b:literal, $h:literal, $w:literal) => {
        $(#[$meta])*
        ///
        /// # Safety
        /// `buf` holds `len` readable bytes, at least [`LANES_MIN`], and the CPU has the CRC32
        /// instructions and PMULL with NEON.
        #[unsafe(naked)]
        unsafe extern "C" fn $name(crc: u32, buf: *const u8, len: usize, keys: &LaneKeys) -> u32 {
            core::arch::naked_asm!(
                ".arch armv8-a",
                ".arch_extension crypto",
                ".arch_extension crc",
                "vld1.8 {{d0-d3}}, [r1]!",
                "vld1.8 {{d4-d7}}, [r1]!",
                "vmov.i32 q8, #0",
                "vmov.32 d16[0], r0",
                "veor q0, q0, q8",
                "sub r2, r2, #64",
                "vld1.64 {{d28, d29}}, [r3]!",
                // Fold the four lanes 64 bytes forward.
                "1:",
                "cmp r2, #64",
                "blo 2f",
                "vld1.8 {{d16-d19}}, [r1]!",
                "vld1.8 {{d20-d23}}, [r1]!",
                "vmull.p64 q12, d0, d28",
                "vmull.p64 q13, d1, d29",
                "veor q0, q12, q8",
                "veor q0, q0, q13",
                "vmull.p64 q12, d2, d28",
                "vmull.p64 q13, d3, d29",
                "veor q1, q12, q9",
                "veor q1, q1, q13",
                "vmull.p64 q12, d4, d28",
                "vmull.p64 q13, d5, d29",
                "veor q2, q12, q10",
                "veor q2, q2, q13",
                "vmull.p64 q12, d6, d28",
                "vmull.p64 q13, d7, d29",
                "veor q3, q12, q11",
                "veor q3, q3, q13",
                "sub r2, r2, #64",
                "b 1b",
                // Into the first lane: neighbours 16 bytes apart, then the pairs 32 apart.
                "2:",
                "vld1.64 {{d30, d31}}, [r3]!",
                "vld1.64 {{d28, d29}}, [r3]",
                "vmull.p64 q12, d0, d30",
                "vmull.p64 q13, d1, d31",
                "veor q0, q12, q1",
                "veor q0, q0, q13",
                "vmull.p64 q12, d4, d30",
                "vmull.p64 q13, d5, d31",
                "veor q2, q12, q3",
                "veor q2, q2, q13",
                "vmull.p64 q12, d0, d28",
                "vmull.p64 q13, d1, d29",
                "veor q0, q12, q2",
                "veor q0, q0, q13",
                // 16 bytes at a time.
                "3:",
                "cmp r2, #16",
                "blo 4f",
                "vld1.8 {{d16, d17}}, [r1]!",
                "vmull.p64 q12, d0, d30",
                "vmull.p64 q13, d1, d31",
                "veor q0, q12, q8",
                "veor q0, q0, q13",
                "sub r2, r2, #16",
                "b 3b",
                // 128 bits to 32, times x^32.
                "4:",
                "vmov r3, r12, d0",
                "mov r0, #0",
                concat!($w, " r0, r0, r3"),
                concat!($w, " r0, r0, r12"),
                "vmov r3, r12, d1",
                concat!($w, " r0, r0, r3"),
                concat!($w, " r0, r0, r12"),
                // Bytes to a word boundary: the vector loads above take any address, and the word
                // and halfword loads below are aligned.
                "9:",
                "tst r1, #3",
                "beq 5f",
                "cmp r2, #0",
                "beq 8f",
                "ldrb r3, [r1], #1",
                concat!($b, " r0, r0, r3"),
                "sub r2, r2, #1",
                "b 9b",
                // Words, then a halfword and a byte.
                "5:",
                "cmp r2, #4",
                "blo 6f",
                "ldr r3, [r1], #4",
                concat!($w, " r0, r0, r3"),
                "sub r2, r2, #4",
                "b 5b",
                "6:",
                "cmp r2, #2",
                "blo 7f",
                "ldrh r3, [r1], #2",
                concat!($h, " r0, r0, r3"),
                "sub r2, r2, #2",
                "7:",
                "cmp r2, #0",
                "beq 8f",
                "ldrb r3, [r1]",
                concat!($b, " r0, r0, r3"),
                "8:",
                "bx lr",
                arm_kernel_end!(),
            )
        }
    };
}

lanes!(
    /// CRC-32/ISO-HDLC, four PMULL lanes.
    iso_hdlc_lanes, "crc32b", "crc32h", "crc32w"
);
lanes!(
    /// CRC-32/ISCSI, four PMULL lanes.
    iscsi_lanes, "crc32cb", "crc32ch", "crc32cw"
);
