// Copyright 2026 crc-turbo contributors. Licensed under MIT or Apache-2.0.

//! Reduction by sparse multiples of the generator in 16-byte vectors, for WebAssembly `simd128`.
//!
//! [`crate::arch::sparse`] replaces each message bit by bits `d` places further on, for every
//! offset `d` of a sparse multiple `x^n + x^(n - d_1) + ... + 1` of the generator `G`, the
//! reduction of Sam Russell's Chorba (arXiv:2412.16398). Over GF(2) the square of a polynomial is
//! the polynomial with every exponent doubled, and the square of a multiple of `G` is a multiple
//! of `G`. So every offset can be scaled by any power of two. Scaled by 8, 16 or 32, an offset of
//! `d` bits becomes a distance of `d`, `2 * d` or `4 * d` whole bytes, and the reduction is XORs
//! of unaligned vectors with no shifts. zlib-ng's SSE4.1 CRC-32 kernel uses the same multiple
//! scaled by 64.
//!
//! A distance in whole bytes is the same whichever end of a byte comes first, so one reduction
//! serves both bit orders and no vector is byte-swapped. Only the placement of the incoming state
//! on the first bytes of the message depends on the order.
//!
//! The reduction gathers: the reduced value of the vector at byte `p` is the input there XORed
//! with the reduced values `d * scale` bytes before it, for every offset `d`. The input is not
//! written. The reduced values live in a scratch buffer that holds the furthest distance (the
//! history) and a chunk after it; when the chunk is full its end becomes the next history. The
//! last vectors of the input, as many as the furthest distance spans, collect what the reduced ones
//! push onto them and are left for the caller, with the bytes after the last whole vector, to
//! finish from a zero state.
//!
//! Most offsets are those of [`crate::arch::sparse`]. A generator that module does not reduce has
//! its multiple in the table at the end of this file: the CRC-5, CRC-8 and CRC-31 generators, whose
//! multiples [`crate::generate::sparse_multiple`] finds, and the four CRC-64 generators that have
//! none that short, which take one of eight terms and a degree of 1403 to 2877 from
//! [`crate::generate::sparse_multiple_wide`]. A far distance costs a vector no more than a near
//! one, so a multiple of high degree only raises the shortest input worth reducing.
//!
//! The table gives each multiple the scales it runs at and the length each runs from. What one
//! reduction leaves can be long enough for another of the same generator, at a smaller scale, and
//! then that runs on it before the caller finishes the rest. Only WebAssembly with `simd128`
//! dispatches here. The tests run every reduction on every target, on pairs of 64-bit words where
//! there is no `simd128`.

#![cfg_attr(
    not(all(target_family = "wasm", target_feature = "simd128")),
    allow(dead_code)
)]

use crate::arch::sparse;
use core::mem::MaybeUninit;

/// The 16-byte vector the reduction works in.
#[cfg(all(target_arch = "wasm32", target_feature = "simd128", not(miri)))]
mod vector {
    use core::arch::wasm32::{v128, v128_load, v128_store, v128_xor};

    #[derive(Clone, Copy)]
    pub(super) struct Vector(v128);

    impl Vector {
        /// # Safety
        ///
        /// The 16 bytes at `from` must be readable and initialized.
        #[inline(always)]
        pub(super) unsafe fn load(from: *const u8) -> Self {
            // SAFETY: the caller's; `v128_load` takes any alignment.
            Self(unsafe { v128_load(from.cast()) })
        }

        /// # Safety
        ///
        /// The 16 bytes at `to` must be writable.
        #[inline(always)]
        pub(super) unsafe fn store(self, to: *mut u8) {
            // SAFETY: the caller's; `v128_store` takes any alignment.
            unsafe { v128_store(to.cast(), self.0) }
        }

        #[inline(always)]
        pub(super) fn xor(self, other: Self) -> Self {
            Self(v128_xor(self.0, other.0))
        }
    }
}

/// The 16-byte vector the reduction works in, as two 64-bit words. Their byte order does not
/// matter: they are only XORed.
#[cfg(not(all(target_arch = "wasm32", target_feature = "simd128", not(miri))))]
mod vector {
    #[derive(Clone, Copy)]
    pub(super) struct Vector([u64; 2]);

    impl Vector {
        /// # Safety
        ///
        /// The 16 bytes at `from` must be readable and initialized.
        #[inline(always)]
        pub(super) unsafe fn load(from: *const u8) -> Self {
            // SAFETY: the caller's; the read is unaligned and any bytes are valid words.
            Self(unsafe { from.cast::<[u64; 2]>().read_unaligned() })
        }

