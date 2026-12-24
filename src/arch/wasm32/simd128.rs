// Copyright 2025 Don MacAskill. Licensed under MIT or Apache-2.0 and Zlib.

//! `wasm32` `simd128` backend: nibble-table folding for CRCs up to 32 bits.
//!
//! WebAssembly SIMD128 has no carry-less multiply, so 64-byte blocks fold
//! through 16-entry tables looked up by `i8x16.swizzle`. The four byte planes
//! of a 64-byte block map to the next block through the CRC polynomial's
//! `x^n` residues; each input nibble picks one byte contribution from each
//! output plane's table. Wider CRCs and short inputs stay on the software
//! tables.
//!
//! The swizzle tables are derived at compile time from
//! `params.keys.fold_keys()[15]` (the `x^480 mod P` fold key already stored in
//! every width ≤ 32 parameter set), so `CrcParams` keeps its layout and
//! built-in algorithms store their tables as static data. Custom parameter
//! sets compute the same tables per call. The table layout and folding scheme
//! follow `crc-turbo-rs` (0BSD OR Apache-2.0, Hacer-Bark).

#![cfg(all(target_arch = "wasm32", target_feature = "simd128"))]

use crate::arch::software;
use crate::CrcParams;
use core::arch::wasm32::*;

/// One byte plane's 32 nibble tables.
type Plane = [[[u8; 16]; 2]; 4];

/// The 64-bit polynomial without its implicit `x^64` term, top-aligned.
const fn poly64(params: &CrcParams) -> u64 {
    params.poly << (64 - params.width)
}

#[inline(always)]
const fn zero_bit(reg: u64, p: u64, reflected: bool) -> u64 {
    if reflected {
        let poly = p.reverse_bits();
        (reg >> 1) ^ (0u64.wrapping_sub(reg & 1) & poly)
    } else {
        (reg << 1) ^ (0u64.wrapping_sub(reg >> 63) & p)
    }
}

/// Swizzle tables for `params`, derived from the existing `x^480` fold key.
const fn make_planes<const PLANES: usize>(params: &CrcParams) -> [Plane; PLANES] {
    let reflected = params.refin;
    let p = poly64(params);
    let base = params.keys.fold_keys()[15];

    // Recover the 32 residues whose nibble contributions form the tables.
    let mut regs = [[0u64; 8]; 4];
    let mut reg = base;
    let mut step = 1u32;
    while step <= 64 {
        reg = zero_bit(reg, p, reflected);
        if reflected {
            if step >= 33 {
                let t = (step - 33) as usize;
                regs[3 - t / 8][7 - t % 8] = reg;
            }
        } else if step >= 32 && step <= 63 {
            let t = (step - 32) as usize;
            regs[3 - t / 8][t % 8] = reg;
        }
        step += 1;
    }

    let mut planes = [[[[0u8; 16]; 2]; 4]; PLANES];
    let mut i = 0;
    while i < 4 {
        let mut h = 0;
        while h < 2 {
            let mut j = 0;
            while j < PLANES {
                let mut words = [0u8; 4];
                let mut k = 0;
                while k < 4 {
                    let word = regs[i][h * 4 + k];
                    words[k] = if reflected {
                        (word >> (8 * j)) as u8
                    } else {
                        (word >> (56 - 8 * j)) as u8
                    };
                    k += 1;
                }
                let table = &mut planes[j][i][h];
                let mut n = 1usize;
                while n < 16 {
                    let bit = n.trailing_zeros() as usize;
                    table[n] = table[n & (n - 1)] ^ words[bit];
                    n += 1;
                }
                j += 1;
            }
            h += 1;
        }
        i += 1;
    }
    planes
}

macro_rules! builtin_planes {
    ($name:ident, $planes:expr, $($alg:ident => $param:path),* $(,)?) => {
        /// Precomputed swizzle tables for a built-in parameter set.
        fn $name(algorithm: crate::CrcAlgorithm) -> Option<&'static [Plane]> {
            match algorithm {
                $(
                    crate::CrcAlgorithm::$alg => {
                        static TABLES: [Plane; $planes] = make_planes::<$planes>(&$param);
                        Some(&TABLES)
                    }
                )*
                _ => None,
            }
        }
    };
}

