// Copyright 2025 Don MacAskill. Licensed under MIT or Apache-2.0.

#![allow(dead_code)]

use crate::traits::{CrcCalculator, CrcWidth};
use crate::{arch, cache, CrcAlgorithm, CrcError, CrcParams};

/// CRC algorithm parameters matching the CRC catalogue specification.
///
/// This struct describes a CRC algorithm using the fields specified by the
/// [Catalogue of parametrised CRC algorithms](https://reveng.sourceforge.io/crc-catalogue/all.htm).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Algorithm<W> {
    /// The number of bit cells in the linear feedback shift register; the degree of the generator
    /// polynomial, minus one.
    pub width: u8,
    /// The generator polynomial that sets the feedback tap positions of the shift register.
    pub poly: W,
    /// The settings of the bit cells at the start of each calculation, before reading the first
    /// message bit.
    pub init: W,
    /// If `true`, characters are read bit-by-bit, least significant bit (LSB) first;
    /// if `false`, most significant bit (MSB) first.
    pub refin: bool,
    /// If `true`, the contents of the register after reading the last message bit are reflected
    /// before presentation; if `false`, they are unreflected.
    pub refout: bool,
    /// The XOR value applied to the contents of the register after the last message bit has been
    /// read and after the optional reflection.
    pub xorout: W,
    /// The contents of the register after initialising, reading the UTF-8 string `"123456789"`,
    /// optionally reflecting, and applying the final XOR.
    pub check: W,
    /// The contents of the register after initialising, reading an error-free codeword and
    /// optionally reflecting the register, but not applying the final XOR.
    pub residue: W,
}

#[cfg(feature = "narrow-widths")]
/// CRC-5 width implementation
#[derive(Clone, Copy)]
pub struct Width5;

#[cfg(feature = "narrow-widths")]
impl CrcWidth for Width5 {
    const WIDTH: u32 = 5;
    type Value = u8;
}

#[cfg(feature = "narrow-widths")]
/// CRC-8 width implementation
#[derive(Clone, Copy)]
pub struct Width8;

#[cfg(feature = "narrow-widths")]
impl CrcWidth for Width8 {
    const WIDTH: u32 = 8;
    type Value = u8;
}

/// CRC-16 width implementation
#[derive(Clone, Copy)]
pub struct Width16;

impl CrcWidth for Width16 {
    const WIDTH: u32 = 16;
    type Value = u16;
}

#[cfg(feature = "narrow-widths")]
/// CRC-31 width implementation
#[derive(Clone, Copy)]
pub struct Width31;

#[cfg(feature = "narrow-widths")]
impl CrcWidth for Width31 {
    const WIDTH: u32 = 31;
    type Value = u32;
}

/// CRC-32 width implementation
#[derive(Clone, Copy)]
pub struct Width32;

impl CrcWidth for Width32 {
    const WIDTH: u32 = 32;
    type Value = u32;
}

/// CRC-64 width implementation
#[derive(Clone, Copy)]
pub struct Width64;

impl CrcWidth for Width64 {
    const WIDTH: u32 = 64;
    type Value = u64;
}

/// CRC State wrapper to manage the SIMD operations and reflection mode
#[derive(Debug, Clone, Copy)]
pub struct CrcState<T> {
    pub value: T,
    pub reflected: bool,
}

pub(crate) struct Calculator {}

impl CrcCalculator for Calculator {
    #[inline(always)]
    fn calculate(state: u64, data: &[u8], params: &CrcParams) -> u64 {
        #[cfg(test)]
        crate::test::PARAMS_SEEN.with(|seen| seen.set(params as *const CrcParams as usize));
        unsafe { arch::update(state, data, params) }
    }
}

/// Whether this build computes CRCs of `width` bits: 16, 32 and 64, and with the `narrow-widths`
/// feature 5, 8 and 31.
pub(crate) const fn supported_width(width: u8) -> bool {
    matches!(width, 16 | 32 | 64)
        || (cfg!(feature = "narrow-widths") && matches!(width, 5 | 8 | 31))
}