        /// # Safety
        ///
        /// The 16 bytes at `to` must be writable.
        #[inline(always)]
        pub(super) unsafe fn store(self, to: *mut u8) {
            // SAFETY: the caller's; the write is unaligned.
            unsafe { to.cast::<[u64; 2]>().write_unaligned(self.0) }
        }

        #[inline(always)]
        pub(super) fn xor(self, other: Self) -> Self {
            Self([self.0[0] ^ other.0[0], self.0[1] ^ other.0[1]])
        }
    }
}

use vector::Vector;

/// Where a reduction leaves its tail. Only the bytes it reports are initialized.
pub(crate) type TailBuffer = MaybeUninit<[u8; TAIL_MAX]>;

/// Reduces all but the last vectors of the input onto them, writing those vectors and the bytes
/// after them to the start of the tail buffer and returning their length, at most `TAIL_MAX`. The
/// arguments are the state, the CRC width, whether the CRC is reflected, the input and the tail
/// buffer. The input must be at least 16 bytes longer than the furthest distance rounded up to a
/// whole vector; the function panics on a shorter one.
pub(crate) type Reduce = fn(u64, u8, bool, &[u8], &mut TailBuffer) -> usize;

/// A reduction at one scale, and the shortest input to run it on.
#[derive(Clone, Copy)]
pub(crate) struct Wide {
    reduce: Reduce,
    min_len: usize,
    /// The bytes of whole vectors it leaves.
    keep: usize,
    /// The scale, for the tests.
    #[cfg(test)]
    scale: usize,
}

/// One sparse multiple of a generator and the tiers that run it.
struct List {
    tiers: &'static [Wide],
    #[cfg(test)]
    offsets: &'static [u32],
    /// The reduction at scales 1, 2 and 4, whether or not a tier uses it.
    #[cfg(test)]
    at: [Reduce; 3],
}

/// The most tiers a generator has, over all its multiples.
const MAX_TIERS: usize = 4;

/// The reductions of one generator, shortest input first.
#[derive(Clone, Copy)]
pub(crate) struct Tiers {
    tiers: [Option<Wide>; MAX_TIERS],
}

/// The two buffers the tiers of one update leave their tails in, by turns.
pub(crate) struct Tail([TailBuffer; 2]);

impl Tail {
    #[inline(always)]
    pub(crate) const fn new() -> Self {
        Self([MaybeUninit::uninit(); 2])
    }
}

impl Tiers {
    pub(crate) const NONE: Self = Self {
        tiers: [None; MAX_TIERS],
    };

    const fn new(lists: &[List]) -> Self {
        let mut tiers = [None; MAX_TIERS];
        let (mut count, mut last) = (0, 0);
        let mut i = 0;
        while i < lists.len() {
            let mut j = 0;
            while j < lists[i].tiers.len() {
                let tier = lists[i].tiers[j];
                assert!(count < MAX_TIERS, "a generator has at most four tiers");
                assert!(tier.min_len > last, "tiers are listed shortest input first");
                // What a tier leaves is shorter than any input it takes, so a chain of tiers ends.
                assert!(tier.min_len >= tier.keep + 16);
                last = tier.min_len;
                tiers[count] = Some(tier);
                count += 1;
                j += 1;
            }
            i += 1;
        }
        assert!(count > 0, "a generator in the table has a tier");
        Self { tiers }
    }

    /// The shortest input any tier takes.
    const fn min_len(self) -> usize {
        match self.tiers[0] {
            Some(tier) => tier.min_len,
            None => usize::MAX,
        }
    }

    /// The reduction to run on an input of `len` bytes, if any: the last tier that takes it.
    #[inline(always)]
    pub(crate) const fn select(self, len: usize) -> Option<Wide> {
        let mut i = MAX_TIERS;
        while i > 0 {
            i -= 1;
            if let Some(tier) = self.tiers[i] {
                if len >= tier.min_len {
                    return Some(tier);
                }
            }
        }
        None
    }

    /// Runs the tier for the input, then a tier on what that left for as long as one takes it, and
    /// returns what the last one left, to finish from a zero state. `None`, with nothing done,
    /// when no tier takes the input.
    #[inline(always)]
    pub(crate) fn reduce<'a>(
        self,
        state: u64,
        width: u8,
        reflected: bool,
        bytes: &[u8],
        tail: &'a mut Tail,
    ) -> Option<&'a [u8]> {
        let first = self.select(bytes.len())?;
        let [mut filled, mut spare] = tail.0.each_mut();
        let mut len = (first.reduce)(state, width, reflected, bytes, filled);
        loop {
            assert!(len <= TAIL_MAX);
            // SAFETY: every `Reduce` is one of this module's reductions, which initialize the bytes
            // they report, and `len` is inside the buffer. The slice is last used before `filled`
            // is written again: it is either returned, or read by the next reduction, which writes
            // to the other buffer.
            let left = unsafe { core::slice::from_raw_parts(filled.as_ptr().cast::<u8>(), len) };
            // A tier leaves less than its own shortest input, so each turn is shorter and this ends.
            let Some(next) = self.select(len) else {
                return Some(left);
            };
            len = (next.reduce)(0, width, reflected, left, spare);
            core::mem::swap(&mut filled, &mut spare);
        }
    }
}

