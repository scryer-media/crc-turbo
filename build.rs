//! Sets the cfgs that say which kernels are compiled.
//!
//! # `crc_turbo_arch`
//!
//! The target's architecture, `x86`, `x86_64` or `aarch64`, where its kernels are compiled: where
//! the code may use the vector registers. A soft-float target's may not, and LLVM cannot generate
//! the kernels for one, so it takes the table path and the cfg has no value there.
//!
//! aarch64 is soft-float without NEON, and x86_64 without SSE2, which every other target of the
//! two has. 32-bit x86 without SSE2 is an older CPU where there is an operating system (`i586`),
//! and has its kernels; where there is none it is taken to be soft-float.
//!
//! The aarch64 kernels read their input in little-endian order, so a big-endian target takes the
//! table path and the cfg has no value there either.
//!
//! The build can enable SSE2 on a soft-float x86 target, which stays soft-float, and no cfg tells.
//! So those targets are listed by name, in [`SOFT_FLOAT_X86`]. Only a build that also disables
//! `soft-float`, which the compiler warns about, has the kernels on one.
//!
//! # `crc_turbo_arm_kernels`
//!
//! Set where the 32-bit arm kernels are compiled. They need the CRC32 or PMULL instructions, which
//! ARMv8's A and R profiles have in AArch32 state and the M profile (Cortex-M) does not. A stable
//! compiler reports no arm target feature and no profile, so two things that tell the profiles
//! apart stand in for one: every ARMv7 and later A- and R-profile target has 64-bit atomics and no
//! M-profile target does, and the Linux and Android targets, older ones included, run on A-profile
//! CPUs alone. Their assembly names its own floating-point unit, so a soft-float target has them.
//!
//! The kernels read their input and pass 64-bit values in little-endian order, so a big-endian
//! target takes the table path.
//!
//! `crc_turbo_arm_r_profile` is set as well where the target's name says it is an R-profile one.

use std::env::var;

/// The compiler's soft-float x86 targets.
const SOFT_FLOAT_X86: [&str; 3] = [
    "i686-unknown-uefi",
    "x86_64-unknown-none",
    "x86_64-unknown-uefi",
];

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rustc-check-cfg=cfg(crc_turbo_arch, values(\"x86\", \"x86_64\", \"aarch64\"))");
    println!("cargo:rustc-check-cfg=cfg(crc_turbo_arm_kernels)");
    println!("cargo:rustc-check-cfg=cfg(crc_turbo_arm_r_profile)");

    // Cargo joins a cfg with several values by commas, and leaves out one that has none
    let cfg = |name: &str| var(format!("CARGO_CFG_{name}")).unwrap_or_default();
    let has = |name: &str, value: &str| cfg(name).split(',').any(|v| v == value);
    let arch = cfg("TARGET_ARCH");
    let os = cfg("TARGET_OS");
    let target = var("TARGET").unwrap_or_default();

    let soft_float_x86 = SOFT_FLOAT_X86.contains(&target.as_str())
        && !var("CARGO_ENCODED_RUSTFLAGS").is_ok_and(|flags| flags.contains("-soft-float"));
    let sse2 = has("TARGET_FEATURE", "sse2");
    let vector_registers = match arch.as_str() {
        "aarch64" => has("TARGET_FEATURE", "neon") && cfg("TARGET_ENDIAN") == "little",
        "x86_64" => sse2 && !soft_float_x86,
        "x86" => (sse2 || !matches!(os.as_str(), "none" | "uefi")) && !soft_float_x86,
        _ => false,
    };
    if vector_registers {
        println!("cargo:rustc-cfg=crc_turbo_arch=\"{arch}\"");
    }

    let has_atomic_64 = has("TARGET_HAS_ATOMIC", "64");
    let linux = matches!(os.as_str(), "linux" | "android");
    if arch == "arm" && cfg("TARGET_ENDIAN") == "little" && (has_atomic_64 || linux) {
        println!("cargo:rustc-cfg=crc_turbo_arm_kernels");

        if target.contains("v7r-") || target.contains("v8r-") {
            println!("cargo:rustc-cfg=crc_turbo_arm_r_profile");
        }
    }
}
