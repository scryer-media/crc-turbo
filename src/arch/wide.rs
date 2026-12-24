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
//! The offsets are those of [`crate::arch::sparse`]; the scales, and the length each runs from, are
//! in the table at the end of this file. Only WebAssembly with `simd128` dispatches here. The tests
//! run every reduction on every target, on pairs of 64-bit words where there is no `simd128`.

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

/// Reduces all but the last vectors of the input onto them, writing those vectors and the bytes
/// after them into the tail buffer and returning their length. The arguments are the state, the
/// CRC width, whether the CRC is reflected, the input and the tail buffer. The input must be at
/// least 16 bytes longer than the furthest distance rounded up to a whole vector; the function
/// panics on a shorter one.
pub(crate) type Reduce = fn(u64, u8, bool, &[u8], &mut [u8; TAIL_MAX]) -> usize;

/// A reduction at one scale, and the shortest input to run it on.
#[derive(Clone, Copy)]
pub(crate) struct Wide {
    pub(crate) reduce: Reduce,
    pub(crate) min_len: usize,
    /// The scale, for the tests.
    #[cfg(test)]
    scale: usize,
}

/// The reductions of one generator: none, one, or two at different scales.
#[derive(Clone, Copy)]
pub(crate) struct Tiers {
    /// The reduction for the shorter inputs, or for all of them when it is the only one.
    short: Option<Wide>,
    /// The reduction for the longer inputs, where there are two.
    long: Option<Wide>,
}

impl Tiers {
    pub(crate) const NONE: Self = Self {
        short: None,
        long: None,
    };

    const fn new(list: &[Wide]) -> Self {
        match list {
            [short] => Self {
                short: Some(*short),
                long: None,
            },
            [short, long] => {
                assert!(
                    short.min_len < long.min_len,
                    "tiers are listed shortest input first"
                );
                Self {
                    short: Some(*short),
                    long: Some(*long),
                }
            }
            _ => panic!("a generator has one or two tiers"),
        }
    }