/// The offsets as byte distances at a scale.
const fn distances<const K: usize>(offsets: &[u32], scale: usize) -> [usize; K] {
    assert!(offsets.len() == K && K > 0);
    assert!(scale == 1 || scale == 2 || scale == 4);
    let mut out = [0; K];
    let mut i = 0;
    while i < K {
        // so a distance is at least 64 bytes and no vector depends on itself
        assert!(offsets[i] >= 64);
        out[i] = offsets[i] as usize * scale;
        i += 1;
    }
    out
}

/// The furthest distance at a scale, rounded up to whole vectors: the bytes of reduced values kept
/// as history, and the bytes of whole vectors left in the tail.
const fn keep(offsets: &[u32], scale: usize) -> usize {
    let mut furthest = 0;
    let mut i = 0;
    while i < offsets.len() {
        let distance = offsets[i] as usize * scale;
        if distance > furthest {
            furthest = distance;
        }
        i += 1;
    }
    furthest.next_multiple_of(16)
}

/// The bytes reduced between two moves of the history, at least four times what a move copies.
const fn chunk(keep: usize) -> usize {
    if 4 * keep > 4096 {
        4 * keep
    } else {
        4096
    }
}

/// `vector` XORed with the reduced values at every distance before it. `window` is where the
/// `KEEP` bytes of reduced values before the vector start.
///
/// # Safety
///
/// Every distance must be from 16 to `KEEP`, and the `KEEP` bytes at `window` readable and
/// initialized.
#[inline(always)]
unsafe fn gather<const K: usize, const KEEP: usize>(
    vector: &[u8; 16],
    window: *const u8,
    distances: &[usize; K],
) -> Vector {
    // SAFETY: a reference to 16 bytes.
    let mut reduced = unsafe { Vector::load(vector.as_ptr()) };
    for &distance in distances {
        debug_assert!((16..=KEEP).contains(&distance));
        // SAFETY: with the distance from 16 to KEEP, the 16 bytes at KEEP - distance are inside the
        // KEEP bytes at `window`.
        reduced = reduced.xor(unsafe { Vector::load(window.add(KEEP - distance)) });
    }
    reduced
}