builtin_planes!(
    builtin_planes1,
    1,
        Crc5Usb => crate::CRC5_USB,
        Crc5EpcC1G2 => crate::CRC5_EPC_C1G2,
        Crc5G704 => crate::CRC5_G_704,
        Crc8Smbus => crate::CRC8_SMBUS,
        Crc8I4321 => crate::CRC8_I_432_1,
        Crc8Rohc => crate::CRC8_ROHC,
        Crc8GsmA => crate::CRC8_GSM_A,
        Crc8MifareMad => crate::CRC8_MIFARE_MAD,
        Crc8ICode => crate::CRC8_I_CODE,
        Crc8Hitag => crate::CRC8_HITAG,
        Crc8SaeJ1850 => crate::CRC8_SAE_J1850,
        Crc8Tech3250 => crate::CRC8_TECH_3250,
        Crc8Opensafety => crate::CRC8_OPENSAFETY,
        Crc8Autosar => crate::CRC8_AUTOSAR,
        Crc8MaximDow => crate::CRC8_MAXIM_DOW,
        Crc8Nrsc5 => crate::CRC8_NRSC_5,
        Crc8Darc => crate::CRC8_DARC,
        Crc8GsmB => crate::CRC8_GSM_B,
        Crc8Lte => crate::CRC8_LTE,
        Crc8Wcdma => crate::CRC8_WCDMA,
        Crc8Cdma2000 => crate::CRC8_CDMA2000,
        Crc8Bluetooth => crate::CRC8_BLUETOOTH,
        Crc8DvbS2 => crate::CRC8_DVB_S2,
);

builtin_planes!(
    builtin_planes2,
    2,
        Crc16Arc => crate::CRC16_ARC,
        Crc16Cdma2000 => crate::CRC16_CDMA2000,
        Crc16Cms => crate::CRC16_CMS,
        Crc16Dds110 => crate::CRC16_DDS_110,
        Crc16DectR => crate::CRC16_DECT_R,
        Crc16DectX => crate::CRC16_DECT_X,
        Crc16Dnp => crate::CRC16_DNP,
        Crc16En13757 => crate::CRC16_EN_13757,
        Crc16Genibus => crate::CRC16_GENIBUS,
        Crc16Gsm => crate::CRC16_GSM,
        Crc16Ibm3740 => crate::CRC16_IBM_3740,
        Crc16IbmSdlc => crate::CRC16_IBM_SDLC,
        Crc16IsoIec144433A => crate::CRC16_ISO_IEC_14443_3_A,
        Crc16Kermit => crate::CRC16_KERMIT,
        Crc16Lj1200 => crate::CRC16_LJ1200,
        Crc16M17 => crate::CRC16_M17,
        Crc16MaximDow => crate::CRC16_MAXIM_DOW,
        Crc16Mcrf4xx => crate::CRC16_MCRF4XX,
        Crc16Modbus => crate::CRC16_MODBUS,
        Crc16Nrsc5 => crate::CRC16_NRSC_5,
        Crc16OpensafetyA => crate::CRC16_OPENSAFETY_A,
        Crc16OpensafetyB => crate::CRC16_OPENSAFETY_B,
        Crc16Profibus => crate::CRC16_PROFIBUS,
        Crc16Riello => crate::CRC16_RIELLO,
        Crc16SpiFujitsu => crate::CRC16_SPI_FUJITSU,
        Crc16T10Dif => crate::CRC16_T10_DIF,
        Crc16Teledisk => crate::CRC16_TELEDISK,
        Crc16Tms37157 => crate::CRC16_TMS37157,
        Crc16Umts => crate::CRC16_UMTS,
        Crc16Usb => crate::CRC16_USB,
        Crc16Xmodem => crate::CRC16_XMODEM,
);