    /// The reduction to run on an input of `len` bytes, if any.
    #[inline(always)]
    pub(crate) const fn select(self, len: usize) -> Option<Wide> {
        match (self.long, self.short) {
            (Some(long), _) if len >= long.min_len => Some(long),
            (_, Some(short)) if len >= short.min_len => Some(short),
            _ => None,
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
    tail: &mut [u8; TAIL_MAX],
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
    let (out, _) = tail.as_chunks_mut::<16>();
    debug_assert!(pending.len() == KEEP / 16 && out.len() >= pending.len());
    for (i, (vector, out)) in pending.iter().zip(out).enumerate() {
        // SAFETY: `pending` has KEEP / 16 vectors, so i * 16 + KEEP < 2 * KEEP and the window is
        // inside the initialized 2 * KEEP bytes. The caller vouches for the distances. The store is
        // to a 16-byte array.
        unsafe {
            gather::<K, KEEP>(vector, scratch.add(i * 16), &distances).store(out.as_mut_ptr());
        }
    }
    let len = KEEP + partial.len();
    tail[KEEP..len].copy_from_slice(partial);
    len
}

/// The out-of-line reduction at one scale of the generator whose module this expands in.
macro_rules! reduction {
    ($name:ident, $scale:literal) => {
        #[inline(never)]
        fn $name(
            state: u64,
            width: u8,
            reflected: bool,
            bytes: &[u8],
            tail: &mut [u8; TAIL_MAX],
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

macro_rules! tiers {
    ($($width:literal, $poly:literal => $name:ident [$(($scale:literal, $min_len:expr)),+];)+) => {
        $(
            mod $name {
                use super::*;

                pub(super) const OFFSETS: &[u32] = sparse::offsets($width, $poly);

                reduction!(x1, 1);
                reduction!(x2, 2);
                reduction!(x4, 4);

                /// This generator's reduction at a scale.
                pub(super) const fn at_scale(scale: usize) -> Reduce {
                    match scale {
                        1 => x1,
                        2 => x2,
                        4 => x4,
                        _ => panic!("the scale is 1, 2 or 4"),
                    }
                }

                const LIST: &[Wide] = &[$({
                    assert!($min_len >= keep(OFFSETS, $scale) + 16);
                    Wide {
                        reduce: at_scale($scale),
                        min_len: $min_len,
                        #[cfg(test)]
                        scale: $scale,
                    }
                }),+];
                pub(super) const TIERS: Tiers = Tiers::new(LIST);
                /// The shortest input this generator reduces.
                pub(super) const MIN_LEN: usize = LIST[0].min_len;
            }
        )+

        /// The reductions of a generator, the same in both bit orders. Built-in algorithms take
        /// them as a constant.
        pub(crate) const fn dispatch(width: u8, poly: u64) -> Tiers {
            match (width, poly) {
                $(($width, $poly) => $name::TIERS,)+
                _ => Tiers::NONE,
            }
        }

        /// The shortest input any generator reduces, checked before looking its tiers up.
        pub(crate) const MIN_LEN: usize = {
            let mut min = usize::MAX;
            $(
                if $name::MIN_LEN < min {
                    min = $name::MIN_LEN;
                }
            )+
            min
        };

        /// The longest tail of any tier in the table.
        const TABLE_TAIL_MAX: usize = {
            let mut max = 0;
            $($(
                if keep($name::OFFSETS, $scale) + 15 > max {
                    max = keep($name::OFFSETS, $scale) + 15;
                }
            )+)+
            max
        };

        /// The longest tail at the largest scale, which the tests force on every generator.
        const FORCED_TAIL_MAX: usize = {
            let mut max = 0;
            $(
                if keep($name::OFFSETS, 4) + 15 > max {
                    max = keep($name::OFFSETS, 4) + 15;
                }
            )+
            max
        };

        /// A generator's offsets and its reduction at a scale, whether or not the table has that
        /// scale, for the tests.
        #[cfg(test)]
        fn forced(width: u8, poly: u64, scale: usize) -> Option<(&'static [u32], Reduce)> {
            match (width, poly) {
                $(($width, $poly) => Some(($name::OFFSETS, $name::at_scale(scale))),)+
                _ => None,
            }
        }
    };
}

/// Bytes the tail buffer can hold: the whole vectors the furthest distance spans, plus a partial
/// one.
pub(crate) const TAIL_MAX: usize = if cfg!(test) {
    FORCED_TAIL_MAX
} else {
    TABLE_TAIL_MAX
};

// The tiers of each generator, one line each: `(scale, min_len)` runs the reduction at that scale (1,
// 2 or 4) on inputs of at least `min_len` bytes. With two tiers the one for shorter inputs comes first
// and the second takes over from its own `min_len`. The offsets are `sparse`'s.
tiers! {
    16, 0x0589 => crc16_0589 [(2, 8192)];
    16, 0x080b => crc16_080b [(2, 2048), (4, 16384)];
    16, 0x1021 => crc16_1021 [(2, 2048), (4, 16384)];
    16, 0x1dcf => crc16_1dcf [(2, 2048), (4, 16384)];
    16, 0x3d65 => crc16_3d65 [(2, 8192)];
    16, 0x5935 => crc16_5935 [(2, 8192)];
    16, 0x6f63 => crc16_6f63 [(2, 8192)];
    16, 0x755b => crc16_755b [(2, 2048), (4, 16384)];
    16, 0x8005 => crc16_8005 [(2, 2048), (4, 16384)];
    16, 0x8bb7 => crc16_8bb7 [(2, 2048), (4, 16384)];
    16, 0xa097 => crc16_a097 [(2, 2048), (4, 16384)];
    16, 0xc867 => crc16_c867 [(2, 2048), (4, 16384)];
    32, 0x000000af => crc32_000000af [(2, 2048), (4, 16384)];
    32, 0x04c11db7 => crc32_04c11db7 [(2, 2048), (4, 65536)];
    32, 0x1edc6f41 => crc32_1edc6f41 [(2, 2048), (4, 16384)];
    32, 0x741b8cd7 => crc32_741b8cd7 [(2, 2048), (4, 16384)];
    32, 0x8001801b => crc32_8001801b [(2, 2048), (4, 16384)];
    32, 0x814141ab => crc32_814141ab [(2, 2048)];
    32, 0xa833982b => crc32_a833982b [(2, 2048)];
    32, 0xf4acfb13 => crc32_f4acfb13 [(2, 2048), (4, 16384)];
    64, 0x000000000000001b => crc64_1b [(2, 2048), (4, 65536)];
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

    /// Every generator's reduction at every scale, forced on whatever the target, against the
    /// table path over every algorithm of the catalogue with a sparse multiple, both bit orders,
    /// lengths around the history, the vector and the chunk, unaligned starts and a carried state.
    #[test]
    fn test_reductions_match_software() {
        let mut data = vec![0u8; 16384 + 64];
        rng().fill(&mut data[..]);

        let mut covered = vec![0; sparse::GENERATORS.len()];
        for config in TEST_ALL_CONFIGS {
            let params = config.get_params();
            let Some(generator) = sparse::GENERATORS
                .iter()
                .position(|&g| g == (params.width, params.poly))
            else {
                continue;
            };
            let init = config.get_init_algorithm();
            let carried = tables(init, &data[16384..16384 + 7], params);

            for scale in [1, 2, 4] {
                let (offsets, reduce) =
                    forced(params.width, params.poly, scale).expect("a reduction per generator");
                let keep = keep(offsets, scale);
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
                    lengths.extend([5000, 10000]);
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
                            let mut tail = [0u8; TAIL_MAX];
                            let tail_len =
                                reduce(state, params.width, params.refin, input, &mut tail);
                            assert_eq!(tail_len, keep + len % 16);
                            assert_eq!(
                                tables(0, &tail[..tail_len], params),
                                expected,
                                "{} scale {} start {} len {} state {:#x}",
                                config.get_name(),
                                scale,
                                start,
                                len,
                                state
                            );
                        }
                    }
                }
            }
            covered[generator] += 1;
        }
        for (count, (width, poly)) in covered.iter().zip(sparse::GENERATORS) {
            assert!(*count > 0, "no algorithm covers {width} {poly:#x}");
        }
    }

    /// The software path around each tier's threshold, through the built-in calculators and
    /// through custom parameters in both bit orders, against the table path. With `simd128` this is
    /// where the reductions are dispatched to.
    #[test]
    #[cfg_attr(miri, ignore)]
    fn test_dispatched_updates_match_software() {
        let mut data = vec![0u8; 1 << 17];
        rng().fill(&mut data[..]);
        let lengths = |width, poly| {
            let Tiers { short, long } = dispatch(width, poly);
            [short, long]
                .into_iter()
                .flatten()
                .flat_map(|tier| [tier.min_len - 1, tier.min_len, tier.min_len + 17])
                .filter(|&len| len <= 1 << 17)
                .collect::<Vec<_>>()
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
        for &(width, poly) in sparse::GENERATORS {
            for refin in [false, true] {
                let params = CrcParams::new("custom", width, poly, 0, refin, 0, 0);
                let state = 0x5a;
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

    /// Every generator with a sparse multiple has tiers, listed shortest input first, and the
    /// constants derived from the table cover them all.
    #[test]
    fn test_tiers_are_consistent() {
        let mut min = usize::MAX;
        for &(width, poly) in sparse::GENERATORS {
            let Tiers { short, long } = dispatch(width, poly);
            let short = short.unwrap_or_else(|| panic!("{width} {poly:#x} has no tier"));
            min = min.min(short.min_len);

            let (offsets, _) = forced(width, poly, 1).expect("a reduction per generator");
            for tier in [Some(short), long].into_iter().flatten() {
                let keep = keep(offsets, tier.scale);
                assert!(tier.min_len >= keep + 16);
                assert!(keep + 15 <= TABLE_TAIL_MAX);
            }

            let selected = |len| {
                dispatch(width, poly)
                    .select(len)
                    .map(|tier| (tier.scale, tier.min_len))
            };
            assert_eq!(selected(short.min_len - 1), None);
            assert_eq!(selected(short.min_len), Some((short.scale, short.min_len)));
            if let Some(long) = long {
                assert!(short.min_len < long.min_len);
                assert_eq!(
                    selected(long.min_len - 1),
                    Some((short.scale, short.min_len))
                );
            }
            let last = long.unwrap_or(short);
            assert_eq!(selected(usize::MAX), Some((last.scale, last.min_len)));
        }
        assert_eq!(MIN_LEN, min);
        const { assert!(TABLE_TAIL_MAX <= TAIL_MAX) };
    }
}