/// The reduction itself, inlined into one out-of-line function per generator and scale so the
/// distances fold into constant address offsets. `KEEP` is [`keep`] of the offsets and `LEN` the
/// scratch buffer's length, `KEEP` plus the chunk.
///
/// # Safety
///
/// Every distance must be from 16 to `KEEP`.
#[inline(always)]
unsafe fn reduce<const K: usize, const KEEP: usize, const LEN: usize>(
    distances: [usize; K],
    state: u64,
    width: u8,
    reflected: bool,
    bytes: &[u8],
    tail: &mut TailBuffer,
) -> usize {
    const {
        assert!(KEEP >= 16 && KEEP.is_multiple_of(16) && LEN.is_multiple_of(16));
        assert!(LEN >= 5 * KEEP && KEEP + 15 <= TAIL_MAX);
    }

    let (vectors, partial) = bytes.as_chunks::<16>();
    debug_assert!(vectors.len() > KEEP / 16);
    let (reduced, pending) = vectors.split_at(vectors.len() - KEEP / 16);

    // The state goes onto the first bytes of the message.
    let mut first = [0u8; 16];
    first[..8].copy_from_slice(&if reflected {
        state.to_le_bytes()
    } else {
        (state << (64 - width as u32)).to_be_bytes()
    });

    // Bytes 0..filled of the scratch buffer are initialized throughout: KEEP bytes of history,
    // which starts as zeros, then the reduced values of this chunk.
    let mut scratch = MaybeUninit::<[u8; LEN]>::uninit();
    let scratch = scratch.as_mut_ptr().cast::<u8>();
    // Nothing precedes the first vector, so its reduced value is itself with the state.
    let (head, mut rest) = (&reduced[0], &reduced[1..]);
    // SAFETY: KEEP + 16 <= LEN, so both writes are inside the scratch buffer; the loads are of
    // 16-byte arrays.
    unsafe {
        scratch.write_bytes(0, KEEP);
        Vector::load(head.as_ptr())
            .xor(Vector::load(first.as_ptr()))
            .store(scratch.add(KEEP));
    }
    let mut filled = KEEP + 16;

    loop {
        let (block, next) = rest.split_at(rest.len().min((LEN - filled) / 16));
        for vector in block {
            debug_assert!(filled >= KEEP && filled + 16 <= LEN);
            // SAFETY: `block` has at most (LEN - filled) / 16 vectors and each adds 16 to `filled`,
            // so filled + 16 <= LEN here and the store is inside the scratch buffer. filled >= KEEP,
            // so the KEEP bytes before `filled` are inside it too, and initialized. The caller
            // vouches for the distances.
            unsafe {
                let window = scratch.add(filled - KEEP);
                gather::<K, KEEP>(vector, window, &distances).store(window.add(KEEP));
            }
            filled += 16;
        }
        debug_assert!((KEEP..=LEN).contains(&filled));
        // SAFETY: KEEP <= filled <= LEN, so the last KEEP initialized bytes and the first KEEP bytes
        // are both inside the scratch buffer; `copy` allows them to overlap.
        unsafe { scratch.copy_from(scratch.add(filled - KEEP), KEEP) };
        filled = KEEP;
        rest = next;
        if rest.is_empty() {
            break;
        }
    }

    // The pending vectors collect only from reduced ones: zeros stand after the history.
    // SAFETY: 2 * KEEP <= LEN.
    unsafe { scratch.add(KEEP).write_bytes(0, KEEP) };
    let out = tail.as_mut_ptr().cast::<u8>();
    debug_assert!(pending.len() == KEEP / 16);
    for (i, vector) in pending.iter().enumerate() {
        // SAFETY: `pending` has KEEP / 16 vectors, so i * 16 + KEEP < 2 * KEEP and the window is
        // inside the initialized 2 * KEEP bytes. The caller vouches for the distances. The store
        // ends at most KEEP bytes into the tail buffer, which holds KEEP + 15.
        unsafe {
            gather::<K, KEEP>(vector, scratch.add(i * 16), &distances).store(out.add(i * 16));
        }
    }
    // SAFETY: fewer than 16 bytes after the first KEEP, in a buffer of at least KEEP + 15; the
    // input and the tail buffer are different objects.
    unsafe {
        out.add(KEEP)
            .copy_from_nonoverlapping(partial.as_ptr(), partial.len())
    };
    KEEP + partial.len()
}

/// The out-of-line reduction at one scale of the multiple whose block this expands in.
macro_rules! reduction {
    ($name:ident, $scale:literal) => {
        #[inline(never)]
        fn $name(
            state: u64,
            width: u8,
            reflected: bool,
            bytes: &[u8],
            tail: &mut TailBuffer,
        ) -> usize {
            const K: usize = OFFSETS.len();
            const DISTANCES: [usize; K] = distances(OFFSETS, $scale);
            const KEEP: usize = keep(OFFSETS, $scale);
            const LEN: usize = KEEP + chunk(KEEP);
            // SAFETY: `distances` asserts that each distance is at least 64, and `keep` is the
            // furthest of them or more.
            unsafe { reduce::<K, KEEP, LEN>(DISTANCES, state, width, reflected, bytes, tail) }
        }
    };
}

/// The offsets of a line of the table: `sparse`'s, or the line's own.
macro_rules! list_offsets {
    (sparse, $width:literal, $poly:literal) => {
        sparse::offsets($width, $poly)
    };
    ([$($d:literal),+], $width:literal, $poly:literal) => {
        &[$($d),+]
    };
}

