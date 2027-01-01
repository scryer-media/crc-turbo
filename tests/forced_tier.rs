// Copyright 2026 the crc-turbo authors. Licensed under MIT or Apache-2.0.

//! `CRC_TURBO_TIER` pins the tier for a whole process, so it is exercised through the CLI tools
//! in child processes rather than in the test process, whose tier is already chosen.

#![cfg(feature = "cli")]

mod common;

use std::io::Write;

const TIERS: &[&str] = &[
    "aarch64-neon-pmull-sha3",
    "aarch64-neon-pmull",
    "arm-neon-pmull-crc",
    "arm-neon-pmull",
    "arm-scalar-crc",
    "x86_64-avx512-vpclmulqdq",
    "x86_64-avx512-pclmulqdq",
    "x86_64-avx2-vpclmulqdq",
    "x86_64-sse-pclmulqdq",
    "x86-avx2-vpclmulqdq",
    "x86-sse-pclmulqdq",
    "software-fallback-tables",
];

/// Whether two names select the same implementation: each of the SSE and the AVX2 tiers has
/// one for either x86 target.
fn same(a: &str, b: &str) -> bool {
    a == b
        || ["sse-pclmulqdq", "avx2-vpclmulqdq"]
            .iter()
            .any(|tier| a.ends_with(tier) && b.ends_with(tier))
}

