# crc-turbo

[![ci](https://github.com/scryer-media/crc-turbo/actions/workflows/ci.yml/badge.svg)](https://github.com/scryer-media/crc-turbo/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/crc-turbo.svg)](https://crates.io/crates/crc-turbo)
[![docs.rs](https://docs.rs/crc-turbo/badge.svg)](https://docs.rs/crc-turbo)

## This is a fork

`crc-turbo` is a maintained fork of
**[crc-fast](https://github.com/awesomized/crc-fast-rust)** by Don MacAskill
(MIT OR Apache-2.0), taken at its 1.10.0 release. Nearly all of the code here
is upstream's. The public Rust API is upstream's, so migrating is the
dependency line plus `crc_fast::` → `crc_turbo::`:

```toml
crc-turbo = "1.14"
```

What differs is recorded in the `## Fork` section of the
[CHANGELOG](CHANGELOG.md): the security and hygiene fixes that were waiting on
upstream, an AVX2 + VPCLMULQDQ tier for x86_64 CPUs that have 256-bit
carry-less multiply but no AVX-512, `checksum_combine` in a few field
multiplies with [`CrcCombine`](#crccombine) and
[`checksum_zeros`](#checksum_zeros) beside it, the `generated-tables` and
`digest-0-11` features, the `CRC_TURBO_TIER` [tier pin](#pinning-a-tier),
the accelerated tiers in [`no_std` builds](#building-for-no_std), and the C
library's symbols, which are `crc_turbo_*` so that `crc-fast` and
`crc-turbo` can be linked into one binary.

The rest of this document is upstream's, adapted to the new name.

## crc-fast's introduction

World's fastest generic CRC calculator for
[all known CRC-5, CRC-8, CRC-16, CRC-31, CRC-32, and CRC-64 variants](https://reveng.sourceforge.io/crc-catalogue/all.htm), as well as bring-your-own
custom parameters, using SIMD intrinsics,
which can exceed [100GiB/s](#performance) on modern systems.

Supports acceleration on `aarch64`, `x86_64`, and `x86` architectures, plus has a safe non-accelerated table-based
software fallback for others.

The [crc crate](https://crates.io/crates/crc) is ~0.5GiB/s by default, so this is
[up to >220X faster](#tldr-just-tell-me-how-to-turn-it-up-to-11-).

This is unique, not just because of the performance, but also because I couldn't find a single generic SIMD-accelerated
implementation (in any language) which worked for _all_ known variants, using the
[Rocksoft model](http://www.ross.net/crc/download/crc_v3.txt), especially the "non-reflected" variants.

So I wrote one. :)

## Other languages

Supplies a [C/C++ compatible library](#cc-compatible-library) for use with other non-`Rust` languages.

## Implementations using upstream crc-fast

* [AWS SDK for Rust](https://awslabs.github.io/aws-sdk-rust/) via
  the [aws-smithy-checksums](https://crates.io/crates/aws-smithy-checksums) crate.
* [crc-fast-php-ext](https://github.com/awesomized/crc-fast-php-ext) `PHP` extension using upstream's library.

## Changes

See [CHANGELOG](CHANGELOG.md).

## Build & Install

### Library

`cargo build --release` builds the Rust library. The [C/C++ compatible dynamic and static
libraries](#cc-compatible-library) are built from `capi/`: `cargo build --release --manifest-path capi/Cargo.toml`.

### CLI tools

There are some command-line tools available:

- `checksum` calculates CRC checksums from the supplied string or file
- `get-custom-params` generates the custom CRC parameters for the supplied Rocksoft model values
- `arch-check` checks the current architecture's hardware acceleration features (primarily for debugging)

To build them, enable the `cli` feature: `cargo build --features cli --release`.

### Everything

To build the Rust library and the CLI tools, use the `--all-features` flag: `cargo build --all-features --release`.

A _very_ basic [Makefile](Makefile) is supplied which supports `make install` to build and install the C libraries,
header file, and CLI binaries to the local system. Specifying the `DESTDIR` environment variable will allow you to customize the install
location.

```
DESTDIR=/my/custom/path make install
```

## Features

The library supports various feature flags for different environments:

### Default Features
* `std` - Standard library support, includes `alloc`
* `ffi` - the C functions declared in `libcrc_turbo.h`, which `capi/` builds into the C libraries
* `panic-handler` - provides a panic handler in a `no_std` build; an embedded application leaves it off and brings its own

### Optional Features
* `alloc` - Heap allocation support: the `digest` traits, `get_calculator_target`, and faster checksum combining on `aarch64`, `x86_64` and `x86`. `Digest` itself, checksum combining and custom parameters work without it
* `cache` - Caches generated constants for custom CRC parameters (requires `alloc`)
* `generated-tables` - Builds each built-in algorithm's 16-slice lookup table on first use instead of storing all seventy-four in the binary (requires `alloc`); see [Binary size](#binary-size)
* `digest-0-11` - Implements digest 0.11's `DynDigest` for `Digest`, alongside digest 0.10's (requires `alloc`)
* `getauxval` - In a build without `std` on `aarch64` and 32-bit ARM Linux and Android, reads the CPU's features with libc's `getauxval` instead of from `/proc/self/auxv`. For programs that run where `/proc` is not available; the final program must link libc. With `std` it changes nothing. See [Building for `no_std`](#building-for-no_std)
* `cli` - Enables command-line tools (`checksum`, `arch-check`, `get-custom-params`)

### Binary size

The table-driven software fallback holds a 16-slice lookup table for each of the seventy-four built-in
algorithms, 1,048 KiB in all:

| width  | tables | each   | total     |
|--------|-------:|-------:|----------:|
| CRC-5  |      3 | 16 KiB |  48 KiB   |
| CRC-8  |     20 | 16 KiB | 320 KiB   |
| CRC-16 |     31 |  8 KiB | 248 KiB   |
| CRC-31 |      1 | 16 KiB |  16 KiB   |
| CRC-32 |     12 | 16 KiB | 192 KiB   |
| CRC-64 |      7 | 32 KiB | 224 KiB   |
|        |     74 |        | 1,048 KiB |

When the algorithm is a constant, link-time optimisation keeps only its table. When it is chosen at
run time, as in `Digest::new(algorithm)` with a stored algorithm, the linker keeps all seventy-four. The
`generated-tables` feature stores none of them: each algorithm's table is generated on its first
software-path use and kept on the heap. A release build on aarch64 that picks one of three
algorithms at run time goes from 1,062,560 to 385,584 bytes; one that names a single algorithm
goes from 335,792 to 319,296 bytes. CPUs with a SIMD tier never take the software path, so
there the tables are never built at all.

### Building for `no_std`

Turn the default features off to use the crate without the standard library:

```toml
crc-turbo = { version = "1.14", default-features = false }
```

Add `features = ["alloc"]` for the `digest` traits, or `features = ["cache"]` to keep the generated
constants of custom parameters between calls.

A `no_std` build has the same x86, x86_64, aarch64 and 32-bit ARM kernels as a `std` build, the
CRC-32/ISCSI and CRC-32/ISO-HDLC fusion kernels and their plan for Arm Neoverse V2 included. The tier
is chosen once, when the first CRC is computed. What differs is how the CPU's features are found:

| Target | Without `std`, the tier comes from |
|:-------|:-----------------------------------|
| `x86_64`, and `x86` with SSE2 | the CPU, read at run time with CPUID, plus the features the build enables |
| `x86` without SSE2, on an operating system (`i586`) | the features the build enables, or `assume_cpu_features` |
| `aarch64` Linux and Android | the CPU, read at run time from `/proc/self/auxv`, plus the features the build enables |
| `aarch64` elsewhere | the features the build enables (the macOS target enables AES, CRC and SHA3 by default), or `assume_cpu_features` |
| 32-bit ARM Linux and Android, little-endian | the CPU, read at run time from `/proc/self/auxv` |
| 32-bit ARMv7-A, ARMv7-R and ARMv8-R elsewhere, little-endian | `assume_cpu_features` |
| Cortex-M, big-endian 32-bit ARM, RISC-V, WebAssembly | the table-driven software path (WebAssembly uses `simd128` when the build enables it), as with `std` |
| Soft-float `x86_64`, `x86` and `aarch64`: `x86_64-unknown-none`, the `x86_64` and `i686` UEFI targets, `aarch64-unknown-none-softfloat` | the table-driven software path |

Code for a soft-float target may not use the vector registers, which the SIMD kernels need, so the
crate leaves the kernels out there and `assume_cpu_features` does nothing. Enabling SSE or AVX features
with `-C target-feature` leaves `x86_64-unknown-none` a soft-float target and does not change this. On
bare-metal `aarch64`, `aarch64-unknown-none` has the kernels.

On `aarch64` and 32-bit ARM Linux and Android, a build without `std` opens `/proc/self/auxv`, reads it
and closes it, with direct system calls and no libc. This happens when the tier is chosen: once for the
process, except that threads computing the first CRC at the same time on 32-bit ARM may each read it. An
`aarch64` build that enables `aes`, `crc` and `sha3` does not open the file. Where the file cannot be
opened or read, as in a sandbox that refuses it, the features the build enables and the ones given to
`assume_cpu_features` stay in effect. A program that links libc and runs where `/proc` is not available
can enable the `getauxval` feature, which calls libc's `getauxval` and does not open the file.

On `aarch64` Linux and Android the CRC-32/ISCSI and CRC-32/ISO-HDLC kernels also depend on the core,
with and without `std`: Arm Neoverse V2 has a plan of its own. The first CRC of either kind reads the
first CPU's `MIDR_EL1` from `/sys/devices/system/cpu/cpu0/regs/identification/midr_el1`, without `std`
with direct system calls, whichever features the build enables, `getauxval` included. Threads computing
that first CRC at the same time may each read it. Where the file cannot be opened or read, and on other
systems, the core is unknown and the tier's general plan runs.

To enable features in the build, pass them to the compiler, or name a CPU that has them with
`-C target-cpu`:

```bash
# aarch64 with PMULL, the CRC32 instructions and SHA3
RUSTFLAGS="-C target-feature=+aes,+crc,+sha3" \
  cargo build --target aarch64-unknown-none --no-default-features --lib
```

When one binary runs on several CPUs, detect the features yourself and pass them to
`assume_cpu_features`. Call it at start-up, before the first CRC is computed and before other threads
compute any: the kernels are chosen once, so a later call may have no effect or reach only some
algorithms.

```rust
use crc_turbo::{assume_cpu_features, CpuFeatures};

// On aarch64, after reading the ID registers.
let features = CpuFeatures::AES
    .union(CpuFeatures::CRC)
    .union(CpuFeatures::SHA3);

// SAFETY: this CPU has these features, and the vector registers are enabled and
// saved wherever a CRC is computed.
unsafe { assume_cpu_features(features) };
```

Each constant names one feature and not the ones it builds on, so list every feature the tier needs:

| Tier | Features |
|:-----|:---------|
| `aarch64-neon-pmull` | `AES` |
| `aarch64-neon-pmull-sha3` | `AES`, `SHA3` |
| `arm-neon-pmull-crc` | `AES`, `CRC` |
| `arm-neon-pmull` | `AES` |
| `arm-scalar-crc` | `CRC` |
| `x86-sse-pclmulqdq`, `x86_64-sse-pclmulqdq` | `SSE4_1`, `PCLMULQDQ` |
| `x86-avx2-vpclmulqdq`, `x86_64-avx2-vpclmulqdq` | the SSE tier's, `AVX2`, `VPCLMULQDQ` |
| `x86_64-avx512-pclmulqdq` | the SSE tier's, `AVX512F`, `AVX512BW`, `AVX512VL` |
| `x86_64-avx512-vpclmulqdq` | the tier above's, `VPCLMULQDQ` |

`AES` means NEON with PMULL. On top of a tier, `CRC` on aarch64 gives CRC-32/ISCSI and
CRC-32/ISO-HDLC the kernels that use the CRC32 instructions; `SSE4_2` on x86 does so for
CRC-32/ISCSI, with a wider build of them under `AVX2`; and `AVX` gives the SSE tier's
CRC-32/ISO-HDLC the AVX encoding.

`CpuFeatures::from_id_aa64isar0` (AArch64, `ID_AA64ISAR0_EL1`) and `CpuFeatures::from_id_isar5`
(AArch32, `ID_ISAR5`) turn the value of an ID register you have read into a `CpuFeatures`.

`assume_cpu_features` adds to the features the crate finds by itself, with or without `std`, and
never removes one. Features of another architecture are ignored. The call does nothing on
architectures other than aarch64, 32-bit ARM, x86 and x86_64, on Cortex-M, on big-endian 32-bit ARM
and on the soft-float targets in the table above. Naming a feature the CPU lacks, or computing a CRC
where the vector registers may not be used, is undefined behaviour.

#### What needs `std`

These need `std`: the `CRC_TURBO_TIER` [tier pin](#pinning-a-tier), `checksum_file` and
`checksum_file_with_params`, `io::Write` for `Digest`, the C library and the CLI tools.

#### Embedded targets

```bash
# Minimal no_std (core CRC only, no heap)
cargo build --target thumbv7em-none-eabihf --no-default-features --lib

# With heap allocation (enables the digest traits)
cargo build --target thumbv7em-none-eabihf --no-default-features --features alloc --lib

# With caching (requires alloc)
cargo build --target thumbv7em-none-eabihf --no-default-features --features cache --lib
```

CI builds the library for ARM Cortex-M (`thumbv7em-none-eabihf`, `thumbv8m.main-none-eabihf`), ARM
Cortex-A and Cortex-R (`armv7a-none-eabi`, `armv7r-none-eabihf`, `armv8r-none-eabihf`), RISC-V
(`riscv32imac-unknown-none-elf`), `x86_64-unknown-none`, `x86_64-unknown-uefi`, `aarch64-unknown-none`
and `aarch64-unknown-none-softfloat`, and runs the unit tests without `std` on x86_64, 32-bit x86 and
aarch64.

### Building for `WASM`

For WebAssembly targets:

```bash
# Minimal WASM
cargo build --target wasm32-unknown-unknown --no-default-features --lib

# With heap allocation (typical use case)
cargo build --target wasm32-unknown-unknown --no-default-features --features alloc --lib
```

The crate is a plain Rust library (`rlib`), so a browser package wraps it in a `cdylib` crate of
its own; `wasm-pack` does not package `crc-turbo` directly.

WebAssembly has no CRC instructions, so builds use the table-driven software path unless the
`simd128` target feature is enabled. With `simd128` (for example
`RUSTFLAGS="-C target-feature=+simd128"`), wasm32 selects a manual-SIMD backend that folds
64-byte blocks through 16-entry nibble tables with `i8x16.swizzle`. It covers widths 5, 8, 16,
31 and 32; CRC-64 and short inputs (below 256 bytes for widths 5, 8 and 31, 512 bytes for widths
16 and 32) stay on the software tables. A build that also enables `relaxed-simd`
(`RUSTFLAGS="-C target-feature=+simd128,+relaxed-simd"`) uses `i8x16.relaxed_swizzle`, which is
about 15-30% faster on engines that otherwise add a range fix-up to `i8x16.swizzle`; without
`relaxed-simd`, the IEEE CRC-32 family (`poly` `0x04C11DB7`) stays on the software sparse kernel,
which is faster there. The crate reports `wasm32-simd128-swizzle` from `get_calculator_target`.
CI builds the library for `wasm32-unknown-unknown`, `wasm32-wasip1` and `wasm32-wasip2`, and runs
the test suite on `wasm32-wasip1` and `wasm32-wasip2` under wasmtime and on
`wasm32-unknown-emscripten` under Node. The tests that spawn threads are skipped there.

SIMD128 has no carry-less multiply, so swizzle folding is bound by the table lookups and cannot
approach the native PCLMULQDQ/PMULL throughput above. Measured on an Intel i5-12400F under
wasmtime 52.0.0 (`wasm32-wasip1`, release, 1 MiB inputs, GiB/s; engines vary):

| Algorithm       | software | `simd128` | `simd128,relaxed-simd` |
|:----------------|---------:|----------:|-----------------------:|
| CRC-32/ISO-HDLC |     5.79 |      5.90 |                   7.38 |
| CRC-32/ISCSI    |     4.77 |      5.71 |                   7.36 |
| CRC-16/ARC      |     5.02 |      9.30 |                  11.45 |
| CRC-8/SMBUS     |     2.62 |     13.58 |                  15.69 |
| CRC-31/PHILIPS  |     2.63 |      5.71 |                   7.42 |
| CRC-5/USB       |     2.64 |     13.61 |                  15.68 |
| CRC-64/NVME     |     2.21 |      2.21 |                   2.21 |

## Usage

Add `crc-turbo = "1.14"` to your `Cargo.toml` dependencies, which will enable every available optimization for
the `stable` toolchain.

### Fast helper functions

For the [most common and popular](#important-crc-variants) CRC variants, there are specialized one-shot functions to make adoption easier and
performance faster, particularly for smaller input sizes, since it reduces some of the overhead of the generic 
`checksum` path.

#### CRC-32/ISCSI

Also commonly known as `crc32c` in many, but not all, implementations.

```rust
use crc_turbo::crc32_iscsi;

let checksum = crc32_iscsi(b"123456789");

assert_eq!(checksum, 0xe3069283);
```

#### CRC-32/ISO-HDLC

Also commonly known as `crc32` in many, but not all, implementations.

```rust
use crc_turbo::crc32_iso_hdlc;

let checksum = crc32_iso_hdlc(b"123456789");

assert_eq!(checksum, 0xcbf43926);
```

#### CRC-64/NVME

```rust
use crc_turbo::crc64_nvme;

let checksum = crc64_nvme(b"123456789");

assert_eq!(checksum, 0xae8b14860a799888);
``` 

### Digest

Implements the [digest::DynDigest](https://docs.rs/digest/latest/digest/trait.DynDigest.html)
trait for easier integration with existing Rust code.

Creates a `Digest` which can be updated over time, for stream processing, intermittent workloads, etc, enabling
finalizing the checksum once processing is complete.

 ```rust
 use crc_turbo::{Digest, CrcAlgorithm::Crc32IsoHdlc};

let mut digest = Digest::new(Crc32IsoHdlc);
digest.update(b"1234");
digest.update(b"56789");
let checksum = digest.finalize();

assert_eq!(checksum, 0xcbf43926);
 ```

### Digest Write

Implements the [std::io::Write](https://doc.rust-lang.org/std/io/trait.Write.html) trait for
easier integration with existing Rust code.

 ```rust
use std::env;
use std::fs::File;
use crc_turbo::{Digest, CrcAlgorithm::Crc32IsoHdlc};

// for example/test purposes only, use your own file path
let binding = env::current_dir().expect("missing working dir").join("crc-check.txt");
let file_on_disk = binding.to_str().unwrap();

// actual usage
let mut digest = Digest::new(Crc32IsoHdlc);
let mut file = File::open(file_on_disk).unwrap();
std::io::copy( & mut file, & mut digest).unwrap();
let checksum = digest.finalize();

assert_eq!(checksum, 0xcbf43926);
 ```

### checksum

Checksums a string.

```rust
 use crc_turbo::{checksum, CrcAlgorithm::Crc32IsoHdlc};

let checksum = checksum(Crc32IsoHdlc, b"123456789");

assert_eq!(checksum, 0xcbf43926);
 ```

### checksum_combine

Combines checksums from two different sources, which can be useful for distributed or multithreaded workloads, etc.

```rust
 use crc_turbo::{checksum, checksum_combine, CrcAlgorithm::Crc32IsoHdlc};

let checksum_1 = checksum(Crc32IsoHdlc, b"1234");
let checksum_2 = checksum(Crc32IsoHdlc, b"56789");
let checksum = checksum_combine(Crc32IsoHdlc, checksum_1, checksum_2, 5);

assert_eq!(checksum, 0xcbf43926);
 ```

### CrcCombine

When the same length is combined many times, as with fixed-size blocks
hashed in parallel, build the operator once. Each `combine` is then one field
multiply: three carry-less multiplies on x86_64 and aarch64. `uncombine` runs
it backwards, and `zeros` gives the CRC of that many zero bytes without reading
them.

```rust
use crc_turbo::{checksum, CrcAlgorithm::Crc32IsoHdlc, CrcCombine};

let append_five = CrcCombine::new(Crc32IsoHdlc, 5);
let head = checksum(Crc32IsoHdlc, b"1234");
let tail = checksum(Crc32IsoHdlc, b"56789");

let whole = append_five.combine(head, tail);
assert_eq!(whole, 0xcbf43926);
assert_eq!(append_five.uncombine(whole, tail), Some(head));
assert_eq!(append_five.zeros(), checksum(Crc32IsoHdlc, &[0; 5]));
```

### checksum_zeros

The CRC of `len` zero bytes, in time logarithmic in `len`.

```rust
use crc_turbo::{checksum, checksum_zeros, CrcAlgorithm::Crc64Nvme};

assert_eq!(checksum_zeros(Crc64Nvme, 4096), checksum(Crc64Nvme, &[0; 4096]));
```

### checksum_file

Checksums a file, which will chunk through the file optimally, limiting RAM usage and maximizing throughput. Chunk size
is optional.

```rust
 use crc_turbo::{checksum_file, CrcAlgorithm::Crc32IsoHdlc};

// for example/test purposes only, use your own file path
let binding = env::current_dir().expect("missing working dir").join("crc-check.txt");
let file_on_disk = binding.to_str().unwrap();

let checksum = checksum_file(Crc32IsoHdlc, file_on_disk, None);

assert_eq!(checksum.unwrap(), 0xcbf43926);
 ```

## Custom CRC Parameters

For cases where you need to use CRC variants not included in the predefined algorithms, you can define custom CRC
parameters and use the `*_with_params` functions.

### Digest with custom parameters

Creates a `Digest` with custom CRC parameters for stream processing.

```rust
use crc_turbo::{Digest, CrcParams};

// Define custom CRC-32 parameters (equivalent to CRC-32/ISO-HDLC)
let custom_params = CrcParams::new(
    "CRC-32/CUSTOM",
    32,
    0x04c11db7,
    0xffffffff,
    true,
    0xffffffff,
    0xcbf43926,
);

let mut digest = Digest::new_with_params(custom_params);
digest.update(b"123456789");
let checksum = digest.finalize();

assert_eq!(checksum, 0xcbf43926);
```

### checksum_with_params

Checksums data using custom CRC parameters.

```rust
use crc_turbo::{checksum_with_params, CrcParams};

// Define custom CRC-32 parameters (equivalent to CRC-32/ISO-HDLC)
let custom_params = CrcParams::new(
    "CRC-32/CUSTOM",
    32,
    0x04c11db7,
    0xffffffff,
    true,
    0xffffffff,
    0xcbf43926,
);

let checksum = checksum_with_params(custom_params, b"123456789");

assert_eq!(checksum, 0xcbf43926);
```

### checksum_combine_with_params

Combines checksums from two different sources using custom CRC parameters.

```rust
use crc_turbo::{checksum_with_params, checksum_combine_with_params, CrcParams};

// Define custom CRC-32 parameters (equivalent to CRC-32/ISO-HDLC)
let custom_params = CrcParams::new(
    "CRC-32/CUSTOM",
    32,
    0x04c11db7,
    0xffffffff,
    true,
    0xffffffff,
    0xcbf43926,
);

let checksum_1 = checksum_with_params(custom_params, b"1234");
let checksum_2 = checksum_with_params(custom_params, b"56789");
let checksum = checksum_combine_with_params(custom_params, checksum_1, checksum_2, 5);

assert_eq!(checksum, 0xcbf43926);
```

### checksum_file_with_params

Checksums a file using custom CRC parameters, chunking through the file optimally.

```rust
use std::env;
use crc_turbo::{checksum_file_with_params, CrcParams};

// for example/test purposes only, use your own file path
let binding = env::current_dir().expect("missing working dir").join("crc-check.txt");
let file_on_disk = binding.to_str().unwrap();

// Define custom CRC-32 parameters (equivalent to CRC-32/ISO-HDLC)
let custom_params = CrcParams::new(
    "CRC-32/CUSTOM",
    32,
    0x04c11db7,
    0xffffffff,
    true,
    0xffffffff,
    0xcbf43926,
);

let checksum = checksum_file_with_params(custom_params, file_on_disk, None);

assert_eq!(checksum.unwrap(), 0xcbf43926);
```

### Errors

`CrcParams::new`, and the functions that take a `CrcAlgorithm`, panic on misuse: a width other than 5, 8, 16, 31, 32 or 64, or a
`Custom` algorithm passed where parameters are needed. Each has a fallible form that returns a `CrcError` instead, for
callers that would rather handle it than abort, which matters in `no_std` builds: `CrcParams::try_new`, `try_checksum`,
`Digest::try_new`, `Digest::try_new_with_init_state`, `CrcCombine::try_new` and `CrcCombine::try_new_with_params`.
Checksumming itself never fails.

```rust
use crc_turbo::{try_checksum, CrcAlgorithm, CrcError, CrcParams};

assert_eq!(
    CrcParams::try_new("CRC-7/CUSTOM", 7, 0x07, 0, false, 0, 0).unwrap_err(),
    CrcError::UnsupportedWidth(7)
);
assert_eq!(
    try_checksum(CrcAlgorithm::CrcCustom, b"123456789").unwrap_err(),
    CrcError::MissingParams(CrcAlgorithm::CrcCustom)
);
```

## C/C++ compatible library

`cargo build --release --manifest-path capi/Cargo.toml` produces a shared library (`.so` on Linux, `.dll` on Windows,
`.dylib` on macOS) and a static library (`.a` on Linux and macOS, `.lib` on Windows) in `capi/target/release/`, to use with
the auto-generated [libcrc_turbo.h](libcrc_turbo.h) header file for use in non-Rust projects, such as through
[FFI](https://en.wikipedia.org/wiki/Foreign_function_interface). `make capi-test` builds both and runs a C smoke test
against each. The C library lives in its own package so that a Rust dependency on `crc-turbo` is an ordinary library:
Cargo builds every crate type a library declares, even for a dependency, and a static library needs a panic handler an
embedded `no_std` application provides for itself.

Upstream's [crc-fast PHP extension](https://github.com/awesomized/crc-fast-php-ext) is an example of a consumer of that library (it links `crc-fast`'s, whose symbols are `crc_fast_*` rather than `crc_turbo_*`).

## Background

This implementation is based on Intel's
[Fast CRC Computation for Generic Polynomials Using PCLMULQDQ Instruction](https://web.archive.org/web/20131224125630/https://www.intel.com/content/dam/www/public/us/en/documents/white-papers/fast-crc-computation-generic-polynomials-pclmulqdq-paper.pdf)
white paper, though it folds 8-at-a-time, like other modern implementations, rather than the 4-at-a-time as in Intel's
paper.

This library works on `aarch64`, `x86_64`, and `x86` architectures, and is hardware-accelerated and optimized for each
architecture.

Inspired by [`crc32fast`](https://crates.io/crates/crc32fast),
[`crc64fast`](https://crates.io/crates/crc64fast),
and [`crc64fast-nvme`](https://crates.io/crates/crc64fast-nvme), each of which only accelerates a single, different CRC
variant, and all of them were "reflected" variants.

In contrast, this library accelerates _every known variant_ (and should accelerate any future variants without changes),
including all the "non-reflected" variants.

## Important CRC variants

While there are [many variants](https://reveng.sourceforge.io/crc-catalogue/all.htm#crc.cat.crc-32-iso-hdlc), three
stand out as being the most important and widely used (all of which are "reflected"):

### [CRC-32/ISCSI](https://reveng.sourceforge.io/crc-catalogue/all.htm#crc.cat.crc-32-iscsi)

Many, but not all, implementations simply call this `crc32c` and it's probably the 2nd most popular and widely used,
after `CRC-32/ISO-HDLC`. It's used in `iSCSI`, `ext4`, `btrfs`, etc.

Both `x86_64` and `aarch64` have native hardware support for this CRC variant, so we can use
[fusion](https://www.corsix.org/content/fast-crc32c-4k) in many cases to accelerate it further by fusing SIMD CLMUL
instructions with the native CRC instructions.

### [CRC-32/ISO-HDLC](https://reveng.sourceforge.io/crc-catalogue/all.htm#crc.cat.crc-32-iso-hdlc)

Many, but not all, implementations simply call this `crc32` and it may be the most popular and widely used. It's used in
`Ethernet`, `PKZIP`, `xz`, etc.

Only `aarch64` has native hardware support for this CRC variant, so we can use
[fusion](https://www.corsix.org/content/fast-crc32c-4k) on that platform, but not `x86_64`.

### [CRC-64/NVME](https://reveng.sourceforge.io/crc-catalogue/all.htm#crc.cat.crc-64-nvme)

`CRC-64/NVME` comes from
the [NVM Express® NVM Command Set Specification](https://nvmexpress.org/wp-content/uploads/NVM-Express-NVM-Command-Set-Specification-1.0d-2023.12.28-Ratified.pdf)
(Revision 1.0d, December 2023),
is [AWS S3's recommended checksum option](https://docs.aws.amazon.com/AmazonS3/latest/userguide/checking-object-integrity.html)
(as `CRC64-NVME`), and has also been implemented in the
[Linux kernel](https://github.com/torvalds/linux/blob/786c8248dbd33a5a7a07f7c6e55a7bfc68d2ca48/lib/crc64.c#L66-L73)
(where it's been called `CRC-64/Rocksoft` in the past).

Note that the `Check` value in the `NVMe` spec uses incorrect endianness (see `Section 5.2.1.3.4, Figure 120, page 83`)
but all known public & private implementations agree on the correct value, which this library produces.

# Acceleration targets

This library has baseline support for accelerating all known `CRC-5`, `CRC-8`, `CRC-16`, `CRC-31`, `CRC-32`, and `CRC-64` variants on `aarch64`,
`x86_64`, and
`x86` internally in pure `Rust`.

It uses the best available acceleration method for the detected CPU features at runtime, including:
* `aarch64`:
  * `neon-pmull-sha3` (preferred, if available)
  * `neon-pmull`
* 32-bit `arm`:
  * `neon-pmull-crc` (preferred, if available)
  * `neon-pmull`
  * `scalar-crc` (CRC-32/ISO-HDLC and CRC-32/ISCSI only)
* `x86_64` and `x86`:
    * `avx512-vpclmulqdq` (preferred, if available; `x86_64` only)
    * `avx512-pclmulqdq` (`x86_64` only)
    * `avx2-vpclmulqdq` (`x86_64` CPUs with 256-bit VPCLMULQDQ and no AVX-512: AMD Zen 3, Intel Alder Lake through
      Arrow Lake; on `x86`, every CPU with AVX2 and VPCLMULQDQ)
    * `sse-pclmulqdq`
  
There is a safe table-based software fallback for other architectures, or if no acceleration features are detected.

### Checking your platform capabilities

There's an [arch-check](src/bin/arch-check.rs) binary which will explain the selected target architecture.

```
// test it works on your system (patches welcome!)
cargo test

// examine the chosen acceleration targets
cargo run arch-check

// build for release
cargo build --release
```

### Pinning a tier

With the `std` feature, the `CRC_TURBO_TIER` environment variable pins the tier, for comparing one
tier against another on the same binary or running a narrower tier than the CPU would select. Its
value is a target string as `arch-check` and `get_calculator_target` report it, such as
`x86_64-avx2-vpclmulqdq`, `x86_64-sse-pclmulqdq` or `software-fallback-tables`. It is read once,
when the first CRC is computed. It only ever narrows the choice: a tier the CPU cannot run, or a
value that names no tier, is ignored. The pin covers the CRC-32/ISCSI and CRC-32/ISO-HDLC fusion
kernels as well: a tier below AVX-512 or below SHA3 runs their SSE or PMULL forms.

```
CRC_TURBO_TIER=x86_64-sse-pclmulqdq cargo bench
```

## Minimum Supported Rust Version (MSRV)

This crate targets a `stable-2` policy (ie, the latest stable Rust version minus 2 minor versions) as the Minimum
Supported Rust Version (MSRV).

Bumping the `rust-version` will be considered a **MINOR** version bump.

We'll try to support even older versions when possible, but given the high-performance use of SIMD intrinsics and other
modern Rust features, this is merely a stated goal. We'll move up to `stable-2` ASAP when a sufficiently high 
performance improvement or necessary feature requires it.

## Performance

Modern systems can exceed 100 GiB/s for calculating `CRC-32/ISCSI`, and nearly 90 GiB/s for `CRC-32/ISO-HDLC`,
`CRC-64/NVME`, and all other reflected variants. (Forward variants are slower, due to the extra shuffle-masking, but
are still extremely fast in this library). These are native numbers: WebAssembly has no carry-less multiply and
peaks in the single digits to mid-teens GiB/s (see [Building for `WASM`](#building-for-wasm)).

This is a summary of the performance for the most important and popular CRC checksums.

### CRC-32/ISCSI (reflected)

AKA `crc32c` in many, but not all, implementations.

| Arch    | Brand | CPU             | System                    | Target            | 1KiB (GiB/s) | 1MiB (GiB/s) |
|:--------|:------|:----------------|:--------------------------|:------------------|-------------:|-------------:|
| x86_64  | Intel | Sapphire Rapids | EC2 c7i.metal-24xl        | avx512-vpclmulqdq |          ~61 |         ~111 |
| x86_64  | AMD   | Genoa           | EC2 c7a.metal-48xl        | avx512-vpclmulqdq |          ~26 |          ~54 |
| aarch64 | AWS   | Graviton4       | EC2 c8g.metal-48xl        | neon-pmull-sha3   |          ~23 |          ~54 |
| aarch64 | AWS   | Graviton2       | EC2 c6g.metal             | neon-pmull        |          ~11 |          ~17 |
| aarch64 | Apple | M3 Ultra        | Mac Studio (32 core)      | neon-pmull-sha3   |          ~60 |          ~99 |
| aarch64 | Apple | M4 Max          | MacBook Pro 16" (16 core) | neon-pmull-sha3   |          ~56 |          ~94 |

### CRC-32/ISO-HDLC (reflected)

AKA `crc32` in many, but not all, implementations.

| Arch    | Brand | CPU             | System                    | Target            | 1KiB (GiB/s) | 1MiB (GiB/s) |
|:--------|:------|:----------------|:--------------------------|:------------------|-------------:|-------------:|
| x86_64  | Intel | Sapphire Rapids | EC2 c7i.metal-248xl       | avx512-vpclmulqdq |          ~28 |          ~88 |
| x86_64  | AMD   | Genoa           | EC2 c7a.metal-48xl        | avx512-vpclmulqdq |          ~21 |          ~55 |
| aarch64 | AWS   | Graviton4       | EC2 c8g.metal-48xl        | neon-pmull-sha3   |          ~23 |          ~54 |
| aarch64 | AWS   | Graviton2       | EC2 c6g.metal             | neon-pmull        |          ~11 |          ~17 |
| aarch64 | Apple | M3 Ultra        | Mac Studio (32 core)      | neon-pmull-sha3   |          ~48 |          ~98 |
| aarch64 | Apple | M4 Max          | MacBook Pro 16" (16 core) | neon-pmull-sha3   |          ~56 |          ~94 |

### CRC-64/NVME (reflected)

[AWS S3's recommended checksum option](https://docs.aws.amazon.com/AmazonS3/latest/userguide/checking-object-integrity.html)

| Arch    | Brand | CPU             | System                    | Target            | 1KiB (GiB/s) | 1MiB (GiB/s) |
|:--------|:------|:----------------|:--------------------------|:------------------|-------------:|-------------:|
| x86_64  | Intel | Sapphire Rapids | EC2 c7i.metal-24xl        | avx512-vpclmulqdq |          ~28 |          ~88 |
| x86_64  | AMD   | Genoa           | EC2 c7a.metal-48xl        | avx512-vpclmulqdq |          ~22 |          ~55 |
| aarch64 | AWS   | Graviton4       | EC2 c8g.metal-48xl        | neon-pmull-sha3   |          ~28 |          ~41 |
| aarch64 | AWS   | Graviton2       | EC2 c6g.metal             | neon-pmull        |          ~11 |          ~16 |
| aarch64 | Apple | M3 Ultra        | Mac Studio (32 core)      | neon-pmull-sha3   |          ~58 |          ~72 |
| aarch64 | Apple | M4 Max          | MacBook Pro 16" (16 core) | neon-pmull-sha3   |          ~52 |          ~72 |

### CRC-32/BZIP2 (forward)

| Arch    | Brand | CPU             | System                    | Target            | 1KiB (GiB/s) | 1MiB (GiB/s) |
|:--------|:------|:----------------|:--------------------------|:------------------|-------------:|-------------:|
| x86_64  | Intel | Sapphire Rapids | EC2 c7i.metal-24xl        | avx512-vpclmulqdq |          ~20 |          ~56 |
| x86_64  | AMD   | Genoa           | EC2 c7a.metal-48xl        | avx512-vpclmulqdq |          ~14 |          ~43 |
| aarch64 | AWS   | Graviton4       | EC2 c8g.metal-48xl        | neon-pmull-eor3   |          ~18 |          ~40 |
| aarch64 | AWS   | Graviton2       | EC2 c6g.metal             | neon-pmull        |           ~9 |          ~14 |
| aarch64 | Apple | M3 Ultra        | Mac Studio (32 core)      | neon-pmull-eor3   |          ~41 |          ~59 |
| aarch64 | Apple | M4 Max          | MacBook Pro 16" (16 core) | neon-pmull-eor3   |          ~47 |          ~64 |

### CRC-64/ECMA-182 (forward)

| Arch    | Brand | CPU             | System                    | Target            | 1KiB (GiB/s) | 1MiB (GiB/s) |
|:--------|:------|:----------------|:--------------------------|:------------------|-------------:|-------------:|
| x86_64  | Intel | Sapphire Rapids | EC2 c7i.metal-24xl        | avx512-vpclmulqdq |          ~21 |          ~56 |
| x86_64  | AMD   | Genoa           | EC2 c7a.metal-48xl        | avx512-vpclmulqdq |          ~14 |          ~43 |
| aarch64 | AWS   | Graviton4       | EC2 c8g.metal-48xl        | neon-pmull-eor3   |          ~19 |          ~40 |
| aarch64 | AWS   | Graviton2       | EC2 c6g.metal             | neon-pmull        |           ~9 |          ~14 |
| aarch64 | Apple | M3 Ultra        | Mac Studio (32 core)      | neon-pmull-eor3   |          ~40 |          ~59 |
| aarch64 | Apple | M4 Max          | MacBook Pro 16" (16 core) | neon-pmull-eor3   |          ~46 |          ~61 |

## Other CRC widths

There are [a lot of other known CRC widths and variants](https://reveng.sourceforge.io/crc-catalogue/all.htm), ranging
from `CRC-3/GSM` to `CRC-82/DARC`, and everything in between.

Since [Awesome](https://awesome.co) only uses  `CRC-32` or `CRC-64` widths in our products, this library began by supporting only those
widths, including all known variants plus support for custom [Rocksoft](http://www.ross.net/crc/download/crc_v3.txt)
parameters.

`CRC-16` has since been added, including all known variants plus support for custom parameters as well.

This fork also adds all known `CRC-5`, `CRC-8`, and `CRC-31` variants, with custom parameters for
widths 5, 8, 16, 31, 32, and 64.

In theory, much of the "heavy lifting" has been done, so it should be possible to add other widths with minimal effort.

PRs welcome!

## Memory Safety

Given the heavy use of hardware intrinsics, this crate uses a decent amount of `unsafe` code.

To help ensure memory safety and stability, this crate is validated using [Miri](https://github.com/rust-lang/miri) on
`x86_64` and `aarch64` as well as fuzz tested using [libFuzzer](https://github.com/rust-fuzz/libfuzzer) over millions of iterations.

## References

* [Catalogue of parametrised CRC algorithms](https://reveng.sourceforge.io/crc-catalogue/all.htm)
* [crc32-fast](https://crates.io/crates/crc32fast) Original `CRC-32/ISO-HDLC` (`crc32`) implementation in `Rust`.
* [crc64-fast](https://github.com/tikv/crc64fast) Original `CRC-64/XZ` implementation in `Rust`.
* [crc64fast-nvme](https://github.com/awesomized/crc64fast-nvme) Original `CRC-64/NVME` implementation in `Rust`.
* [Fast CRC Computation for Generic Polynomials Using PCLMULQDQ Instruction](https://web.archive.org/web/20131224125630/https://www.intel.com/content/dam/www/public/us/en/documents/white-papers/fast-crc-computation-generic-polynomials-pclmulqdq-paper.pdf)
  Intel's paper.
* [NVM Express® NVM Command Set Specification](https://nvmexpress.org/wp-content/uploads/NVM-Express-NVM-Command-Set-Specification-1.0d-2023.12.28-Ratified.pdf)
  The NVMe spec, including `CRC-64-NVME` (with incorrect endian `Check` value in
  `Section 5.2.1.3.4, Figure 120, page 83`).
* [CRC-64/NVME](https://reveng.sourceforge.io/crc-catalogue/all.htm#crc.cat.crc-64-nvme) The `CRC-64/NVME` quick
  definition.
* [A PAINLESS GUIDE TO CRC ERROR DETECTION ALGORITHMS](http://www.ross.net/crc/download/crc_v3.txt) Best description of
  CRC I've seen to date (and the definition of the Rocksoft model).
* [Linux implementation](https://github.com/torvalds/linux/blob/786c8248dbd33a5a7a07f7c6e55a7bfc68d2ca48/lib/crc64.c)
  Linux implementation of `CRC-64/NVME`.
* [MASM/C++ artifacts implementation](https://github.com/jeffareid/crc/) - Reference MASM/C++ implementation for
  generating artifacts.
* [Intel isa-l GH issue #88](https://github.com/intel/isa-l/issues/88) - Additional insight into generating artifacts.
* [StackOverflow PCLMULQDQ CRC32 answer](https://stackoverflow.com/questions/71328336/fast-crc-with-pclmulqdq-not-reflected/71329114#71329114)
  Insightful answer to implementation details for CRC32.
* [StackOverflow PCLMULQDQ CRC32 question](https://stackoverflow.com/questions/21171733/calculating-constants-for-crc32-using-pclmulqdq)
  Insightful question & answer to CRC32 implementation details.
* [AWS S3 announcement about CRC64-NVME support](https://aws.amazon.com/blogs/aws/introducing-default-data-integrity-protections-for-new-objects-in-amazon-s3/)
* [AWS S3 docs on checking object integrity using CRC64-NVME](https://docs.aws.amazon.com/AmazonS3/latest/userguide/checking-object-integrity.html)
* [Vector Carry-Less Multiplication of Quadwords (VPCLMULQDQ) details](https://en.wikichip.org/wiki/x86/vpclmulqdq)
* [Linux kernel updates by Eric Biggers to use VPCLMULQDQ, etc](https://lkml.org/lkml/2025/2/10/1367)
* [Faster CRC32-C on x86](https://www.corsix.org/content/fast-crc32c-4k)
* [Faster CRC32 on the Apple M1](https://dougallj.wordpress.com/2022/05/22/faster-crc32-on-the-apple-m1/)
* [An alternative exposition of crc32_4k_pclmulqdq](https://www.corsix.org/content/alternative-exposition-crc32_4k_pclmulqdq)
* [fast-crc32](https://github.com/corsix/fast-crc32) - implementations of fusion for two CRC-32 variants.

## License

`crc-turbo`, like `crc-fast` before it, is dual-licensed under

* Apache 2.0 license ([LICENSE-Apache](./LICENSE-Apache) or <http://www.apache.org/licenses/LICENSE-2.0>)
* MIT license ([LICENSE-MIT](./LICENSE-MIT) or <https://opensource.org/licenses/MIT>)

`src/combine.rs` also carries Mark Adler's `crccomb.c`, under the Zlib licence whose notice is kept
in that file, so the crate's SPDX expression is `(MIT OR Apache-2.0) AND Zlib`.
