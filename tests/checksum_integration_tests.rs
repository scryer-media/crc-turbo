// Copyright 2025 Don MacAskill. Licensed under MIT or Apache-2.0.

#![cfg(feature = "cli")]

mod common;

use std::fs;

#[test]
#[cfg_attr(miri, ignore)] // Miri doesn't allow this due to isolation restrictions
fn test_benchmark_flag_parsing() {
    let output = common::bin(env!("CARGO_BIN_EXE_checksum"))
        .args(["-a", "CRC-32/ISCSI", "-b"])
        .output()
        .expect("Failed to execute command");

    assert!(
        output.status.success(),
        "Command should succeed with -b flag"
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Algorithm: CRC-32/ISCSI"));
    assert!(stdout.contains("Throughput:"));
    assert!(stdout.contains("GiB/s"));
}

#[test]
#[cfg_attr(miri, ignore)] // Miri doesn't allow this due to isolation restrictions
fn test_benchmark_with_size_parameter() {
    let output = common::bin(env!("CARGO_BIN_EXE_checksum"))
        .args(["-a", "CRC-32/ISCSI", "-b", "--size", "1024"])
        .output()
        .expect("Failed to execute command");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Data Size: 1,024 bytes"));
}

#[test]
#[cfg_attr(miri, ignore)] // Miri doesn't allow this due to isolation restrictions
fn test_benchmark_with_duration_parameter() {
    let output = common::bin(env!("CARGO_BIN_EXE_checksum"))
        .args(["-a", "CRC-32/ISCSI", "-b", "--duration", "1.0"])
        .output()
        .expect("Failed to execute command");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    // The measured duration is wall-clock time, so only the line is asserted, not its value.
    assert!(stdout.contains("Duration:"));
}

#[test]
#[cfg_attr(miri, ignore)] // Miri doesn't allow this due to isolation restrictions
fn test_benchmark_invalid_size() {
    let output = common::bin(env!("CARGO_BIN_EXE_checksum"))
        .args(["-a", "CRC-32/ISCSI", "-b", "--size", "0"])
        .output()
        .expect("Failed to execute command");

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("Size must be greater than 0"));
}

#[test]
#[cfg_attr(miri, ignore)] // Miri doesn't allow this due to isolation restrictions
fn test_benchmark_invalid_duration() {
    let output = common::bin(env!("CARGO_BIN_EXE_checksum"))
        .args(["-a", "CRC-32/ISCSI", "-b", "--duration", "0"])
        .output()
        .expect("Failed to execute command");

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("Duration must be greater than 0"));
}

#[test]
#[cfg_attr(miri, ignore)] // Miri doesn't allow this due to isolation restrictions
fn test_benchmark_with_file_input() {
    // Create a temporary test file
    let test_file = "test_benchmark_file.txt";
    fs::write(test_file, "Hello, benchmark world!").expect("Failed to create test file");

    let output = common::bin(env!("CARGO_BIN_EXE_checksum"))
        .args([
            "-a",
            "CRC-32/ISCSI",
            "-b",
            "-f",
            test_file,
            "--duration",
            "0.5",
        ])
        .output()
        .expect("Failed to execute command");

    // Clean up
    let _ = fs::remove_file(test_file);

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Data Size: 23 bytes"));
}

#[test]
#[cfg_attr(miri, ignore)] // Miri doesn't allow this due to isolation restrictions
fn test_benchmark_with_string_input() {
    let output = common::bin(env!("CARGO_BIN_EXE_checksum"))
        .args([
            "-a",
            "CRC-32/ISCSI",
            "-b",
            "-s",
            "test string",
            "--duration",
            "0.5",
        ])
        .output()
        .expect("Failed to execute command");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Data Size: 11 bytes"));
}

#[test]
#[cfg_attr(miri, ignore)] // Miri doesn't allow this due to isolation restrictions
fn test_benchmark_different_algorithms() {
    let algorithms = ["CRC-32/ISCSI", "CRC-64/NVME"];

    for algorithm in &algorithms {
        let output = common::bin(env!("CARGO_BIN_EXE_checksum"))
            .args(["-a", algorithm, "-b", "--duration", "0.5"])
            .output()
            .expect("Failed to execute command");

        assert!(
            output.status.success(),
            "Algorithm {} should work",
            algorithm
        );
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(stdout.contains(&format!("Algorithm: {}", algorithm)));
    }
}