impl CrcParams {
    /// Creates custom CRC parameters for a given set of Rocksoft CRC parameters.
    ///
    /// Uses an internal cache to avoid regenerating folding keys for identical parameter sets.
    /// The first call with a given set of parameters will generate and cache the keys, while
    /// subsequent calls with the same parameters will use the cached keys for optimal performance.
    ///
    /// Does not support mis-matched refin/refout parameters, so both must be true or both false.
    ///
    /// Rocksoft parameters for lots of variants: <https://reveng.sourceforge.io/crc-catalogue/all.htm>
    ///
    /// # Panics
    ///
    /// If `width` is not 5, 8, 16, 31, 32 or 64, or `poly` has a bit set at or above bit `width`;
    /// [`CrcParams::try_new`] returns the error instead.
    pub fn new(
        name: &'static str,
        width: u8,
        poly: u64,
        init: u64,
        reflected: bool,
        xorout: u64,
        check: u64,
    ) -> Self {
        match Self::try_new(name, width, poly, init, reflected, xorout, check) {
            Ok(params) => params,
            Err(error) => panic!("{error}"),
        }
    }

    /// [`CrcParams::new`] that returns an error instead of panicking:
    /// [`CrcError::UnsupportedWidth`] for a width other than 5, 8, 16, 31, 32 or 64, and
    /// [`CrcError::PolyOutsideWidth`] for a polynomial with a bit set at or above bit `width`
    /// (the implicit top bit is not written). Bits of `init` and `xorout` at or above bit `width`
    /// are ignored.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use crc_turbo::{checksum_with_params, CrcError, CrcParams};
    ///
    /// let params = CrcParams::try_new("CRC-32/CUSTOM", 32, 0x04c11db7, 0xffffffff, true, 0xffffffff, 0xcbf43926)
    ///     .expect("a supported width");
    /// assert_eq!(checksum_with_params(params, b"123456789"), 0xcbf43926);
    ///
    /// let error = CrcParams::try_new("CRC-7/CUSTOM", 7, 0x07, 0, false, 0, 0).unwrap_err();
    /// assert_eq!(error, CrcError::UnsupportedWidth(7));
    ///
    /// let error = CrcParams::try_new("CRC-16/CUSTOM", 16, 0x1_1021, 0, false, 0, 0).unwrap_err();
    /// assert_eq!(error, CrcError::PolyOutsideWidth { width: 16, poly: 0x1_1021 });
    /// ```
    pub fn try_new(
        name: &'static str,
        width: u8,
        poly: u64,
        init: u64,
        reflected: bool,
        xorout: u64,
        check: u64,
    ) -> Result<Self, CrcError> {
        // Checked before the keys are generated, which the generator cannot do for another width.
        if !supported_width(width) {
            return Err(CrcError::UnsupportedWidth(width));
        }
        // A value with bits above the width is not a polynomial of that width; the tiers would
        // drop those bits without notice.
        if width < 64 && poly >> width != 0 {
            return Err(CrcError::PolyOutsideWidth { width, poly });
        }

        let keys_array = cache::get_or_generate_keys(width, poly, reflected);
        let keys = crate::CrcKeysStorage::from_keys_fold_256(keys_array);

        let init_algorithm = initial_state(width, init, reflected);

        Ok(Self {
            algorithm: CrcAlgorithm::CrcCustom,
            name,
            width,
            poly,
            init,
            init_algorithm,
            refin: reflected,
            refout: reflected,
            // Bits at or above the width are not part of a CRC of that width.
            xorout: xorout & crate::combine::mask(width),
            check,
            keys,
        })
    }

