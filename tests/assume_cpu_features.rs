//! `assume_cpu_features` reaches the kernels.
//!
//! The library chooses its kernels once for each process, so this is the only test in this
//! binary: it assumes every feature the CPU has before the first CRC, then checks the checksums
//! and the tier. Where detection already finds those features, assuming them changes nothing.

#![cfg(any(target_arch = "aarch64", target_arch = "x86", target_arch = "x86_64"))]

use crc_turbo::{assume_cpu_features, checksum, CpuFeatures, CrcAlgorithm};

/// The features the standard library finds on this CPU.
fn cpu_features() -> CpuFeatures {
    let mut features = CpuFeatures::NONE;
    macro_rules! add {
        ($detected:ident: $($name:tt => $feature:ident),+) => {
            $(if std::arch::$detected!($name) {
                features = features.union(CpuFeatures::$feature);
            })+
        };
    }
    #[cfg(target_arch = "aarch64")]
    add!(is_aarch64_feature_detected: "aes" => AES, "crc" => CRC, "sha3" => SHA3);
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    add!(is_x86_feature_detected: "sse4.1" => SSE4_1, "sse4.2" => SSE4_2,
        "pclmulqdq" => PCLMULQDQ, "avx" => AVX, "avx2" => AVX2, "vpclmulqdq" => VPCLMULQDQ,
        "avx512f" => AVX512F, "avx512bw" => AVX512BW, "avx512vl" => AVX512VL);
    features
}

#[test]
fn assumed_features_reach_the_kernels() {
    let features = cpu_features();
    // SAFETY: the standard library found every one of them on this CPU
    unsafe { assume_cpu_features(features) };

    assert_eq!(checksum(CrcAlgorithm::Crc32Iscsi, b"123456789"), 0xe3069283);
    // Past every kernel's first block, so the folds run, and 15 bytes at a time, so they do not
    let data: Vec<u8> = (0..5000u32).map(|i| ((i * 31) >> 3) as u8).collect();
    for algorithm in [
        CrcAlgorithm::Crc16Xmodem,
        CrcAlgorithm::Crc32Bzip2,
        CrcAlgorithm::Crc32IsoHdlc,
        CrcAlgorithm::Crc32Iscsi,
        CrcAlgorithm::Crc64Nvme,
    ] {
        let mut pieces = crc_turbo::Digest::new(algorithm);
        for piece in data.chunks(15) {
            pieces.update(piece);
        }
        assert_eq!(
            checksum(algorithm, &data),
            pieces.finalize(),
            "{algorithm:?}"
        );
    }

    #[cfg(all(feature = "alloc", target_arch = "aarch64", target_endian = "little"))]
    if std::env::var_os("CRC_TURBO_TIER").is_none() {
        let tier = match (
            features.contains(CpuFeatures::AES),
            features.contains(CpuFeatures::SHA3),
        ) {
            (true, true) => "aarch64-neon-pmull-sha3",
            (true, false) => "aarch64-neon-pmull",
            _ => "software-fallback-tables",
        };
        assert_eq!(
            crc_turbo::get_calculator_target(CrcAlgorithm::Crc32Bzip2),
            tier
        );
    }
}
