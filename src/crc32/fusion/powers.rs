//! Powers of `x` modulo a CRC-32 polynomial, worked out at compile time: the fold keys and
//! shift multipliers of the fusion kernels, so that none of them is a pasted literal.

#![cfg(any(
    target_arch = "aarch64",
    target_arch = "x86",
    target_arch = "x86_64",
    crc_turbo_arm_kernels
))]

#[cfg(any(target_arch = "aarch64", target_arch = "arm", target_arch = "x86_64"))]
use crate::crc32::consts::CRC32_ISCSI;
#[cfg(any(target_arch = "aarch64", crc_turbo_arm_kernels))]
use crate::crc32::consts::CRC32_ISO_HDLC;

/// `a * x mod P`, in the reflected order where `x^0` is the top bit, `poly` reflected.
pub(crate) const fn times_x(a: u32, poly: u32) -> u32 {
    (a >> 1) ^ (poly & 0u32.wrapping_sub(a & 1))
}

/// `a * b mod P`.
pub(crate) const fn times(mut a: u32, b: u32, poly: u32) -> u32 {
    let mut product = 0u32;
    let mut bit = 0;
    while bit < 32 {
        if (b >> (31 - bit)) & 1 == 1 {
            product ^= a;
        }
        a = times_x(a, poly);
        bit += 1;
    }
    product
}

/// `x^n mod P`.
pub(crate) const fn x_to_the(mut n: u64, poly: u32) -> u32 {
    let mut result = 1u32 << 31;
    let mut square = 1u32 << 30;
    while n != 0 {
        if n & 1 == 1 {
            result = times(result, square, poly);
        }
        square = times(square, square, poly);
        n >>= 1;
    }
    result
}

/// `8 * nbytes - 33`: the power of `x` that moves a CRC past the `nbytes` bytes after it, less the
/// 33 the CRC32 instruction's own reduction supplies. The count is widened before it is turned
/// into bits, which pass 32 bits from 512 MiB on a 32-bit target. `nbytes` is at least 8.
#[cfg(any(target_arch = "aarch64", target_arch = "x86", target_arch = "x86_64"))]
pub(crate) const fn shift_exponent(nbytes: usize) -> u64 {
    nbytes as u64 * 8 - 33
}

/// The pair of multipliers that folds a 128-bit lane `distance` bytes forward, in the order the
/// kernels load them: `x^(8 * distance + 31)` for the low half, `x^(8 * distance - 33)` for the
/// high half, both mod P. This is the fast-crc32 generator's key, so a lane folded with it ends
/// in the same `x^32`-scaled form the final two CRC32 instructions reduce.
#[cfg(any(target_arch = "aarch64", target_arch = "arm", target_arch = "x86_64"))]
pub(crate) const fn fold_keys(distance: usize, poly: u32) -> [u64; 2] {
    let bits = 8 * distance as u64;
    [
        x_to_the(bits + 31, poly) as u64,
        x_to_the(bits - 33, poly) as u64,
    ]
}

/// [`fold_keys`] for CRC-32/ISCSI.
#[cfg(any(target_arch = "aarch64", target_arch = "arm", target_arch = "x86_64"))]
pub(crate) const fn iscsi_fold_keys(distance: usize) -> [u64; 2] {
    fold_keys(distance, (CRC32_ISCSI.poly as u32).reverse_bits())
}

/// [`fold_keys`] for CRC-32/ISO-HDLC.
#[cfg(any(target_arch = "aarch64", crc_turbo_arm_kernels))]
pub(crate) const fn iso_hdlc_fold_keys(distance: usize) -> [u64; 2] {
    fold_keys(distance, (CRC32_ISO_HDLC.poly as u32).reverse_bits())
}

#[cfg(all(
    test,
    any(target_arch = "aarch64", target_arch = "x86", target_arch = "x86_64")
))]
mod tests {
    use super::shift_exponent;

    /// At 2^29 bytes the bit count no longer fits 32 bits.
    #[test]
    fn a_shift_exponent_keeps_every_bit_of_the_byte_count() {
        assert_eq!(shift_exponent(8), 31);
        assert_eq!(shift_exponent((1 << 29) - 8), (1u64 << 32) - 64 - 33);
        assert_eq!(shift_exponent(1 << 29), (1u64 << 32) - 33);
        assert_eq!(shift_exponent((1 << 29) + 8), (1u64 << 32) + 64 - 33);
        assert_eq!(shift_exponent(3 << 29), 3 * (1u64 << 32) - 33);
    }
}