macro_rules! tiers {
    ($($(#[$meta:meta])* $width:literal, $poly:literal => $name:ident {
        $($source:tt: [$(($scale:literal, $min_len:expr)),+]),+
    })+) => {
        $(
            $(#[$meta])*
            mod $name {
                use super::*;

                pub(super) const LISTS: &[List] = &[$({
                    const OFFSETS: &[u32] = list_offsets!($source, $width, $poly);

                    reduction!(x1, 1);
                    reduction!(x2, 2);
                    reduction!(x4, 4);

                    const fn at_scale(scale: usize) -> Reduce {
                        match scale {
                            1 => x1,
                            2 => x2,
                            4 => x4,
                            _ => panic!("the scale is 1, 2 or 4"),
                        }
                    }

                    const TIERS: &[Wide] = &[$(Wide {
                        reduce: at_scale($scale),
                        min_len: $min_len,
                        keep: keep(OFFSETS, $scale),
                        #[cfg(test)]
                        scale: $scale,
                    }),+];

                    List {
                        tiers: TIERS,
                        #[cfg(test)]
                        offsets: OFFSETS,
                        #[cfg(test)]
                        at: [x1, x2, x4],
                    }
                }),+];
                pub(super) const TIERS: Tiers = Tiers::new(LISTS);
            }
        )+

        /// The reductions of a generator, the same in both bit orders. Built-in algorithms take
        /// them as a constant.
        pub(crate) const fn dispatch(width: u8, poly: u64) -> Tiers {
            match (width, poly) {
                $($(#[$meta])* ($width, $poly) => $name::TIERS,)+
                _ => Tiers::NONE,
            }
        }

        /// The shortest input any generator reduces, checked before looking its tiers up.
        pub(crate) const MIN_LEN: usize = {
            let mut min = usize::MAX;
            $(
                $(#[$meta])*
                {
                    if $name::TIERS.min_len() < min {
                        min = $name::TIERS.min_len();
                    }
                }
            )+
            min
        };

        /// The longest tail of any tier in the table. From the offsets alone: the type of a
        /// reduction depends on this.
        const TABLE_TAIL_MAX: usize = {
            let mut max = 0;
            $(
                $(#[$meta])*
                {
                    $($(
                        if keep(list_offsets!($source, $width, $poly), $scale) + 15 > max {
                            max = keep(list_offsets!($source, $width, $poly), $scale) + 15;
                        }
                    )+)+
                }
            )+
            max
        };

        /// The longest tail at the largest scale, which the tests force on every multiple.
        #[cfg(test)]
        const FORCED_TAIL_MAX: usize = {
            let mut max = 0;
            $(
                $(#[$meta])*
                {
                    $(
                        if keep(list_offsets!($source, $width, $poly), 4) + 15 > max {
                            max = keep(list_offsets!($source, $width, $poly), 4) + 15;
                        }
                    )+
                }
            )+
            max
        };

        /// Every generator in the table with its multiples, for the tests.
        #[cfg(test)]
        const GENERATORS: &[(u8, u64, &[List])] = &[$($(#[$meta])* ($width, $poly, $name::LISTS)),+];
    };
}

/// Bytes a tail buffer holds: the whole vectors the furthest distance spans, plus a partial one.
#[cfg(not(test))]
pub(crate) const TAIL_MAX: usize = TABLE_TAIL_MAX;

/// Bytes a tail buffer holds in the tests, which force the largest scale on every multiple.
#[cfg(test)]
pub(crate) const TAIL_MAX: usize = FORCED_TAIL_MAX;

// One generator each: its sparse multiples, and for each the tiers `(scale, min_len)` that run it
// at that scale (1, 2 or 4) on inputs of at least `min_len` bytes. `sparse` names the multiple
// `arch::sparse` lists for the generator; a list of offsets is a multiple used here alone. Over a
// generator's multiples the tiers are in order of `min_len`, and a longer input takes the last
// tier it reaches. What a tier leaves goes to a tier before it when that takes it.
// The narrow widths' generators are in the table only with the `narrow-widths` feature.
tiers! {
    #[cfg(feature = "narrow-widths")]
    5, 0x05 => crc5_05 { [93]: [(1, 512), (4, 4096)] }
    #[cfg(feature = "narrow-widths")]
    5, 0x09 => crc5_09 { [93]: [(1, 512), (4, 4096)] }
    #[cfg(feature = "narrow-widths")]
    5, 0x15 => crc5_15 { [75]: [(1, 512), (4, 4096)] }
    #[cfg(feature = "narrow-widths")]
    8, 0x07 => crc8_07 { [127]: [(1, 512), (4, 4096)] }
    #[cfg(feature = "narrow-widths")]
    8, 0x1d => crc8_1d { [255]: [(1, 512), (4, 4096)] }
    #[cfg(feature = "narrow-widths")]
    8, 0x2f => crc8_2f { [127]: [(1, 512), (4, 4096)] }
    #[cfg(feature = "narrow-widths")]
    8, 0x31 => crc8_31 { [127]: [(1, 512), (4, 4096)] }
    #[cfg(feature = "narrow-widths")]
    8, 0x39 => crc8_39 { [68]: [(1, 512), (4, 4096)] }
    #[cfg(feature = "narrow-widths")]
    8, 0x49 => crc8_49 { [105]: [(1, 512), (4, 4096)] }
    #[cfg(feature = "narrow-widths")]
    8, 0x9b => crc8_9b { [127]: [(1, 512), (4, 4096)] }
    #[cfg(feature = "narrow-widths")]
    8, 0xa7 => crc8_a7 { [127]: [(1, 512), (4, 4096)] }
    #[cfg(feature = "narrow-widths")]
    8, 0xd5 => crc8_d5 { [93]: [(1, 512), (4, 4096)] }
    16, 0x0589 => crc16_0589 { sparse: [(2, 8192)] }
    16, 0x080b => crc16_080b { sparse: [(2, 2048), (4, 16384)] }
    16, 0x1021 => crc16_1021 { sparse: [(2, 2048), (4, 16384)] }
    16, 0x1dcf => crc16_1dcf { sparse: [(2, 2048), (4, 16384)] }
    16, 0x3d65 => crc16_3d65 { sparse: [(2, 8192)] }
    16, 0x5935 => crc16_5935 { sparse: [(2, 8192)] }
    16, 0x6f63 => crc16_6f63 { sparse: [(2, 8192)] }
    16, 0x755b => crc16_755b { sparse: [(2, 2048), (4, 16384)] }
    16, 0x8005 => crc16_8005 { sparse: [(2, 2048), (4, 16384)] }
    16, 0x8bb7 => crc16_8bb7 { sparse: [(2, 2048), (4, 16384)] }
    16, 0xa097 => crc16_a097 { sparse: [(2, 2048), (4, 16384)] }
    16, 0xc867 => crc16_c867 { sparse: [(2, 2048), (4, 16384)] }
    #[cfg(feature = "narrow-widths")]
    31, 0x04c11db7 => crc31_04c11db7 { [78, 153, 241, 247, 258]: [(1, 1024), (2, 4096), (4, 16384)] }
    32, 0x000000af => crc32_000000af { sparse: [(2, 2048), (4, 16384)] }
    32, 0x04c11db7 => crc32_04c11db7 { sparse: [(2, 2048), (4, 65536)] }
    32, 0x1edc6f41 => crc32_1edc6f41 { sparse: [(2, 2048), (4, 16384)] }
    32, 0x741b8cd7 => crc32_741b8cd7 { sparse: [(2, 2048), (4, 16384)] }
    32, 0x8001801b => crc32_8001801b { sparse: [(2, 2048), (4, 16384)] }
    32, 0x814141ab => crc32_814141ab { sparse: [(2, 2048)] }
    32, 0xa833982b => crc32_a833982b { sparse: [(2, 2048)] }
    32, 0xf4acfb13 => crc32_f4acfb13 { sparse: [(2, 2048), (4, 16384)] }
    64, 0x000000000000001b => crc64_1b { sparse: [(2, 2048), (4, 65536)] }
    64, 0x259c84cba6426349 => crc64_259c84cba6426349 {
        [163, 621, 707, 861, 1020, 1059, 1423]: [(1, 3072), (2, 65536)]
    }
    64, 0x42f0e1eba9ea3693 => crc64_42f0e1eba9ea3693 {
        [117, 152, 241, 395, 894, 1250, 1403]: [(1, 3072), (2, 65536)]
    }
    64, 0xad93d23594c935a9 => crc64_ad93d23594c935a9 {
        [305, 375, 531, 1763, 2002, 2818, 2877]: [(1, 4096), (2, 65536)]
    }
    64, 0xad93d23594c93659 => crc64_ad93d23594c93659 {
        [231, 957, 1004, 1251, 1458, 1648, 1852]: [(1, 3072), (2, 65536)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arch::software;
    use crate::test::consts::TEST_ALL_CONFIGS;
    use crate::CrcParams;
    use rand::{rng, RngExt};

    /// The table path on every target: `software::update` in pieces too short for WebAssembly's
    /// reductions.
    fn tables(state: u64, data: &[u8], params: &CrcParams) -> u64 {
        data.chunks(sparse::MIN_LEN - 1)
            .fold(state, |state, piece| software::update(state, piece, params))
    }

    fn lists(width: u8, poly: u64) -> Option<&'static [List]> {
        GENERATORS
            .iter()
            .find(|g| (g.0, g.1) == (width, poly))
            .map(|g| g.2)
    }

    /// What a reduction leaves.
    fn left(reduce: Reduce, state: u64, params: &CrcParams, input: &[u8]) -> Vec<u8> {
        let mut tail = TailBuffer::uninit();
        let len = reduce(state, params.width, params.refin, input, &mut tail);
        assert!(len <= TAIL_MAX);
        // SAFETY: a reduction initializes the bytes it reports.
        unsafe { core::slice::from_raw_parts(tail.as_ptr().cast::<u8>(), len) }.to_vec()
    }

    /// Every multiple's reduction at every scale, forced on whatever the target, against the
    /// table path over every algorithm of the catalogue whose generator is in the table, both bit
    /// orders, lengths around the history, the vector and the chunk, unaligned starts and a
    /// carried state.
    #[test]
    fn test_reductions_match_software() {
        const CARRY: usize = 1 << 17;
        let mut data = vec![0u8; CARRY + 64];
        rng().fill(&mut data[..]);

        let mut covered = vec![0; GENERATORS.len()];
        // Miri takes each generator once in each bit order it has: the reduction is the same code
        // for every algorithm of a generator, and Miri runs it thousands of times slower.
        let mut orders = vec![[false; 2]; GENERATORS.len()];
        for config in TEST_ALL_CONFIGS {
            let params = config.get_params();
            let Some(generator) = GENERATORS
                .iter()
                .position(|g| (g.0, g.1) == (params.width, params.poly))
            else {
                continue;
            };
            if cfg!(miri) && core::mem::replace(&mut orders[generator][params.refin as usize], true)
            {
                continue;
            }
            let init = config.get_init_algorithm();
            let carried = tables(init, &data[CARRY..CARRY + 7], params);

            for list in GENERATORS[generator].2 {
                for (scale, reduce) in [1, 2, 4].into_iter().zip(list.at) {
                    let keep = keep(list.offsets, scale);
                    // Miri takes the long histories at the first scale only: the code is the same.
                    if cfg!(miri) && keep > 2048 {
                        continue;
                    }
                    let chunk = chunk(keep);
                    let least = keep + 16;
                    let mut lengths = vec![least, least + 1, least + 15, least + 16, least + 17];
                    if cfg!(miri) {
                        lengths = vec![least, least + 17];
                        // crossing a chunk is the same code for every generator
                        if generator == 0 && covered[0] == 0 {
                            lengths.push(chunk + keep + 17);
                        }
                    } else {
                        for chunks in [1, 2] {
                            let end = chunks * chunk + keep;
                            lengths.extend([end - 1, end, end + 1, end + 16, end + 17]);
                        }
                        lengths.extend([least + 5000, least + 10000]);
                    }
                    let (starts, states) = if cfg!(miri) {
                        (&[1usize][..], &[carried][..])
                    } else {
                        (&[0usize, 1, 7][..], &[init, carried][..])
                    };

                    lengths.sort_unstable();

                    for &start in starts {
                        for &state in states {
                            // the expected value, carried on from one length to the next
                            let (mut expected, mut done) = (state, 0);
                            for &len in &lengths {
                                let input = &data[start..start + len];
                                expected = tables(expected, &input[done..], params);
                                done = len;
                                let tail = left(reduce, state, params, input);
                                assert_eq!(tail.len(), keep + len % 16);
                                assert_eq!(
                                    tables(0, &tail, params),
                                    expected,
                                    "{} {:?} scale {} start {} len {} state {:#x}",
                                    config.get_name(),
                                    list.offsets,
                                    scale,
                                    start,
                                    len,
                                    state
                                );
                            }
                        }
                    }
                }
            }
            covered[generator] += 1;
        }
        for (count, (width, poly, _)) in covered.iter().zip(GENERATORS) {
            assert!(*count > 0, "no algorithm covers {width} {poly:#x}");
        }
    }

    /// The software path around each tier's threshold and on an input long enough for every tier,
    /// through the built-in calculators and through custom parameters in both bit orders, against
    /// the table path. With `simd128` this is where the reductions are dispatched to, one on what
    /// another left included.
    #[test]
    #[cfg_attr(miri, ignore)]
    fn test_dispatched_updates_match_software() {
        const LONGEST: usize = 1 << 17;
        let mut data = vec![0u8; LONGEST];
        rng().fill(&mut data[..]);
        let lengths = |width, poly| {
            let mut lengths = dispatch(width, poly)
                .tiers
                .into_iter()
                .flatten()
                .flat_map(|tier| [tier.min_len - 1, tier.min_len, tier.min_len + 17])
                .collect::<Vec<_>>();
            if !lengths.is_empty() {
                lengths.extend([LONGEST - 3, LONGEST]);
            }
            assert!(lengths.iter().all(|&len| len <= LONGEST));
            lengths
        };

        for config in TEST_ALL_CONFIGS {
            let params = config.get_params();
            let state = config.get_init_algorithm();
            let (_, calculator) = software::calc::ALL
                .iter()
                .find(|(algorithm, _)| *algorithm == config.get_algorithm())
                .expect("a calculator per algorithm");
            for len in lengths(params.width, params.poly) {
                let input = &data[..len];
                let expected = tables(state, input, params);
                let name = config.get_name();
                assert_eq!(calculator(state, input, params), expected, "{name} {len}");
                assert_eq!(
                    software::update(state, input, params),
                    expected,
                    "{name} {len}"
                );
            }
        }
        for &(width, poly, _) in GENERATORS {
            for refin in [false, true] {
                let params = CrcParams::new("custom", width, poly, 0, refin, 0, 0);
                let state = 0x5a & (u64::MAX >> (64 - width));
                for len in lengths(width, poly) {
                    let input = &data[..len];
                    assert_eq!(
                        software::update(state, input, &params),
                        tables(state, input, &params),
                        "{width} {poly:#x} {refin} {len}"
                    );
                }
            }
        }
    }

    /// The tiers one after another on what each leaves, on every target, against the table path.
    #[test]
    #[cfg_attr(miri, ignore)]
    fn test_tiers_chain() {
        let mut data = vec![0u8; (1 << 17) + 5];
        rng().fill(&mut data[..]);
        for config in TEST_ALL_CONFIGS {
            let params = config.get_params();
            let tiers = dispatch(params.width, params.poly);
            let state = config.get_init_algorithm();
            let mut tail = Tail::new();
            assert!(tiers
                .reduce(state, params.width, params.refin, &data[..7], &mut tail)
                .is_none());
            if tiers.tiers[0].is_none() {
                continue;
            }
            let left = tiers
                .reduce(state, params.width, params.refin, &data, &mut tail)
                .expect("the longest input reaches a tier");
            assert!(tiers.select(left.len()).is_none());
            assert_eq!(
                tables(0, left, params),
                tables(state, &data, params),
                "{}",
                config.get_name()
            );
        }
    }

    /// Every generator `sparse` lists and every algorithm of the catalogue is in the table, the
    /// tiers of each are in order, each is selected from its own shortest input, and the constants
    /// derived from the table cover them.
    #[test]
    fn test_tiers_are_consistent() {
        for &(width, poly) in sparse::GENERATORS {
            assert!(
                lists(width, poly).is_some(),
                "{width} {poly:#x} has no tier"
            );
        }
        for config in TEST_ALL_CONFIGS {
            let params = config.get_params();
            assert!(
                lists(params.width, params.poly).is_some(),
                "{} has no tier",
                config.get_name()
            );
        }
        let mut min = usize::MAX;
        for &(width, poly, lists) in GENERATORS {
            let tiers = dispatch(width, poly);
            let listed: Vec<(usize, Wide)> = lists
                .iter()
                .flat_map(|list| {
                    list.tiers
                        .iter()
                        .map(|tier| (keep(list.offsets, tier.scale), *tier))
                })
                .collect();
            assert_eq!(listed.len(), tiers.tiers.iter().flatten().count());
            assert!(tiers.select(listed[0].1.min_len - 1).is_none());
            for (i, &(keep, tier)) in listed.iter().enumerate() {
                assert_eq!(tier.keep, keep);
                assert!(tier.min_len >= keep + 16);
                assert!(keep + 15 <= TABLE_TAIL_MAX);
                min = min.min(tier.min_len);
                let selected = |len| tiers.select(len).map(|t| (t.scale, t.min_len, t.keep));
                let this = Some((tier.scale, tier.min_len, tier.keep));
                assert_eq!(selected(tier.min_len), this);
                match listed.get(i + 1) {
                    Some((_, next)) => {
                        assert!(tier.min_len < next.min_len);
                        assert_eq!(selected(next.min_len - 1), this);
                    }
                    None => assert_eq!(selected(usize::MAX), this),
                }
            }
        }
        assert_eq!(MIN_LEN, min);
        const { assert!(TABLE_TAIL_MAX <= TAIL_MAX) };
    }

    /// Every multiple in the table is one, and each short enough for the exhaustive search is the
    /// one that search returns.
    #[test]
    #[cfg_attr(
        miri,
        ignore = "polynomial arithmetic and a search, with no unsafe code"
    )]
    fn test_offsets_are_multiples() {
        for &(width, poly, lists) in GENERATORS {
            for list in lists {
                assert!(
                    crate::generate::is_sparse_multiple(width, poly, list.offsets),
                    "{width} {poly:#x} {:?}",
                    list.offsets
                );
                if list.offsets.len() <= 5 && list.offsets[list.offsets.len() - 1] <= 320 {
                    assert_eq!(
                        crate::generate::sparse_multiple(width, poly).as_deref(),
                        Some(list.offsets),
                        "{width} {poly:#x}"
                    );
                }
            }
        }
    }

    /// The multiples of the CRC-64 generators are the lowest-degree ones the four-list search
    /// finds within a bound and a number of rounds. Slow unless optimized:
    /// `cargo test --release --lib -- --ignored wide_search`.
    #[test]
    #[ignore = "slow without optimizations"]
    fn test_wide_search_finds_the_crc64_multiples() {
        // the generator, the bound on the degree, the low bits joined on, the rounds
        for (poly, below, low_bits, rounds) in [
            (0x259c84cba6426349, 2600, 21, 48),
            (0x42f0e1eba9ea3693, 2600, 21, 12),
            (0xad93d23594c935a9, 3400, 22, 40),
            (0xad93d23594c93659, 2600, 21, 12),
        ] {
            let lists = lists(64, poly).expect("the generator is in the table");
            assert_eq!(
                crate::generate::sparse_multiple_wide(64, poly, below, low_bits, rounds).as_deref(),
                Some(lists[0].offsets),
                "{poly:#x}"
            );
        }
    }
}