    /// Custom CRC parameters with folding keys that were generated earlier, for a constant:
    /// [`CrcParams::new`] generates the keys when it is called, which a `const` cannot do.
    ///
    /// The `get-custom-params` tool prints a call to this for a set of Rocksoft parameters.
    /// `keys` must be the keys that tool, or [`CrcParams::new`] and
    /// [`crate::CrcKeysStorage::to_keys_array_23`], gives for the same `width`, `poly` and
    /// `reflected`. They are not checked: other keys give results that differ between CPUs.
    ///
    /// # Panics
    ///
    /// If `width` is not 5, 8, 16, 31, 32 or 64, or `poly` has a bit set at or above bit
    /// `width`. In a `const` that is a compile error.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use crc_turbo::{checksum_with_params, CrcParams};
    ///
    /// let generated = CrcParams::new("CRC-32/CUSTOM", 32, 0x04c11db7, 0xffffffff, true, 0xffffffff, 0xcbf43926);
    /// let params = CrcParams::with_keys(
    ///     "CRC-32/CUSTOM", 32, 0x04c11db7, 0xffffffff, true, 0xffffffff, 0xcbf43926,
    ///     generated.keys.to_keys_array_23(),
    /// );
    /// assert_eq!(checksum_with_params(params, b"123456789"), 0xcbf43926);
    /// ```
    #[allow(clippy::too_many_arguments)]
    pub const fn with_keys(
        name: &'static str,
        width: u8,
        poly: u64,
        init: u64,
        reflected: bool,
        xorout: u64,
        check: u64,
        keys: [u64; 23],
    ) -> Self {
        assert!(supported_width(width), "unsupported CRC width");
        assert!(
            width == 64 || poly >> width == 0,
            "the polynomial has a bit set at or above its width"
        );

        Self {
            algorithm: CrcAlgorithm::CrcCustom,
            name,
            width,
            poly,
            init,
            init_algorithm: initial_state(width, init, reflected),
            refin: reflected,
            refout: reflected,
            xorout: xorout & crate::combine::mask(width),
            check,
            keys: crate::CrcKeysStorage::from_keys_fold_256(keys),
        }
    }

    /// Gets a key at the specified index, returning 0 if out of bounds.
    /// This provides safe access regardless of internal key storage format.
    #[inline(always)]
    pub fn get_key(&self, index: usize) -> u64 {
        self.keys.get_key(index)
    }

    /// Gets a key at the specified index, returning None if out of bounds.
    /// This provides optional key access for cases where bounds checking is needed.
    #[inline(always)]
    pub fn get_key_checked(&self, index: usize) -> Option<u64> {
        if index < self.keys.key_count() {
            Some(self.keys.get_key(index))
        } else {
            None
        }
    }

    /// Returns the number of keys available in this CrcParams instance.
    #[inline(always)]
    pub fn key_count(&self) -> usize {
        self.keys.key_count()
    }
}

/// The register a kernel starts from. The Rocksoft model gives `init` as the register before
/// reflection, and the reflected kernels hold the register bit-reversed, so a reflected CRC
/// starts from `init` reversed within its width. The catalogued reflected CRC-32s and CRC-64s
/// start from 0 or all ones, which the reversal leaves alone; CRC-16/RIELLO (init 0xB2AA) is
/// one it does not. Bits of `init` at or above `width` are not part of the register, and neither
/// bit order keeps them.
pub(crate) const fn initial_state(width: u8, init: u64, reflected: bool) -> u64 {
    match (reflected, width) {
        (false, _) => init & crate::combine::mask(width),
        (true, 5) => ((init as u8).reverse_bits() >> 3) as u64,
        (true, 8) => (init as u8).reverse_bits() as u64,
        (true, 16) => (init as u16).reverse_bits() as u64,
        (true, 31) => ((init as u32).reverse_bits() >> 1) as u64,
        (true, 32) => (init as u32).reverse_bits() as u64,
        (true, _) => init.reverse_bits(),
    }
}

#[cfg(test)]
mod initial_state_tests {
    use super::*;

    /// A constant built by `with_keys` from the keys `new` generates is `new`'s parameters,
    /// field for field, for both bit orders of every width the build has.
    #[test]
    fn with_keys_gives_the_parameters_new_does() {
        const CASTAGNOLI: CrcParams = CrcParams::with_keys(
            "CRC-32/ISCSI",
            32,
            0x1edc6f41,
            0xffffffff,
            true,
            0xffffffff,
            0xe3069283,
            crate::crc32::consts::CRC32_ISCSI.keys.to_keys_array_23(),
        );
        assert_eq!(
            crate::checksum_with_params(CASTAGNOLI, b"123456789"),
            0xe3069283
        );

        for width in [5u8, 8, 16, 31, 32, 64] {
            if !supported_width(width) {
                continue;
            }
            let poly = match width {
                5 => 0x05,
                8 => 0x07,
                16 => 0x1021,
                64 => 0x42f0e1eba9ea3693,
                _ => 0x04c11db7,
            };
            for reflected in [false, true] {
                let init = 0xb2aa & (u64::MAX >> (64 - width));
                let made = CrcParams::new("custom", width, poly, init, reflected, 1, 2);
                let kept = CrcParams::with_keys(
                    "custom",
                    width,
                    poly,
                    init,
                    reflected,
                    1,
                    2,
                    made.keys.to_keys_array_23(),
                );
                assert_eq!(kept.algorithm, made.algorithm);
                assert_eq!(
                    (kept.width, kept.poly, kept.init, kept.init_algorithm),
                    (made.width, made.poly, made.init, made.init_algorithm)
                );
                assert_eq!(
                    (kept.refin, kept.refout, kept.xorout, kept.check),
                    (made.refin, made.refout, made.xorout, made.check)
                );
                assert_eq!(kept.keys, made.keys);
                let data = b"with_keys and new agree on any input";
                assert_eq!(
                    crate::checksum_with_params(kept, data),
                    crate::checksum_with_params(made, data),
                    "width {width} reflected {reflected}"
                );
            }
        }
    }