#[test]
#[cfg_attr(miri, ignore)] // Miri doesn't allow this due to isolation restrictions
fn test_benchmark_size_without_benchmark_flag() {
    let output = common::bin(env!("CARGO_BIN_EXE_checksum"))
        .args(["-a", "CRC-32/ISCSI", "--size", "1024"])
        .output()
        .expect("Failed to execute command");

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("--size and --duration can only be used with -b flag"));
}

#[test]
#[cfg_attr(miri, ignore)] // Miri doesn't allow this due to isolation restrictions
fn test_benchmark_nonexistent_file() {
    let output = common::bin(env!("CARGO_BIN_EXE_checksum"))
        .args(["-a", "CRC-32/ISCSI", "-b", "-f", "nonexistent_file.txt"])
        .output()
        .expect("Failed to execute command");

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("File not found"));
}

fn run_checksum_stdout(args: &[&str]) -> String {
    let output = common::bin(env!("CARGO_BIN_EXE_checksum"))
        .args(args)
        .output()
        .expect("Failed to execute checksum");
    assert!(
        output.status.success(),
        "checksum {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).trim().to_string()
}

#[test]
#[cfg_attr(miri, ignore)] // Miri doesn't allow this due to isolation restrictions
fn test_checksum_hex_is_padded_to_the_width() {
    for (algorithm, expected) in [
        ("CRC-32/ISO-HDLC", "0xcbf43926"),
        ("CRC-32/MPEG-2", "0x0376e6e7"),
        ("CRC-16/IBM-SDLC", "0x906e"),
        #[cfg(feature = "narrow-widths")]
        ("CRC-8/SMBUS", "0xf4"),
        #[cfg(feature = "narrow-widths")]
        ("CRC-5/USB", "0x19"),
        #[cfg(feature = "narrow-widths")]
        ("CRC-31/PHILIPS", "0x0ce9e46c"),
        ("CRC-64/NVME", "0xae8b14860a799888"),
    ] {
        assert_eq!(
            run_checksum_stdout(&["-a", algorithm, "-s", "123456789"]),
            expected,
            "{algorithm}"
        );
    }
}

#[test]
#[cfg_attr(miri, ignore)] // Miri doesn't allow this due to isolation restrictions
fn test_checksum_decimal_and_base64() {
    assert_eq!(
        run_checksum_stdout(&[
            "-a",
            "CRC-32/ISO-HDLC",
            "-s",
            "123456789",
            "--format",
            "decimal"
        ]),
        "3421780262"
    );
    assert_eq!(
        run_checksum_stdout(&[
            "-a",
            "CRC-32/ISO-HDLC",
            "-s",
            "123456789",
            "--format",
            "base64"
        ]),
        "y/Q5Jg=="
    );
    #[cfg(feature = "narrow-widths")]
    assert_eq!(
        run_checksum_stdout(&["-a", "CRC-5/USB", "-s", "123456789", "--format", "base64"]),
        "GQ=="
    );
    #[cfg(feature = "narrow-widths")]
    assert_eq!(
        run_checksum_stdout(&[
            "-a",
            "CRC-31/PHILIPS",
            "-s",
            "123456789",
            "--format",
            "base64"
        ]),
        "DOnkbA=="
    );
    assert_eq!(
        run_checksum_stdout(&["-a", "CRC-64/NVME", "-s", "123456789", "--format", "base64"]),
        "rosUhgp5mIg="
    );
}

#[test]
#[cfg_attr(miri, ignore)] // Miri doesn't allow this due to isolation restrictions
fn test_checksum_rejects_unknown_format() {
    let output = common::bin(env!("CARGO_BIN_EXE_checksum"))
        .args([
            "-a",
            "CRC-32/ISO-HDLC",
            "-s",
            "123456789",
            "--format",
            "json",
        ])
        .output()
        .expect("Failed to execute checksum");
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("Use 'hex', 'decimal' or 'base64'"));
}