fn run(bin: &str, tier: Option<&str>, args: &[&str]) -> String {
    let mut command = common::bin(bin);
    command.args(args).env_remove(crc_turbo::TIER_ENV);
    if let Some(tier) = tier {
        command.env(crc_turbo::TIER_ENV, tier);
    }
    let output = command.output().expect("run the CLI tool");
    assert!(
        output.status.success(),
        "{bin} {args:?} with {tier:?} failed"
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn target(tier: Option<&str>) -> String {
    let report = run(env!("CARGO_BIN_EXE_arch-check"), tier, &[]);
    report
        .lines()
        .find_map(|line| line.split("CRC-64/NVME target: ").nth(1))
        .expect("arch-check reports the CRC-64/NVME target")
        .trim()
        .to_string()
}

#[test]
#[cfg_attr(miri, ignore)] // Miri's isolation forbids spawning processes
fn forcing_a_tier_selects_it_when_the_cpu_has_it_and_is_ignored_otherwise() {
    let detected = target(None);
    assert!(TIERS.contains(&detected.as_str()), "{detected}");

    // software runs everywhere
    assert_eq!(
        target(Some("software-fallback-tables")),
        "software-fallback-tables"
    );
    // a value that names no tier changes nothing
    assert_eq!(target(Some("not-a-tier")), detected);

    for tier in TIERS {
        let selected = target(Some(tier));
        assert!(
            same(tier, &selected) || selected == detected,
            "forcing {tier} selected {selected} (detected {detected})"
        );
    }

    // Every tier below the detected one on its own chain is a pin the CPU can honour, so the
    // pin is what is selected, not what was detected.
    const CHAINS: &[&[&str]] = &[
        &[
            "aarch64-neon-pmull-sha3",
            "aarch64-neon-pmull",
            "software-fallback-tables",
        ],
        &[
            "arm-neon-pmull-crc",
            "arm-neon-pmull",
            "software-fallback-tables",
        ],
        &[
            "arm-neon-pmull-crc",
            "arm-scalar-crc",
            "software-fallback-tables",
        ],
        &[
            "x86_64-avx512-vpclmulqdq",
            "x86_64-avx512-pclmulqdq",
            "x86_64-sse-pclmulqdq",
            "software-fallback-tables",
        ],
        &[
            "x86_64-avx2-vpclmulqdq",
            "x86_64-sse-pclmulqdq",
            "software-fallback-tables",
        ],
        &[
            "x86-avx2-vpclmulqdq",
            "x86-sse-pclmulqdq",
            "software-fallback-tables",
        ],
    ];
    for chain in CHAINS {
        let Some(position) = chain.iter().position(|tier| same(tier, &detected)) else {
            continue;
        };
        for tier in &chain[position + 1..] {
            let selected = target(Some(tier));
            assert!(
                same(tier, &selected),
                "forcing {tier} below the detected {detected} selected {selected}"
            );
        }
    }
}

/// Every tier agrees with the software tier over a buffer long enough to reach every fold
/// kernel (the AVX2 tier needs two aligned 128-byte blocks) and the CRC-32 fusion kernels'
/// large-buffer forms, with a tail that is a multiple of no block size.
#[test]
#[cfg_attr(miri, ignore)] // Miri's isolation forbids spawning processes
fn every_forced_tier_agrees_with_the_software_tier_on_a_long_buffer() {
    let data: Vec<u8> = (0..65_537u32)
        .map(|i| (i.wrapping_mul(0x9E37_79B9) >> 24) as u8)
        .collect();
    // In the build's own directory, and the file always one this test created.
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("crc-turbo-forced-tier-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create the scratch directory");
    let path = dir.join("input");
    match std::fs::remove_file(&path) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            panic!("remove a stale input: {error}")
        }
        _ => {}
    }
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .and_then(|mut file| file.write_all(&data))
        .expect("write the input");
    let path = path.to_str().expect("a UTF-8 scratch path");

    for algorithm in [
        #[cfg(feature = "narrow-widths")]
        "CRC-5/USB",
        #[cfg(feature = "narrow-widths")]
        "CRC-5/EPC-C1G2",
        #[cfg(feature = "narrow-widths")]
        "CRC-8/SMBUS",
        #[cfg(feature = "narrow-widths")]
        "CRC-8/ROHC",
        #[cfg(feature = "narrow-widths")]
        "CRC-31/PHILIPS",
        "CRC-16/ARC",
        "CRC-16/IBM-3740",
        "CRC-32/ISO-HDLC",
        "CRC-32/ISCSI",
        "CRC-32/BZIP2",
        "CRC-64/NVME",
        "CRC-64/XZ",
    ] {
        let args = ["-a", algorithm, "-f", path];
        let expected = run(
            env!("CARGO_BIN_EXE_checksum"),
            Some("software-fallback-tables"),
            &args,
        );
        for tier in TIERS {
            let output = run(env!("CARGO_BIN_EXE_checksum"), Some(tier), &args);
            assert_eq!(
                output.trim(),
                expected.trim(),
                "{algorithm} forced to {tier}"
            );
        }
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
#[cfg_attr(miri, ignore)] // Miri's isolation forbids spawning processes
fn every_forced_tier_computes_the_check_values() {
    for tier in TIERS {
        for (algorithm, check) in [
            #[cfg(feature = "narrow-widths")]
            ("CRC-5/USB", "0x19"),
            #[cfg(feature = "narrow-widths")]
            ("CRC-5/EPC-C1G2", "0x00"),
            #[cfg(feature = "narrow-widths")]
            ("CRC-8/SMBUS", "0xf4"),
            #[cfg(feature = "narrow-widths")]
            ("CRC-8/ROHC", "0xd0"),
            #[cfg(feature = "narrow-widths")]
            ("CRC-31/PHILIPS", "0x0ce9e46c"),
            ("CRC-16/ARC", "0xbb3d"),
            ("CRC-16/IBM-3740", "0x29b1"),
            ("CRC-32/ISO-HDLC", "0xcbf43926"),
            ("CRC-32/ISCSI", "0xe3069283"),
            ("CRC-32/BZIP2", "0xfc891918"),
            ("CRC-64/NVME", "0xae8b14860a799888"),
            ("CRC-64/XZ", "0x995dc9bbdf1939fa"),
        ] {
            let output = run(
                env!("CARGO_BIN_EXE_checksum"),
                Some(tier),
                &["-a", algorithm, "-s", "123456789"],
            );
            assert_eq!(output.trim(), check, "{algorithm} forced to {tier}");
        }
    }
}

/// Custom CRCs whose polynomial has no `x^0` term, and a reflected CRC-64 that has it, against the
/// definition a bit at a time, on this process's tier.
#[test]
fn even_polynomials_match_the_definition() {
    use crc_turbo::{checksum_with_params, CrcParams};

    let data: Vec<u8> = (0..1000u32)
        .map(|i| (i.wrapping_mul(0x9E37_79B9) >> 24) as u8)
        .collect();
    for poly in [0u64, 2, 0x42F0_E1EB_A9EA_3692, 0x42F0_E1EB_A9EA_3693] {
        let params = CrcParams::new("custom", 64, poly, u64::MAX, true, 0, 0);
        for len in [0, 1, 15, 16, 17, 127, 128, 129, 255, 256, 257, 1000] {
            let expected = data[..len].iter().fold(u64::MAX, |crc, &byte| {
                (0..8).fold(crc ^ u64::from(byte), |crc, _| {
                    (crc >> 1) ^ (poly.reverse_bits() & 0u64.wrapping_sub(crc & 1))
                })
            });
            assert_eq!(
                checksum_with_params(params, &data[..len]),
                expected,
                "poly {poly:#x} length {len}"
            );
        }
    }

    // The other widths and the forward CRC-64 hold every term of their polynomial.
    for (width, poly) in [
        (16u8, 2u64),
        (16, 0x8004),
        (32, 2),
        (32, 0x04C1_1DB6),
        (64, 2),
        (64, 0x42F0_E1EB_A9EA_3692),
    ] {
        let mask = u64::MAX >> (64 - width);
        for reflected in [true, false] {
            if width == 64 && reflected {
                continue;
            }
            let params = CrcParams::new("custom", width, poly, 0, reflected, 0, 0);
            for len in [0, 1, 15, 16, 17, 127, 128, 129, 255, 256, 257, 1000] {
                let expected = data[..len].iter().fold(0u64, |crc, &byte| {
                    if reflected {
                        let poly = poly.reverse_bits() >> (64 - width);
                        (0..8).fold(crc ^ u64::from(byte), |crc, _| {
                            (crc >> 1) ^ (poly & 0u64.wrapping_sub(crc & 1))
                        })
                    } else {
                        (0..8).fold(crc ^ (u64::from(byte) << (width - 8)), |crc, _| {
                            let top = (crc >> (width - 1)) & 1;
                            ((crc << 1) ^ (poly & 0u64.wrapping_sub(top))) & mask
                        })
                    }
                });
                assert_eq!(
                    checksum_with_params(params, &data[..len]),
                    expected,
                    "width {width} poly {poly:#x} reflected {reflected} length {len}"
                );
            }
        }
    }
}

/// The same on every tier, each pinned for a child process that runs that one test.
#[test]
#[cfg_attr(miri, ignore)] // Miri's isolation forbids spawning processes
fn every_forced_tier_matches_the_definition_for_even_polynomials() {
    let this = std::env::current_exe().expect("this test binary's path");
    let this = this.to_str().expect("a UTF-8 path");
    let test = "even_polynomials_match_the_definition";
    for tier in TIERS {
        let output = run(this, Some(tier), &["--exact", test]);
        assert!(output.contains("1 passed"), "{tier}: {output}");
    }
}