    /// Custom reflected parameters whose init is not a bit palindrome, against the catalogue
    /// (CRC-16/RIELLO) and a bitwise Rocksoft model (the 32- and 64-bit cases).
    #[test]
    fn a_reflected_custom_init_is_the_catalogued_register() {
        let data = b"123456789";
        let riello = CrcParams::new("CRC-16/RIELLO", 16, 0x1021, 0xb2aa, true, 0, 0x63d0);
        assert_eq!(crate::checksum_with_params(riello, data), 0x63d0);
        let custom32 = CrcParams::new("custom32", 32, 0x04c11db7, 0x12345678, true, 0, 0xf0748bce);
        assert_eq!(crate::checksum_with_params(custom32, data), 0xf0748bce);
        let custom64 = CrcParams::new(
            "custom64",
            64,
            0x42f0e1eba9ea3693,
            0x123456789abcdef0,
            true,
            0,
            0x71730ebfa0af8ee8,
        );
        assert_eq!(
            crate::checksum_with_params(custom64, data),
            0x71730ebfa0af8ee8
        );
        // The forward form starts from init as given.
        assert_eq!(initial_state(32, 0x12345678, false), 0x12345678);
        assert_eq!(initial_state(32, 0x12345678, true), 0x1e6a2c48);
    }

    #[test]
    fn a_reflected_narrow_init_is_reversed_within_its_width() {
        assert_eq!(initial_state(5, 0x01, true), 0x10);
        assert_eq!(initial_state(5, 0x1f, true), 0x1f);
        assert_eq!(initial_state(8, 0x01, true), 0x80);
        assert_eq!(initial_state(31, 0x4000_0000, true), 0x01);
        assert_eq!(initial_state(31, 0x7fff_ffff, true), 0x7fff_ffff);
        assert_eq!(initial_state(5, 0x01, false), 0x01);
        assert_eq!(initial_state(31, 0x4000_0000, false), 0x4000_0000);
    }

    /// Bits of a forward init at or above the width are not in the register, and the public field
    /// keeps the value it was given.
    #[test]
    fn a_forward_init_is_kept_to_its_width() {
        assert_eq!(initial_state(5, 0x20, false), 0);
        assert_eq!(initial_state(16, 0x1_b2aa, false), 0xb2aa);
        assert_eq!(initial_state(31, 0x8000_0000, false), 0);
        assert_eq!(initial_state(32, 1 << 32, false), 0);
        assert_eq!(initial_state(64, u64::MAX, false), u64::MAX);

        for (width, poly, init) in [
            #[cfg(feature = "narrow-widths")]
            (5u8, 0x05u64, 0x20u64),
            (16, 0x1021, 0x1_0000),
            #[cfg(feature = "narrow-widths")]
            (31, 0x04c1_1db7, 0x8000_0000),
            (32, 0x04c1_1db7, 1 << 32),
        ] {
            let made = CrcParams::new("custom", width, poly, init, false, 0, 0);
            let keys = made.keys.to_keys_array_23();
            let kept = CrcParams::with_keys("custom", width, poly, init, false, 0, 0, keys);
            let zero = CrcParams::new("custom", width, poly, 0, false, 0, 0);
            for params in [made, kept] {
                assert_eq!(params.init, init);
                assert_eq!(crate::checksum_with_params(params, b""), 0);
                for len in [1usize, 15, 16, 96, 300] {
                    let data = [0x5a; 300];
                    assert_eq!(
                        crate::checksum_with_params(params, &data[..len]),
                        crate::checksum_with_params(zero, &data[..len]),
                        "width {width} length {len}"
                    );
                }
            }
        }
    }