builtin_planes!(
    builtin_planes4,
    4,
        Crc31Philips => crate::CRC31_PHILIPS,
        Crc32Aixm => crate::CRC32_AIXM,
        Crc32Autosar => crate::CRC32_AUTOSAR,
        Crc32Base91D => crate::CRC32_BASE91_D,
        Crc32Bzip2 => crate::CRC32_BZIP2,
        Crc32CdRomEdc => crate::CRC32_CD_ROM_EDC,
        Crc32Cksum => crate::CRC32_CKSUM,
        Crc32Iscsi => crate::CRC32_ISCSI,
        Crc32IsoHdlc => crate::CRC32_ISO_HDLC,
        Crc32Jamcrc => crate::CRC32_JAMCRC,
        Crc32Mef => crate::CRC32_MEF,
        Crc32Mpeg2 => crate::CRC32_MPEG_2,
        Crc32Xfer => crate::CRC32_XFER,
);

/// The register as the first eight bytes of a message, which it adds to.
const fn to_bytes(reg: u64, reflected: bool) -> [u8; 8] {
    if reflected {
        reg.to_le_bytes()
    } else {
        reg.to_be_bytes()
    }
}

/// Safe code has no `v128.load`; LLVM fuses the two lanes into one.
#[inline]
#[target_feature(enable = "simd128")]
fn load(b: &[u8; 16]) -> v128 {
    let ([lo, hi], _) = b.as_chunks::<8>() else {
        unreachable!()
    };
    u64x2(u64::from_le_bytes(*lo), u64::from_le_bytes(*hi))
}

#[inline]
#[target_feature(enable = "simd128")]
fn low_half(a: v128, b: v128) -> v128 {
    i8x16_shuffle::<0, 1, 2, 3, 4, 5, 6, 7, 16, 17, 18, 19, 20, 21, 22, 23>(a, b)
}

#[inline]
#[target_feature(enable = "simd128")]
fn high_half(a: v128, b: v128) -> v128 {
    i8x16_shuffle::<8, 9, 10, 11, 12, 13, 14, 15, 24, 25, 26, 27, 28, 29, 30, 31>(a, b)
}

/// 16 32-bit words to 4 byte planes, in 8 shuffles.
#[inline]
#[target_feature(enable = "simd128")]
fn transpose(v: [v128; 4]) -> [v128; 4] {
    let a = i8x16_shuffle::<0, 4, 8, 12, 16, 20, 24, 28, 1, 5, 9, 13, 17, 21, 25, 29>(v[0], v[1]);
    let b = i8x16_shuffle::<2, 6, 10, 14, 18, 22, 26, 30, 3, 7, 11, 15, 19, 23, 27, 31>(v[0], v[1]);
    let c = i8x16_shuffle::<0, 4, 8, 12, 16, 20, 24, 28, 1, 5, 9, 13, 17, 21, 25, 29>(v[2], v[3]);
    let d = i8x16_shuffle::<2, 6, 10, 14, 18, 22, 26, 30, 3, 7, 11, 15, 19, 23, 27, 31>(v[2], v[3]);
    [
        low_half(a, c),
        high_half(a, c),
        low_half(b, d),
        high_half(b, d),
    ]
}

/// 4 byte planes back to 16 32-bit words, in 8 shuffles.
#[inline]
#[target_feature(enable = "simd128")]
fn untranspose(p: [v128; 4]) -> [v128; 4] {
    let a = low_half(p[0], p[1]);
    let c = high_half(p[0], p[1]);
    let b = low_half(p[2], p[3]);
    let d = high_half(p[2], p[3]);
    [
        i8x16_shuffle::<0, 8, 16, 24, 1, 9, 17, 25, 2, 10, 18, 26, 3, 11, 19, 27>(a, b),
        i8x16_shuffle::<4, 12, 20, 28, 5, 13, 21, 29, 6, 14, 22, 30, 7, 15, 23, 31>(a, b),
        i8x16_shuffle::<0, 8, 16, 24, 1, 9, 17, 25, 2, 10, 18, 26, 3, 11, 19, 27>(c, d),
        i8x16_shuffle::<4, 12, 20, 28, 5, 13, 21, 29, 6, 14, 22, 30, 7, 15, 23, 31>(c, d),
    ]
}

/// `table` at each byte index `nibbles`, all below 16.
#[inline]
#[target_feature(enable = "simd128")]
fn lookup(table: v128, nibbles: v128) -> v128 {
    #[cfg(target_feature = "relaxed-simd")]
    {
        i8x16_relaxed_swizzle(table, nibbles)
    }
    #[cfg(not(target_feature = "relaxed-simd"))]
    {
        i8x16_swizzle(table, nibbles)
    }
}