    /// Bits of an `xorout` at or above the width are not in the checksum, whether it is read
    /// from a digest directly or after a combine.
    #[test]
    fn an_xorout_is_kept_to_its_width() {
        for (width, poly, reflected) in [
            (16u8, 0x8005u64, true),
            (16, 0x1021, false),
            (32, 0x04c1_1db7, true),
            (32, 0x04c1_1db7, false),
        ] {
            let inside = u64::MAX >> (64 - width);
            let outside = inside | 1 << width | 1 << 63;
            let made = CrcParams::new("custom", width, poly, 0, reflected, outside, 0);
            let keys = made.keys.to_keys_array_23();
            let kept = CrcParams::with_keys("custom", width, poly, 0, reflected, outside, 0, keys);
            let expected = CrcParams::new("custom", width, poly, 0, reflected, inside, 0);
            for params in [made, kept] {
                assert_eq!(params.xorout, inside);
                assert_eq!(
                    crate::checksum_with_params(params, b"ab"),
                    crate::checksum_with_params(expected, b"ab"),
                    "width {width} reflected {reflected}"
                );

                let mut whole = crate::Digest::new_with_params(params);
                whole.update(b"ab");
                let mut first = crate::Digest::new_with_params(params);
                first.update(b"a");
                let mut second = crate::Digest::new_with_params(params);
                second.update(b"b");
                first.combine(&second);
                assert_eq!(first.finalize(), whole.finalize());
                assert_eq!(whole.finalize() >> width, 0);
            }
        }
        let all = CrcParams::new("custom", 64, 0x1b, 0, true, u64::MAX, 0);
        assert_eq!(all.xorout, u64::MAX);
    }

    #[test]
    fn a_polynomial_outside_its_width_is_rejected() {
        for (width, poly) in [
            #[cfg(feature = "narrow-widths")]
            (5, 0x25),
            #[cfg(feature = "narrow-widths")]
            (8, 0x107),
            (16u8, 0x1_1021u64),
            (16, 1 << 63),
            #[cfg(feature = "narrow-widths")]
            (31, 1 << 31),
            (32, 0x1_04c1_1db7),
        ] {
            assert_eq!(
                CrcParams::try_new("custom", width, poly, 0, true, 0, 0).unwrap_err(),
                CrcError::PolyOutsideWidth { width, poly }
            );
        }
        #[cfg(feature = "narrow-widths")]
        assert!(CrcParams::try_new("custom", 5, 0x1f, 0, false, 0, 0).is_ok());
        #[cfg(feature = "narrow-widths")]
        assert!(CrcParams::try_new("custom", 8, 0xff, 0, false, 0, 0).is_ok());
        assert!(CrcParams::try_new("custom", 16, 0xffff, 0, false, 0, 0).is_ok());
        #[cfg(feature = "narrow-widths")]
        assert!(CrcParams::try_new("custom", 31, 0x7fff_ffff, 0, false, 0, 0).is_ok());
        assert!(CrcParams::try_new("custom", 32, 0xffff_ffff, 0, false, 0, 0).is_ok());
        assert!(CrcParams::try_new("custom", 64, u64::MAX, 0, false, 0, 0).is_ok());
    }

    /// Without the `narrow-widths` feature the narrow widths are refused, as any other
    /// unsupported width is.
    #[test]
    #[cfg(not(feature = "narrow-widths"))]
    fn the_narrow_widths_are_refused_without_their_feature() {
        for width in [5u8, 8, 31] {
            assert_eq!(
                CrcParams::try_new("custom", width, 1, 0, false, 0, 0).unwrap_err(),
                CrcError::UnsupportedWidth(width)
            );
        }
    }

    #[test]
    #[should_panic(expected = "does not fit in a 32-bit CRC")]
    fn new_panics_on_a_polynomial_outside_its_width() {
        CrcParams::new("custom", 32, 0x1_04c1_1db7, 0, false, 0, 0);
    }
}