/// The planes of `block`.
#[inline]
#[target_feature(enable = "simd128")]
fn load_planes(block: &[u8; 64]) -> [v128; 4] {
    let (lanes, _) = block.as_chunks::<16>();
    transpose([
        load(&lanes[0]),
        load(&lanes[1]),
        load(&lanes[2]),
        load(&lanes[3]),
    ])
}

/// Continue the register over `data`, which is at least 64 bytes long.
#[target_feature(enable = "simd128")]
fn fold<const PLANES: usize>(
    params: &CrcParams,
    shipped: Option<&[Plane]>,
    reflected: bool,
    crc: u64,
    data: &[u8],
) -> u64 {
    let (blocks, tail) = data.as_chunks::<64>();
    let Some((first, blocks)) = blocks.split_first() else {
        unreachable!("fold needs at least one 64-byte block")
    };
    let mut block = *first;
    for (b, r) in block.iter_mut().zip(to_bytes(crc, reflected)) {
        *b ^= r;
    }
    let mut acc = load_planes(&block);

    let owned;
    let planes = match shipped {
        Some(planes) => planes,
        None => {
            // shortcut: custom parameter sets rebuild their tables per call;
            // cache them if custom-parameter calls become hot.
            owned = make_planes::<PLANES>(params);
            &owned[..]
        }
    };
    let mask = u8x16_splat(0x0F);
    for block in blocks {
        let nibbles = acc.map(|a| (v128_and(a, mask), u8x16_shr(a, 4)));
        let mut next = load_planes(block);
        for (j, a) in next[..PLANES].iter_mut().enumerate() {
            let mut parts = [u8x16_splat(0); 4];
            for (i, &[low, high]) in planes[j].iter().enumerate() {
                let (low_nibble, high_nibble) = nibbles[i];
                parts[i] = v128_xor(
                    lookup(load(&low), low_nibble),
                    lookup(load(&high), high_nibble),
                );
            }
            *a = v128_xor(
                *a,
                v128_xor(v128_xor(parts[0], parts[1]), v128_xor(parts[2], parts[3])),
            );
        }
        acc = next;
    }

    // Write the folded planes back as a 64-byte message.
    let (halves, _) = block.as_chunks_mut::<16>();
    for (half, v) in halves.iter_mut().zip(untranspose(acc)) {
        let (words, _) = half.as_chunks_mut::<8>();
        words[0] = u64x2_extract_lane::<0>(v).to_le_bytes();
        words[1] = u64x2_extract_lane::<1>(v).to_le_bytes();
    }
    let crc = software::update(0, &block, params);
    software::update(crc, tail, params)
}

/// Continue `state` over `data`, or use the software path when folding does
/// not apply.
#[inline]
#[target_feature(enable = "simd128")]
pub(crate) unsafe fn update(state: u64, data: &[u8], params: &CrcParams) -> u64 {
    let width = params.width;
    let min = match width {
        5 | 8 | 31 => 256,
        16 | 32 => 512,
        _ => return software::update(state, data, params),
    };
    if data.len() >= min {
        // Plain `i8x16.swizzle` pays a range fix-up on engines that lower it
        // to `pshufb`; the software sparse kernel for the IEEE CRC-32 family
        // still beats that on long inputs.
        #[cfg(not(target_feature = "relaxed-simd"))]
        if width == 32 && params.poly == 0x04C1_1DB7 {
            return software::update(state, data, params);
        }
        let mask = if width == 32 {
            u32::MAX as u64
        } else {
            (1u64 << width) - 1
        };
        let reflected = params.refin;
        let crc = if reflected {
            state & mask
        } else {
            (state & mask) << (64 - width)
        };
        match width {
            5 | 8 => fold::<1>(
                params,
                builtin_planes1(params.algorithm),
                reflected,
                crc,
                data,
            ),
            16 => fold::<2>(
                params,
                builtin_planes2(params.algorithm),
                reflected,
                crc,
                data,
            ),
            _ => fold::<4>(
                params,
                builtin_planes4(params.algorithm),
                reflected,
                crc,
                data,
            ),
        }
    } else {
        software::update(state, data, params)
    }
}
