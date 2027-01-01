# Changelog

All notable changes to this project are documented in this file.

## Fork

`crc-turbo` began as a fork of
[crc-fast](https://github.com/awesomized/crc-fast-rust) by Don MacAskill,
taken at its 1.10.0 release (`3a853cc`). crc-fast is a good library whose
maintainer has been inactive since that release: no merges or comments since
the start of 2026, and a backlog of outside pull requests - dependency
security bumps, `no_std` fixes, `digest` 0.11, a 256-bit x86 tier - waiting
without an answer. This crate exists so that work can ship. It is a hard
fork: it is not rebased onto crc-fast and is not kept in step with it, though
a fix that lands there is still welcome here. Every change taken from one of
crc-fast's open pull requests or issues credits its author below and in the
commit that carries it. This section is the record of how the crate differs from
the release it was taken at, kept for readers who know crc-fast. crc-fast's
own changelog up to the fork point continues below, unchanged.

### Packaging

- Crate renamed to `crc-turbo`, library `crc_turbo`. The Rust module paths
  and the public API stay crc-fast 1.10.0's, so a consumer's migration is the
  dependency line plus `crc_fast::` → `crc_turbo::`.
- Version starts at `1.11.0`, one minor above the upstream base, to make the
  lineage obvious. The MSRV stays crc-fast's 1.89; development and CI use the
  toolchain pinned in `rust-toolchain.toml`.
- The C library's header is `libcrc_turbo.h`, its symbols are `crc_turbo_*`
  and its types `CrcTurbo*`. With crc-fast's names, a binary linking both
  crates under the default `ffi` feature would fail on duplicate symbols.
- Released by `.github/workflows/release.yml`, dispatched from the Actions tab
  on `main` (it releases the version `Cargo.toml` names and creates the tag)
  or started by the signed `v<version>` tag
  `cargo xtask release` pushes; crates.io trusted publishing either way. See
  `docs/publishing.md`. Upstream's release workflow, which also built and
  attested binary packages of the C library and the CLI tools, is not
  carried; the `Makefile` builds and installs both from a checkout.
- Repository hygiene adopted from the scryer-media house style: SHA-pinned CI
  ending in a required `ci-complete` job that keeps all of upstream's lanes
  (aarch64, x86_64, 32-bit x86, the software fallback on big-endian PowerPC,
  Miri, `no_std`, WASM and a fuzz smoke of every target) and adds a `hygiene`
  lane (no binaries, home paths or credential-shaped strings in the tree),
  `clippy -D warnings` across feature sets, docs, MSRV and packaging, and a
  `wasm-test` lane that runs the test suite on `wasm32-wasip1` and
  `wasm32-wasip2` under wasmtime and on `wasm32-unknown-emscripten` under
  Node, where upstream only compiled for WASM; `security`
  (cargo-audit over both lockfiles, zizmor); `codeql`; gitleaks pre-commit
  hooks; renovate; issue templates; `AGENTS.md`, `SECURITY.md`,
  `CONTRIBUTORS.md`. Upstream's `tests.yml` and `release.yml` were replaced
  as duplicates of these. The Linux lanes run on `ubuntu-26.04` and
  `ubuntu-26.04-arm`, the current hosted images.
- The crate archive no longer carries the repository's CI, hook, fuzz and
  agent files, nor upstream's `.kiro/` design notes, which stay in the
  repository.
- `cargo xtask codegen check` holds the hot paths' compiled shape to
  `codegen/<target>.snap`: the inline assembly of each listed function, by
  mnemonic, and the count of instructions and calls the compiler generated
  around it. CI runs it on the pinned toolchain, on the MSRV and as a
  dependent crate builds the library (no LTO, default codegen units), on
  x86_64 and aarch64, for Linux and for Windows; `codegen-watch.yml` runs it
  weekly on beta and nightly. It also refuses an `asm!` scratch operand
  written `out(zmm_reg) _` anywhere in `src/`.
- Miri runs the suite for aarch64 as well as x86_64, where upstream's lane
  was x86_64 alone.

### Fixes taken from crc-fast's open pull requests

- `no_std` builds for x86_64 compile again: the AVX-512 tier imported
  `std::arch` rather than `core::arch` (crc-fast#57, reported by
  MuntasirSZN). From crc-fast#42 by netsbot; crc-fast#49 by onur-ozkan
  carries the same fix.
- A `crc-turbo` dependency is an ordinary Rust library again. The crate
  declared `cdylib` and `staticlib` crate types as well, which Cargo builds
  even for a dependency, and a `no_std` static library needs a panic handler
  the embedded application provides for itself. The C library, renamed
  `libcrc_turbo`, is now built by the unpublished `capi/` package; the
  Makefile builds and installs from there, and `make capi-test` runs a C smoke
  test against the static and the shared library. From crc-fast#49 by
  onur-ozkan, which dropped the extra crate types; the `capi/` package keeps
  the C library. `wasm-pack`, which packages only a `cdylib`, no longer
  builds the crate itself, so upstream's browser-package CI step is gone; a
  browser package wraps the crate in a `cdylib` crate of its own.
- The `ffi` feature enables `std`. The C functions use `std` throughout,
  so `--no-default-features --features ffi` did not compile. From
  crc-fast#48 by MggMuggins.
- The licence field is `(MIT OR Apache-2.0) AND Zlib`: `src/combine.rs`
  carries Mark Adler's Zlib-licensed `crccomb.c`, now as the reference its
  tests check against. The `capi/` package carries none of it and stays
  `MIT OR Apache-2.0`. From crc-fast#41 by musicinmybrain.

### Binary size

- New `generated-tables` feature: the built-in lookup tables (664 KiB for
  the fifty CRC-16, CRC-32 and CRC-64 algorithms it was added with, 1,048
  KiB for the seventy-four since 2.0.0) are generated on first use
  instead of stored, so a binary that picks its algorithm at run time no
  longer carries every table. With the fifty, on aarch64 a release build
  choosing among three algorithms shrinks from 1,062,560 to 385,584 bytes.
  The tables are those the stored ones were generated from, and a test checks every built-in algorithm against the
  generator either way. Requested in crc-fast#61 by jacobloveless, whose
  per-width table features this replaces with one feature that covers
  every algorithm a binary does not use, without a feature flag for each.
- On targets without an accelerated path (WebAssembly, and every
  architecture but x86, x86_64 and aarch64) each built-in algorithm has a
  calculator of its own that names its table, so a module using one
  algorithm links one table even without LTO: a `no_std` WebAssembly module
  computing CRC-64/NVME is 38 KiB, from 718 KiB (767 KiB to 56 KiB with
  `std`). Custom parameters without the `cache` feature no longer leak a
  table on every call, and their table and the `generated-tables` ones are
  built in place on the heap rather than on the stack. CI builds that module
  without LTO and fails above 64 KiB. From crc-fast#67 by Andres J Ruiz
  Torres, without its slice-by-16 loop.

### WebAssembly

- On WebAssembly, every CRC-16, CRC-32 and CRC-64 generator with a sparse
  multiple of the right shape (all but CRC-32/XFER and six of the seven
  CRC-64 generators) skips the tables for most of a long input, so 43 of
  those 50 algorithms are faster there, up to 4.3x for CRC-16/DNP at 64 KiB.
  See 1.11.1.
- A WebAssembly build with `simd128` enabled reduces long inputs by sparse
  multiples in 16-byte vectors first, for every built-in algorithm. See
  2.0.0.

### x86 and aarch64

- CRC-32/ISCSI follows a per-CPU plan below AVX-512, its fusion kernels
  take their shifts from compile-time tables on x86 and on aarch64's SHA3
  tier, the kernels below AVX-512 have an AVX2 build, and x86 buffers under
  4 KiB take a 256-bit short fold, one final reduction and independent tail
  folds, after the Linux kernel's and libdeflate's methods. The kernel is
  chosen once per process. See 1.11.1.
- On aarch64 Linux and Android, Arm Neoverse V2 (Graviton 4; `MIDR_EL1`
  implementer 0x41, part 0xd4f) takes its own CRC-32/ISCSI and
  CRC-32/ISO-HDLC plan under the SHA3 tier: fast-crc32's `neon_eor3_*_v4`
  and `*_v8` shapes in assembly, finished by the CRC32 instruction. See
  1.11.1.
- The built-in parameter sets `checksum` hands the kernels are aligned to
  512 bytes, so none spans a page and no key load is split across two. See
  1.11.1.
- The aarch64 PMULL tier's stream kernel writes each carry-less product and
  its XOR as one adjacent pair in assembly, as fast-crc32's `v3s4x2e_v2`
  does, where crc-fast has no such kernel. See 1.11.1.

### digest 0.11

- New `digest-0-11` feature: `Digest` implements digest 0.11's `DynDigest`
  as well as digest 0.10's, from one shared body. digest 0.10 stays the
  default because its `DynDigest` impl is reached under the default
  features (`std` enables `alloc`), so moving the default to 0.11 changes a
  trait a consumer already uses without opting in, which is a breaking
  change for 2.0, where it was made: see 2.0.0. The update itself is crc-fast#46 by xtqqczze, for
  crc-fast#44 by Nukesor; taking it as a second, opt-in implementation lets
  it ship in 1.11.

### Dependencies

- `spin` 0.10.1; 0.10.0 is yanked (crc-fast#52). From crc-fast#50 by
  xtqqczze.
- `crossbeam-epoch` 0.9.20 in the development lockfile, for RUSTSEC-2026-0204
  (crc-fast#53). From crc-fast#55 by xtqqczze.
- `rand` 0.10 for the tests and benches, and `rand` 0.9.5 under `proptest`,
  for RUSTSEC-2026-0097 (crc-fast#54). From crc-fast#48 by MggMuggins, which
  supersedes crc-fast#51 by xtqqczze. `rand` was never a dependency of the
  library itself.
- `cargo audit` is clean on the crate, `fuzz/` and `capi/` lockfiles.

### x86_64 performance

- A new `x86_64-avx2-vpclmulqdq` tier for CPUs that have 256-bit VPCLMULQDQ
  but no AVX-512 (AMD Zen 3; Intel Alder Lake through Arrow Lake, where
  AVX-512 is fused off), which crc-fast runs on its 128-bit SSE tier. It
  holds the SSE tier's eight 128-bit fold streams in four YMM registers, so
  each carry-less multiply folds two streams, and byte-reverses forward
  (non-reflected) CRCs within each 128-bit lane, so no load needs a
  lane-crossing permute. It reuses the existing fold keys and reduction, so
  it covers every built-in algorithm in both bit orders;
  CRC-32/ISCSI keeps its SSE4.2 fusion path. AVX-512 CPUs keep their tiers.
  A test forces the tier on any CPU that has it and checks every algorithm
  against the table-driven implementation from unaligned starts and a
  carried state. VPCLMULQDQ is now detected on its own rather than only
  under AVX-512VL. dcbtsla proposed the same tier to crc-fast in
  crc-fast#56, independently and earlier; the feature-detection model here
  (VPCLMULQDQ and AVX2 as separate flags) is taken from it.

- CRC-32/ISCSI on the tiers below AVX-512 takes its shift multipliers from
  tables built at compile time. crc-fast's fusion kernels work them out for
  every buffer by repeated squaring (`xnmodp`), which on a Xeon 6731E
  (Sierra Forest) cost about 90 cycles of a 264-byte checksum's 152 and
  about 270 of a 4 KiB one's 602. The SSE kernel is also a different shape,
  `v4x2s4x4` in fast-crc32's naming where crc-fast has `v4s3x3`, with its
  two halves sized in 32-byte units so that no more than 31 bytes of a
  pass are left to the CRC32 instruction alone; `v4s3x3` is kept for
  buffers over 3 MiB (128 KiB on Alder Lake's AVX2 build), where reading
  one place fewer at a time is worth more. Both are built twice, and on x86_64 CPUs with AVX2 the build with
  AVX2 enabled runs, whose VEX encoding was measured faster on every CPU
  timed. The aarch64 SHA3 tier's CRC-32/ISCSI and CRC-32/ISO-HDLC
  kernels for buffers from 2 KiB take theirs from tables too; the AVX-512
  fusion kernel still computes its shifts per buffer.
- Below AVX-512, CRC-32/ISCSI follows a plan chosen per CPU model: the
  plain CRC32 instruction loop runs up to 384 bytes (320 on AMD family
  0x19, 288 on family 0x17, 240 on Haswell, 199 on Intel's E-core parts
  and 159 there with the AVX2 build, 111 from a 16-byte aligned start),
  where crc-fast hands over to its kernel at 257 on every CPU, and on AMD
  family 0x19 the `x86_64-avx2-vpclmulqdq` tier's 256-bit fold takes
  buffers from 4 KiB instead of the fusion kernel.
- On Haswell, Zen 2, Zen 3, the AVX-512 PCLMULQDQ tier, Sapphire Rapids,
  Ice Lake, Zen 4 and Intel's E-core parts, a window of lengths past the
  CRC32 instruction's limit takes a kernel of carry-less folds alone
  (fast-crc32's `v4`; on the E-core parts from a 16-byte boundary, written
  as inline assembly in the shape gcc gives fast-crc32's `v4`, from 112
  bytes when the start is 16-byte aligned); on Zen 2 buffers from 32 KiB take three
  CRC32 streams alone (fast-crc32's `s3`). crc-fast has neither.
- On Intel's E-core parts on the `x86_64-avx2-vpclmulqdq` tier,
  CRC-32/ISO-HDLC from 256 bytes to 4 KiB takes the SSE tier's 128-bit
  fold in the AVX encoding, as libdeflate 1.19's `crc32_pclmul_avx` does
  on these parts, instead of this tier's 256-bit fold; crc-fast has the
  generic fold there.
- On the same parts and tier, every other algorithm takes the SSE tier's
  128-bit kernels from 128 bytes up to 64 KiB (its short path to 191
  bytes, then its fold in the AVX encoding), and from 64 KiB every
  algorithm but CRC-32/ISCSI runs the 256-bit fold with a software
  prefetch 4 KiB ahead. crc-fast's 256-bit tier (and this crate through
  1.11.1) runs its plain 256-bit fold throughout.
- On the same parts a CRC-32/ISO-HDLC `checksum` of 16 bytes up to 1 KiB
  is inline assembly following the compiled code of libdeflate 1.19's
  `crc32_pclmul_avx` (Eric Biggers, MIT; the file carries its notice).
  crc-fast has the generic fold there.
- On x86_64 CPUs with PCLMULQDQ and AVX but no VPCLMULQDQ, CRC-32/ISO-HDLC
  checksums of 16 bytes up to 1 KiB (up to 128 bytes on the
  `x86_64-avx512-pclmulqdq` tier) take the shape of libdeflate 1.19's
  `crc32_pclmul_avx` (reimplemented from it; no code is taken): one
  128-bit accumulator below 64 bytes, four from 64 bytes, folded four onto
  two and two onto one, with the coefficient pairs computed at compile
  time and checked equal to the generated keys. crc-fast has the generic
  fold there.
- The x86_64 build without the `std` feature compiles again: the short
  folds took a compile-time helper from a module that only exists with
  `std`. The break was never released.
- On Sapphire Rapids on the `x86_64-avx512-vpclmulqdq` tier,
  CRC-32/ISO-HDLC from 256 bytes to 16 KiB takes a cascade of 512-bit
  folds (four accumulators to 4 KiB, eight from there, then halving onto
  one) instead of this tier's own fold; crc-fast has the generic fold there.
- On Sapphire Rapids on the `x86_64-avx512-vpclmulqdq` tier, CRC-32/ISCSI
  past the short window takes fast-crc32's `v3x2` kernel at every length,
  as crc-fast and 1.11.0 do; other AVX-512 CPUs hand 4 KiB to 8 KiB (16 KiB
  on Ice Lake server parts) to the 512-bit fold.
- CRC-32/ISCSI buffers up to the plan's limit (256 bytes on the AVX-512
  tiers) are checksummed with the CRC32 instruction over unaligned words,
  written as inline assembly inside the caller on x86_64, ahead of the
  fusion kernel; crc-fast aligns first, a byte at a time, and so does this
  crate through 1.11.0. The entry is frame-free and tail-jumps to the
  plan, so its shape does not depend on the compiler version; crc-fast's
  is compiler-chosen.
- The fusion kernel for CRC-32/ISCSI, and on aarch64 for CRC-32/ISO-HDLC,
  is chosen once per process: on x86 kept as a function pointer, on aarch64
  as one byte ahead of direct calls. crc-fast, and this crate through
  1.11.0, ran feature detection on every checksum call: up to four atomic
  loads before the first byte.

- AVX-512 tiers: the two 512-bit registers a fold ends with are reduced to
  128 bits in one step with per-lane generated keys; on the
  `x86_64-avx512-vpclmulqdq` tier 192 to 255 bytes fold their first 64
  bytes 128 bytes on before that step, and folds from 64 KiB start at a
  64-byte boundary; and CRC-32/ISCSI has a kernel of four 512-bit folding
  streams beside five CRC32-instruction streams, selected by CPU model and
  length.
- x86: CRC-32/ISO-HDLC from 128 bytes to 4 KiB has an entry of its own on
  every tier; on the `x86-sse-pclmulqdq`, `x86_64-sse-pclmulqdq` and
  `x86_64-avx512-pclmulqdq` tiers it loads its fold keys rather than
  building them in general registers.
- x86, the 256- and 512-bit VPCLMULQDQ tiers: a buffer of whole 128-byte
  blocks goes from the fold straight to the final reduction, as fast-crc32's
  generated `v4` kernel does, without a jump on the count of blocks left.
- x86: buffers of 16 to 255 bytes (16 to 127 on the 256- and 512-bit
  tiers) are folded by inline assembly, one straight-line arm per number of
  16-byte blocks with each block folded onto the last across its own
  distance, so that their shape does not depend on the compiler; crc-fast
  folds them in a chain of compiled intrinsics. CRC-32/ISO-HDLC has a
  checksum entry per tier with that assembly in line, and on the
  `x86_64-avx2-vpclmulqdq` and `x86_64-avx512-vpclmulqdq` tiers its
  checksum folds 64 to 255 and 64 to 127 bytes at 256 and 512 bits, the
  shape of libdeflate's.

- Every architecture: 32 to 255 bytes, the generic fold no longer runs its
  16-byte blocks as one chain of dependent multiplies. Each of the last
  seven blocks is folded straight onto the last with the generated key for
  its distance, so those multiplies run side by side, the method of the
  Linux kernel's x86 CRC template (Eric Biggers); no kernel code is taken.

- x86_64, Ice Lake server (family 6, models 0x6a and 0x6c): CRC-32/ISO-HDLC
  `checksum` folds 1024 to 4095 bytes with fast-crc32's
  `avx512_vpclmulqdq_crc32_v4` loop (Corsix, MIT) in inline assembly, in
  the instruction order gcc gives that kernel: the four low products, the
  pointer step, the four high products, then the four three-way XORs with
  the loads. crc-fast and the generic 512-bit tier interleave the low
  product, high product and XOR of each accumulator. Other CPUs on the
  tier, Sapphire Rapids among them, keep their path.
- x86_64, AMD family 0x17 (Zen, Zen+, Zen 2) on the SSE PCLMULQDQ tier with
  AVX: CRC-32/ISO-HDLC `checksum` runs libdeflate's `crc32_pclmul_avx`
  entry (Eric Biggers, MIT) for 16 to 1023 bytes, the entry the 512-bit
  tier already takes, built without VPCLMULQDQ.

### aarch64 performance

- CRC-32/ISCSI and CRC-32/ISO-HDLC run fast-crc32's `v4` fold from 64
  bytes and `v8` from 256, without first aligning the buffer, where crc-fast
  runs `v12e_v1` from 128 bytes, aligning first; from 2 KiB the PMULL tier
  runs `v3s4x2e_v2` in place of `v12e_v1`, and the SHA3 tier crc-fast's
  `v9s3x2e_s3` (from 1 KiB there) with its shift multipliers from
  compile-time tables. On
  Apple's cores each multiply and the XOR that takes its result are written
  as a pair the core fuses, the SHA3 kernel's main loop included, where the
  three-way XOR crc-fast uses there keeps the core from fusing either.
- Off Apple, CRC-32/ISCSI and CRC-32/ISO-HDLC run the CRC32 instruction
  loop below 80 bytes on the SHA3 tier, and below 1 KiB on the PMULL tier,
  which then runs `v3s4x2e_v2` from 1 KiB rather than 2 KiB; the stream
  kernels finish their remainder with the same loop, and `v9s3x2e_s3`
  issues every multiply before its three-way XORs, as crc-fast does.
  Below 64 bytes every tier calls a copy of the loop without its 64-byte
  block step, so that the compiler fits each copy to its length range.
- On aarch64 Linux and Android those loops (below 64 bytes; on the SHA3
  tier below 96 bytes, on the PMULL tier below 1 KiB) and the SHA3 tier's
  four-lane fold (96 to 255 bytes) are assembly shipped in the crate, so
  every consumer's compiler builds the same instructions at the same
  64-byte alignment. The compiled loops and fold stay as the other targets'
  path and as the tests' reference.
- `checksum` naming CRC-32/ISCSI or CRC-32/ISO-HDLC is that algorithm's
  entry point inlined, not a match over every algorithm.
- On aarch64 every CRC-32/ISCSI and CRC-32/ISO-HDLC kernel applies the
  final XOR itself, as fast-crc32's kernels apply their complement, so the
  inlined entry point ends in a jump to the kernel with no frame around it.
- The other algorithms fold a buffer from 128 bytes to 64 KiB (256 KiB on
  Apple) from wherever it starts and reduce it once, where crc-fast folds
  the bytes before and after an aligned middle separately. That fold is
  kept out of line, compiled once per bit order; buffers under 128 bytes
  run crc-fast's code inlined in the tier's entry point. The 128-byte fold
  loops, this one and the aligned one, step a pointer to the end with one
  add and one compare, and a forward (not reflected) algorithm reverses
  each block's bytes with one `TBL`, where crc-fast's loop compiles to a
  `REV64` and an `EXT`.

### 32-bit ARM

- On ARMv7 Linux and Android with the `std` feature, a tier is chosen at run
  time from `AT_HWCAP` and `AT_HWCAP2`; upstream runs the tables there.
  `arm-neon-pmull-crc` runs CRC-32/ISO-HDLC and CRC-32/ISCSI on three CRC32
  instruction streams or four PMULL lanes by length, and every other
  reflected or forward CRC on a PMULL fold.
  `arm-neon-pmull` runs the fold for every width, and `arm-scalar-crc` runs
  the CRC32 instructions for the two CRC-32 variants. A CPU with none of
  these keeps the tables. The kernels are whole routines in assembly and
  build in ARM and Thumb-2 mode. From 2.0.0 they build without `std` as
  well, on little-endian ARMv7-A, ARMv7-R and ARMv8-R targets.

### `no_std`

- A build without `std` runs the kernels a `std` build runs on x86, x86_64,
  aarch64 and 32-bit ARM, the CRC-32/ISCSI and CRC-32/ISO-HDLC fusion
  kernels and the Neoverse V2 plan included. On x86 and x86_64 targets with
  SSE2 it finds the CPU's features at run time with CPUID, and on aarch64
  and 32-bit ARM Linux and Android from `/proc/self/auxv`, read with direct
  system calls, or with libc's `getauxval` under the `getauxval` feature.
  On aarch64 Linux and Android it reads the first CPU's `MIDR_EL1` from
  sysfs with direct system calls. crc-fast compiles the
  fusion kernels only with `std`, and without it selects a tier from the
  features the build enabled alone. A caller that knows its CPU can name the
  features with `assume_cpu_features`. CI runs the unit tests without `std`
  on x86_64, 32-bit x86 and aarch64. See 2.0.0.
- The soft-float targets `x86_64-unknown-none` and `x86_64-unknown-uefi`
  build, without the SIMD kernels and on the table path. crc-fast compiles
  the kernels for them, and the compiler cannot generate that code even with
  the AVX-512 import below corrected. See 2.0.0.

### Tier selection

- The `CRC_TURBO_TIER` environment variable (exported as `TIER_ENV`, `std`
  only) pins the tier to a target string such as `x86_64-sse-pclmulqdq`, to
  compare tiers on one binary. It never selects a tier the CPU cannot run.
  An integration test runs the CLI tools under every tier string and checks
  the check values and the selection rule.
- Forcing the software tier on an aarch64 CPU with PMULL no longer panics.
- The pin covers the CRC-32/ISCSI and CRC-32/ISO-HDLC fusion kernels, which
  chose their form from the CPU alone: `x86_64-sse-pclmulqdq` or
  `x86_64-avx2-vpclmulqdq` on an AVX-512 part now runs the SSE kernel, and
  `aarch64-neon-pmull` on a CPU with SHA3 the PMULL kernel. A test hashes a
  64 KiB buffer under every tier against the software tier, so every fold
  and fusion kernel a tier can reach is compared, not only the 9-byte check
  string.

### Fixes found in the pre-release review

- The C library no longer aborts the process on a caller-supplied value.
  A custom algorithm variant passed to a function that takes an algorithm
  alone (`crc_turbo_checksum`, `crc_turbo_digest_new`, …) sets the new
  `UnsupportedAlgorithm` error and returns 0 or NULL instead of panicking
  across the FFI boundary; a `CrcTurboParams` with a width other than 16,
  32 or 64 is rejected with `UnsupportedWidth` before it reaches the
  library, and `crc_turbo_get_custom_params` returns keyless parameters for
  such a width instead of panicking. Width 16, which the library supports,
  is no longer reported as unsupported.
- Two undefined-behaviour paths in the C library are closed: the key array
  of a `CrcTurboParams` was turned into a slice of `key_count` elements
  before the count was checked, and `crc_turbo_digest_combine` with the
  same handle twice held a mutable and a shared reference to one digest.
  The key pointer is also checked for alignment.
- `crc_turbo_error_message` returns the static strings it documents rather
  than leaking a copy per call, and the new `crc_turbo_free_string` releases
  the string `crc_turbo_get_calculator_target` allocates.
- The aarch64 CRC-32 EOR3 kernels computed their loop limit as an address
  before the buffer when the input was under 384 bytes, which Miri reports
  as undefined behaviour (the address was compared, never read). It is
  wrapping arithmetic now. Upstream's Miri lane runs on x86_64 only, so it
  never saw this.
- The combine field asserts a supported width (5, 8, 16, 31, 32 or 64), as
  its documentation says, instead of accepting any width from 16 to 64.
- `checksum_combine` masks both checksums to the CRC width; crc-fast 1.10
  passed stray high bits of a malformed `checksum2` through. Catalogued
  inputs are unaffected.
- The carry-less multiply behind the combine operator lives in
  `src/arch/clmul.rs`, reached through a token that only detection builds,
  so `src/combine.rs` holds no `unsafe`.
- `make capi-test` and the other non-install targets run on macOS without
  `DESTDIR`; only `make install` requires it.
- The crate archive no longer carries the `Makefile` and `docs/`, which
  refer to the repository's `capi/` package.
- `cargo xtask release --publish` refuses `--skip-tests` and a HEAD that is
  not on `origin/main`.
- The CLI test that asserted a measured duration of one second asserts only
  that the duration is printed. The CLI tests run the built `checksum`
  binary rather than a nested `cargo run`, which re-linked it under
  concurrent tests and killed the siblings executing it. Where the target has
  a runner (`CARGO_TARGET_<TRIPLE>_RUNNER`, as under `cross test` on the
  PowerPC lanes, where the binary is of a foreign architecture), the tests
  run the binary through it. The tier pin test checks that every tier below
  the detected one is selected when pinned, not merely accepted.
- A `CrcTurboParams` with `refin` differing from `refout` is rejected with
  the new `MismatchedReflection` error. It reached an assertion in the
  combine field, which aborted the process, and the plain checksum ignored
  `refout`.
- Custom reflected CRC-32 and CRC-64 parameters start from the reflected
  `init`, as the Rocksoft model says and as the CRC-16 path already did.
  crc-fast reversed the init for width 16 only, so a reflected 32- or
  64-bit custom CRC whose init is not a bit palindrome checksummed wrongly;
  no catalogued CRC of those widths is affected, as they all start from 0
  or all ones.
- The aarch64 CRC-32/ISCSI and CRC-32/ISO-HDLC fusion kernels, which use
  the CRC32 instructions, run only on a CPU that reports the `crc`
  extension; it is optional on ARMv8.0 and crc-fast never checked it.
- The AVX-512 tiers also require AVX512BW, which their byte shuffles use.
  From 1.11.1 the `no_std` build's compile-time detection requires it too;
  in 1.11.0 only the runtime detection of `std` builds did. From 2.0.0 they
  require AVX512F as well.
- `CRC_TURBO_TIER=x86_64-avx512-pclmulqdq` on a part with VPCLMULQDQ holds
  CRC-32/ISCSI to the PCLMULQDQ kernel; the kernel re-detected VPCLMULQDQ
  and ran the wider one.
- `.gitleaks.toml` extends the default rule set; a config without
  `[extend]` has no rules at all, so the pre-commit scan could never find
  a secret. The hook also fails closed when `git diff --cached` fails.
- crc-fast#64 by GiorgioRegni, filed the day before that review, reports
  the aarch64 `crc` and AVX512BW gaps above and two more, also fixed: the
  AVX-512 CRC-32/ISCSI kernel folded the initial CRC in through
  `_mm512_castsi128_si512`, whose upper 384 bits the intrinsic leaves
  undefined (the compiler zeroed them, so no result was wrong); it is now
  `_mm512_zextsi128_si512`, which defines them as zero. And the tests it
  asked for exist: every built-in algorithm against the `crc` crate from
  every start offset within a cache line, inputs that end exactly at an
  unmapped page and inputs that start exactly after one (a read outside
  the input faults the test), and a digest split at every point of 3,000
  bytes.

### Errors

- Misuse no longer has to panic. New `CrcError` (`UnsupportedWidth`,
  `MismatchedReflection`, `MissingParams`), with fallible forms of every
  entry point that could panic on its arguments: `CrcParams::try_new`,
  `try_checksum`, `Digest::try_new`, `Digest::try_new_with_init_state`,
  `CrcCombine::try_new` and `CrcCombine::try_new_with_params`. The
  existing functions keep their signatures and now document their panics,
  which carry the same messages. `CrcAlgorithm` derives `Eq` and `Hash`.
  Requested in crc-fast#37 by dengyt2018 for `no_std` callers; the error
  type is hand-written rather than `thiserror`'s, so the library gains no
  dependency.

### Combine

- `checksum_combine` and `checksum_combine_with_params` compute the shift
  as a power of x modulo the polynomial with a carry-less multiply
  (PCLMULQDQ on x86_64, PMULL on aarch64, a portable shift-and-add
  elsewhere), in place of crc-fast's GF(2) matrix squaring. Each built-in
  algorithm keeps a table of x^(2^k), built on its first combine, so a
  combine costs one multiply per set bit of the length, as zlib's
  `crc32_combine` does; custom parameters use square-and-multiply. The
  table needs `std`, or `alloc` on aarch64 and x86. The results are
  bit-identical; the old matrix code is kept as the test oracle. On an
  Apple M-series core, one combine of a CRC-32/ISO-HDLC over a 1 MiB second
  part drops from 12.5 µs to 12 ns, and CRC-64/NVME from 81.7 µs to 13 ns.
  The gain ranges from 18x for a CRC-16 over 1 byte to 6,300x for a CRC-64
  over 1 MiB. The field arithmetic is from crc-fast#60 by dcbtsla. That
  pull request's per-polynomial key tables and its new `CrcParams` field
  are not taken: the field would be a breaking change to a struct
  consumers build by hand, and the tables add several kilobytes that
  crc-fast#61 asks to shrink.
- New `CrcCombine`, a combine operator for one algorithm and one length,
  built once with `CrcCombine::new` or `CrcCombine::new_with_params`. Each
  `combine` is then one field multiply, about 2 ns. `uncombine` runs it
  backwards: from the CRC of `A ‖ B` and the CRC of `B`, it returns the CRC
  of `A`. `zeros` returns the CRC of that many zero bytes.
- New `checksum_zeros` and `checksum_zeros_with_params`: the CRC of `len`
  zero bytes in O(log len), without touching memory.

### Errors returned and memory bounded

- `checksum_file` and `checksum_file_with_params` return a read error
  instead of the checksum of the bytes read before it, retry an interrupted
  read, reject a `chunk_size` of `Some(0)` with `InvalidInput`, and clamp
  the read buffer to 64 MiB.
- `CrcParams::try_new` rejects a polynomial with bits at or above its width
  (`CrcError::PolyOutsideWidth`); `CrcParams::new` panics on it, and
  `crc_turbo_get_custom_params` returns keyless parameters with the
  `PolyOutsideWidth` C error.
- The process-wide caches of custom parameters are bounded: folding keys,
  software tables (keyed by polynomial and bit order alone) and the key sets
  the C library hands out. The C library no longer keeps a copy of each
  name passed to `crc_turbo_get_custom_params`.
- Custom parameters work in a build without `alloc`, where crc-fast
  panicked.
- `Digest::combine` and `Digest::update` wrap the byte count instead of
  overflowing, a digest whose count wrapped still combines correctly, and
  the public table generators assert their width.
- Bits of an initial value or an `xorout` at or above the CRC's width are
  ignored, a custom reflected CRC-64 without an `x^0` term and every CRC on
  big-endian aarch64 take the table path, and the C library rejects a length
  above `PTRDIFF_MAX` with its `LengthTooLarge` error. See 2.0.1.

### Checksum CLI

- `checksum` masks its result to the algorithm's width, prints lower-case
  hex padded to that width (`0x0376e6e7`, `0x0ce9e46c`), and adds
  `--format base64` over the big-endian checksum bytes (RFC 4648). New
  `params_for_algorithm` and `width_for_algorithm` expose the catalogue
  metadata the formatting uses. Requested in crc-fast#45 by MrCreosote;
  implemented in the crc-fast-rust fork. See 2.0.0.

### CRC-5, CRC-8 and CRC-31

- All catalogued variants of CRC-5, CRC-8 and CRC-31 are supported, with
  custom parameters for widths 5, 8, 16, 31, 32 and 64. They run in 32-bit
  space on the folding kernels of every x86, x86_64 and aarch64 tier and on
  32-bit ARM's PMULL fold, on a reduction of their own on WebAssembly with
  `simd128`, and on the tables elsewhere; `CrcAlgorithm`, the C enum and the
  C header gain their variants, and `checksum_combine`, `CrcCombine` and
  `Digest` handle the narrow widths. By MuntasirSZN. See 2.0.0.
- They sit behind the `narrow-widths` feature, which is not a default
  feature, so a build that does not ask for it carries none of their code or
  tables.
- `CrcAlgorithm` is `#[non_exhaustive]`, which it is not in crc-fast: a
  `match` on it needs a wildcard arm. It has no `Crc32Custom` or
  `Crc64Custom`, which crc-fast deprecated for `CrcCustom`. See 2.0.0.
- The default features are `std` alone, where crc-fast's are `std`,
  `panic-handler` and `ffi`, and a default build has no dependencies: the
  `digest` traits are the `digest` (0.11) and `digest-0-10` features, where
  crc-fast's `alloc` brings digest 0.10, and `spin` is a dependency only of
  a build with `cache` and without `std`. crc-fast's deprecated
  `vpclmulqdq` and `optimize_crc32_*` features are removed. See 2.0.0.
- The `arch` module, public in crc-fast, is private, and `CrcParams` and
  `CrcKeysStorage` are `#[non_exhaustive]`, with `CrcParams::with_keys` for
  a constant where crc-fast takes a struct literal. See 2.0.0.

## 2.0.1 - 2027-01-01

Fixes to checksums at the edges of the supported input, and to what the C
library accepts. The Rust API is unchanged.

### Fixed

- `Digest` counts past 2^64 bytes. `Digest::update` wraps the count
  `get_amount` reports instead of panicking in a build with overflow checks,
  and a digest whose count has wrapped combines correctly as the second
  operand of `Digest::combine`.
- A custom reflected CRC-64 whose polynomial has no `x^0` term gives the
  same result on every CPU. It takes the table path; the accelerated tiers
  represent only polynomials that have that term. No built-in algorithm is
  affected.
- Bits of an initial value at or above the CRC's width are ignored, in
  `CrcParams::new`, `try_new` and `with_keys` for forward CRCs and in
  `Digest::new_with_init_state` and `try_new_with_init_state`.
  `CrcParams::init` keeps the value given.
- Bits of an `xorout` at or above the CRC's width are ignored, in
  `CrcParams::new`, `try_new` and `with_keys` and in the C library's
  parameters, and `CrcParams::xorout` holds the value without them. A
  checksum read from a digest is then the same before and after
  `Digest::combine`.
- CRC-32/ISCSI on 32-bit x86 is correct for buffers long enough that the
  kernel joins partial CRCs across 512 MiB or more.
- Big-endian aarch64 takes the table path. The aarch64 kernels read their
  input in little-endian order.
- The 32-bit ARM PMULL kernels for CRC-32/ISO-HDLC and CRC-32/ISCSI finish
  the end of a buffer with aligned word and halfword loads.
- `Write::write_vectored` for `Digest` stops before the first buffer that
  would take its total past `usize::MAX`, and returns the count of the bytes
  it hashed.

### C library

- Every function that takes a pointer and a length checks it against `PTRDIFF_MAX` before
  reading. A longer one sets the new error `LengthTooLarge` (12) and returns
  the function's failure value; `crc_turbo_digest_update` leaves the digest
  as it was.

## 2.0.0 - 2026-12-24

A major version. A default build has the `std` feature only and no
dependencies: the `digest` traits, the C functions and the panic handler are
features to ask for. `CrcAlgorithm` is `#[non_exhaustive]`, and the
deprecated variants and features are removed. See "Changed with and without
`std`" for each change and what a consumer does about it.

A build without `std` runs the same kernels as a `std` build on x86, x86_64,
aarch64 and 32-bit ARM. Which tier and kernel a `std` build selects is
unchanged, except that the AVX-512 tiers now require AVX512F to be reported.

### Added

- CRC-5, CRC-8 and CRC-31 support: all 24 catalogued variants (3 CRC-5,
  20 CRC-8, CRC-31/PHILIPS) are built in, and custom parameters accept
  widths 5, 8, 16, 31, 32 and 64. The new widths run in 32-bit space on the
  existing folding kernels of every x86, x86_64 and aarch64 tier and on
  32-bit ARM's PMULL fold, on the WebAssembly `simd128` reduction below, and
  on the tables elsewhere. `CrcAlgorithm`, `CrcTurboAlgorithm` and the C
  header gain the variants; `checksum_combine`, `CrcCombine` and `Digest`
  (with `output_size` rounded up to whole bytes) support them. The software
  tables grow from fifty algorithms (664 KiB) to seventy-four (1,048 KiB).
  Contributed by MuntasirSZN, from their own fork of crc-fast.
- New `narrow-widths` feature, which `ffi` enables too: the CRC-5, CRC-8 and
  CRC-31 algorithms and custom parameters of those widths. It is not a
  default feature: a build without it has the algorithms and widths of
  1.13.0 and compiles none of the narrow widths' `CrcAlgorithm` variants,
  kernels and tables (384 KiB of stored tables); `CrcParams::try_new`
  returns `UnsupportedWidth` for 5, 8 and 31 there.
- `params_for_algorithm` and `width_for_algorithm` return an algorithm's
  catalogue parameters and width in bits; `try_params_for_algorithm` and
  `try_width_for_algorithm` return `MissingParams` for the `Custom`
  algorithms, where those panic.
- `checksum --format base64` prints the checksum's big-endian bytes in
  standard RFC 4648 Base64. Hex output is now masked to the algorithm's
  width and zero-padded to whole hex digits (`0x0376e6e7` for CRC-32/MPEG-2,
  `0x19` for CRC-5/USB); decimal output is masked too. Requested in
  crc-fast#45 by MrCreosote; by MuntasirSZN.
- `assume_cpu_features` and `CpuFeatures`, for callers that know what their
  CPU has where the crate cannot find out, such as a kernel or firmware. The
  function is `unsafe`: the caller asserts that the CPU has the features and
  that code computing a CRC may use the vector registers. The features are
  added to those detection finds, with or without `std`. The call belongs
  before the first CRC is computed: a later one may have no effect or reach
  only some algorithms. Each `CpuFeatures` constant names one feature and not
  the ones it builds on, so a caller lists every feature the tier needs. On
  architectures other than aarch64, 32-bit ARM, x86 and x86_64, on Cortex-M,
  on big-endian 32-bit ARM and on soft-float x86, x86_64 and aarch64 targets
  the call does nothing.
- `CpuFeatures::from_id_aa64isar0` (AArch64) and `CpuFeatures::from_id_isar5`
  (AArch32) turn the value of `ID_AA64ISAR0_EL1` or `ID_ISAR5`, read by the
  caller, into a `CpuFeatures`.
- The `getauxval` feature: without `std`, on Linux and Android, aarch64 and
  32-bit ARM read the CPU's features with libc's `getauxval` instead of from
  `/proc/self/auxv`. It is for programs that run where `/proc` is not
  available, and the final program must link libc. With `std` it changes
  nothing.
- A 128-bit reduction for WebAssembly builds that enable `simd128`
  (`-C target-feature=+simd128`). Raising a sparse multiple of the generator
  to a power of two scales its offsets to whole bytes, so each 16-byte vector
  is XORed onto later ones with no shifts, the same way in both bit orders.
  It covers every built-in algorithm, and custom parameters with one of
  their generators:
  - the 44 whose generator has a sparse multiple of at most five offsets and
    degree 320, from 2 KiB (8 KiB for the four CRC-16 generators whose
    multiple has one offset);
  - the CRC-5, CRC-8 and CRC-31 algorithms, from 512 bytes (CRC-31 from
    1 KiB);
  - the other six CRC-64 algorithms, from 3 KiB (CRC-64/REDIS from 4 KiB),
    by multiples of eight terms and a degree of 1403 to 2877.

  What a reduction leaves goes to one at a smaller scale when that takes it,
  then to the path a build without `simd128` uses, and that build is
  unchanged. Under wasmtime on Apple silicon, 1 MiB inputs ran at these
  multiples of the speed of a build without `simd128`: CRC-32/ISO-HDLC 2.9x,
  CRC-32/ISCSI 3.6x, CRC-16/ARC 4.2x, CRC-64/GO-ISO 4.2x, CRC-64/XZ 5.9x,
  CRC-64/NVME 6.0x, CRC-31/PHILIPS 6.5x, CRC-8/SMBUS 16x and CRC-5/USB 21x.
  The module for CRC-64/NVME alone is 41 KB with `simd128` and 39 KB
  without.

### Changed with and without `std`

- The default features are `std` alone, where they were `std`,
  `panic-handler` and `ffi`. A consumer that calls the C functions from the
  Rust crate adds `ffi`, and one that builds the library alone without `std`
  adds `panic-handler`; `capi/` enables `ffi` itself.
- The `digest` traits are behind features of their own, where `alloc`, and
  so `std`, brought digest 0.10's: `digest` implements digest 0.11's
  `DynDigest` for `Digest` and `digest-0-10` implements digest 0.10's. The
  `digest-0-11` feature is gone. A consumer that uses `Digest` through
  digest 0.10's traits adds `digest-0-10`; one that named `digest-0-11`
  names `digest`.
- No build depends on `spin` except one with `cache` and without `std`,
  which keeps it for the cache's locks beside `hashbrown`. It was a
  dependency of every build for x86, x86_64 and aarch64, though only a
  build without `std` used it. Those builds now make their one-time values
  (the CPU's features, the kernels chosen for it and the tables of
  `generated-tables` and checksum combining) in a cell of this crate's own.
- The `Crc32Custom` and `Crc64Custom` variants of `CrcAlgorithm`, deprecated
  since 1.9.0, are removed; `CrcCustom` is the one custom variant. The
  variants declared after them have new numbers. The C enum keeps both
  names and every value.
- The features `vpclmulqdq` and `optimize_crc32_*`, deprecated and without
  effect, are removed.
- The `arch` module is private. It held the per-tier kernel types, which
  implement a private trait and could not be used from outside, and the
  table generators of the `generate-tables` tool.
- `CrcParams` and `CrcKeysStorage` are `#[non_exhaustive]`: a `CrcParams` is
  built by `CrcParams::new`, `CrcParams::try_new` or the new `const`
  `CrcParams::with_keys`, not by a struct literal, and its fields are read
  as before. `with_keys` takes folding keys generated earlier, so custom
  parameters can be a constant; `get-custom-params` prints a call to it,
  where it printed a struct literal that named a private function and left
  a field out. `CrcKeysStorage::to_keys_array_23` is `const`.
- `CrcAlgorithm` is `#[non_exhaustive]` and has 24 more variants, declared
  after the existing ones, which keep their numbers. A `match` on it outside
  this crate needs a wildcard arm, and later additions will not break one
  that has it.
- Custom parameters of width 5, 8 or 31 are accepted, where
  `CrcParams::try_new` returned `UnsupportedWidth` and `CrcParams::new`
  panicked.
- The `get-custom-params` tool prints `CrcAlgorithm::CrcCustom` for every
  width, and rejects a width above 255 instead of truncating it.
- The `x86_64-avx512-pclmulqdq` and `x86_64-avx512-vpclmulqdq` tiers are
  selected only when AVX512F is reported as well as AVX512VL and AVX512BW.
  Only the last two were checked. Where a hypervisor masks AVX512F alone, the
  tier is now `x86_64-avx2-vpclmulqdq` or `x86_64-sse-pclmulqdq`. 32-bit x86
  has no AVX-512 tier and is unchanged.
- Big-endian 32-bit ARM takes the table path. The 32-bit ARM kernels read
  their input in little-endian order, and a `std` build on Linux selected
  them there.
- The crate has a build script. It has no dependencies and sets the `cfg`s
  under which the x86, x86_64, aarch64 and 32-bit ARM kernels are compiled,
  from the target's name, architecture, operating system, byte order,
  features and atomics, and the build's compiler flags.

### Changed without `std`

- On x86 and x86_64 targets with SSE2, the CPU's features are read at run
  time from CPUID and `XCR0`, so an AVX tier is selected only where the
  operating system saves its registers. PCLMULQDQ and the AVX and AVX-512
  features are reported only with the features they build on, so one left
  visible by a hypervisor that masks another it needs is not used. The
  tier came from the features the build enabled, which on a default x86_64
  build meant the tables. 32-bit x86 with SSE2 (`i686`) selects
  `x86-avx2-vpclmulqdq` where the CPU has AVX2 and VPCLMULQDQ, with or
  without AVX-512, and `x86-sse-pclmulqdq` where it has SSE4.1 and
  PCLMULQDQ alone. 32-bit x86 without SSE2 (`i586`) still uses only the
  features the build enables, and those named with `assume_cpu_features`.
- CRC-32/ISCSI on x86, x86_64 and aarch64, and CRC-32/ISO-HDLC on aarch64,
  run their fusion kernels where the CPU has the CRC32 instructions. They ran
  the tier's generic fold.
- The x86_64 plans chosen by CPU model (Intel's E-core parts, Sapphire
  Rapids, Ice Lake server and AMD family 0x17) apply. On 32-bit x86,
  Intel's E-core parts take their CRC-32/ISO-HDLC entry.
- On aarch64 and 32-bit ARM Linux and Android, the CPU's features are read
  at run time from `/proc/self/auxv`. The crate opens, reads and closes the
  file with direct system calls, without libc, when the tier is chosen: once
  for the process, except that threads computing the first CRC at the same
  time on 32-bit ARM may each read it. An aarch64 build that enables `aes`,
  `crc` and `sha3` does not open it. Where the file cannot be opened or
  read, as in a sandbox that refuses it, the features the build enables and
  those named with `assume_cpu_features` stay in effect.
- The CRC-32/ISCSI and CRC-32/ISO-HDLC plan for Arm Neoverse V2 applies on
  aarch64 Linux and Android. The first CRC of either kind reads the first
  CPU's `MIDR_EL1` from sysfs with direct system calls, without libc and
  whichever features the build enables, `getauxval` included. Threads
  computing that first CRC at the same time may each read it. Where the file
  cannot be opened or read, the tier's general plan runs. On other systems
  the core is unknown with or without `std`.
- aarch64 on other systems selects its tier from the features the build
  enables, as before, and from `assume_cpu_features`. The `CRC_TURBO_TIER`
  pin still needs `std`.
- The 32-bit ARM tiers (`arm-neon-pmull-crc`, `arm-neon-pmull` and
  `arm-scalar-crc`) build on little-endian ARMv7-A, ARMv7-R and ARMv8-R
  targets, selected from `assume_cpu_features`, where `CpuFeatures::AES`
  means NEON with PMULL and `CpuFeatures::CRC` the CRC32 instructions, and
  on Linux and Android from the CPU. They needed `std`. Cortex-M, which has
  neither, keeps the tables.
- `aarch64-unknown-none-softfloat` takes the table path with no SIMD kernels
  compiled.

### Fixed

- The crate builds for `x86_64-unknown-none` and the UEFI targets
  `x86_64-unknown-uefi` and `i686-unknown-uefi`. These are soft-float
  targets, whose code may not use the vector registers, and the compiler
  stopped with an error while generating the SIMD kernels, whichever CPU
  features the build enabled. The kernels are now left out and every CRC
  takes the table path.

### Tests

- The unit tests build and run without the `std` feature, and CI runs them
  that way on Linux and macOS, on x86_64 and aarch64, and on 32-bit x86
  Linux. aarch64 Linux runs them twice: with the CPU's features read at run
  time, and with AES and CRC enabled by the build. The `no_std` lane also
  covers `x86_64-unknown-none`, `x86_64-unknown-uefi`,
  `aarch64-unknown-none-softfloat`, `aarch64-unknown-none`, with and without
  the features of its SHA3 tier, `armv7a-none-eabi`, `armv7r-none-eabihf`
  and `armv8r-none-eabihf`, and the `getauxval` feature on 32-bit ARM and
  aarch64 Linux. It builds every target, in debug and in release without
  LTO, where it only checked them, so an error in code generation fails it.
  The MSRV lane checks the x86_64 and aarch64 kernels without `std`.
- CI runs the suite for 32-bit ARM, with and without `std`, as
  `armv7-unknown-linux-musleabihf` binaries in QEMU. The
  32-bit ARM tiers were built in CI and not run.

## 1.13.1 - 2026-12-16

### Added

- 32-bit x86 selects the AVX2 and VPCLMULQDQ tier, the E-core
  CRC-32/ISO-HDLC entry and the AVX2 CRC-32C kernels on CPUs that have them,
  and uses the CRC32 instruction for short CRC-32C inputs. The tier reports
  as `x86-avx2-vpclmulqdq` there. AVX-512 tiers remain x86-64 only.

## 1.13.0 - 2026-12-16

32-bit ARM gains accelerated tiers. Every other target is unchanged.

### Added

- On ARMv7 Linux and Android with the `std` feature, the tier is chosen at
  run time from `AT_HWCAP` and `AT_HWCAP2`:
  - `arm-neon-pmull-crc` (NEON, PMULL and CRC32): CRC-32/ISO-HDLC and
    CRC-32/ISCSI run three CRC32 instruction streams or four PMULL lanes by
    length; every other reflected or forward CRC-16, CRC-32 and CRC-64 runs
    a PMULL fold.
  - `arm-neon-pmull` (NEON and PMULL): the PMULL fold for every width.
  - `arm-scalar-crc` (CRC32 only): the CRC32 instructions for CRC-32/ISO-HDLC
    and CRC-32/ISCSI, the tables for the rest.
  A CPU with none of these, and a build without `std`, keep the tables.
- `CRC_TURBO_TIER` accepts the three names above, and `arch-check` reports
  them.
- `checksum_combine` multiplies with PMULL on the two PMULL tiers.
- The C library builds for 32-bit ARM.

## 1.12.0 - 2026-11-25

Custom parameters, file checksums and the C library return errors where
they panicked or returned a wrong value, and the caches that grow with
distinct custom parameters are bounded. The kernels and tier dispatch are
unchanged.

### Behaviour changes

- `checksum_file` and `checksum_file_with_params` return the error of a
  failed read. They returned `Ok` with the checksum of the bytes read before
  it. A read that fails with `ErrorKind::Interrupted` is retried. The C
  functions `crc_turbo_checksum_file` and
  `crc_turbo_checksum_file_with_params` report such a failure as `IoError`.
- `chunk_size: Some(0)` is rejected with an `ErrorKind::InvalidInput`
  error. It read nothing and returned the checksum of empty input. A
  `chunk_size` above 64 MiB is clamped to 64 MiB, so `Some(usize::MAX)` no
  longer tries to allocate that much. `None` is still 512 KiB.
- `CrcParams::try_new` returns the new `CrcError::PolyOutsideWidth { width,
  poly }` for a polynomial with a bit set at or above bit `width` (for
  example `0x1_1021` at width 16). Such a value is not a polynomial of that
  width; the bits above it were dropped without notice. `CrcParams::new`
  panics on it, with the error's message, as it does for an unsupported
  width. `CrcError` is `#[non_exhaustive]`, so the variant is
  an addition.
- `crc_turbo_get_custom_params` returns parameters without keys, which every
  `_with_params` function rejects, for such a polynomial, and sets the new
  `CrcTurboError` value `PolyOutsideWidth` (10).
- The C library holds at most 1024 distinct key sets for the parameters it
  returns. Past that, `crc_turbo_get_custom_params` returns parameters
  without keys and sets the new `CrcTurboError` value `KeyStorageFull`
  (11). Key sets are identified by their contents, and every pointer already
  returned stays valid. `libcrc_turbo.h` gains both values and documentation
  on `CrcTurboParams`.

### Fixes

- `crc_turbo_get_custom_params` no longer keeps a copy of every distinct
  name passed to it; the name was never returned. A name that is not UTF-8
  still sets `InvalidUtf8`.
- The software path's cache of custom tables is keyed by polynomial and bit
  order only. `init`, `xorout` and `check`, which do not change the table,
  were part of the key, so each new value of them stored another table of up
  to 32 KiB.
- The process-wide caches of custom parameters are bounded: folding keys at
  1024 parameter sets, and software tables at 64 per width. Parameters past
  the cap are computed per call and not stored.
- Custom parameters work in a build without the `alloc` feature, through a
  16-entry table built on the stack per call. They panicked.
- `Digest::combine` adds the byte counts with wrapping arithmetic in every
  build profile. The checksum does not depend on the count.
- `generate_table_u16`, `generate_table_u32` and `generate_table_u64` assert
  that `width` is between 1 and the table's bit width, with the same panic
  in every build profile, and document it.
- `CrcParams`, `checksum_with_params`, `Digest::new_with_params` and the C
  `CrcTurboParams` document that parameters must come from the constructors
  unmodified: their fields are not validated on each call.

### Release

- A release started by a pushed tag is refused unless the tagged commit is
  on `main` and its `ci-complete` check succeeded, as a dispatched release
  already was.

## 1.11.2 - 2026-11-25

Intel's E-core parts (family 6, models 0xaf, 0xb6, 0xdd and 0xbe) on the
`x86_64-avx2-vpclmulqdq` tier. Measured on a Xeon 6731E (Sierra Forest),
one pinned core, against 1.11.1 unless it says otherwise; the other three
models take the same plan and were not measured.

- Every algorithm without a kernel of its own (all but CRC-32/ISO-HDLC and
  CRC-32/ISCSI) takes the SSE tier's 128-bit kernels for buffers of 128
  bytes up to 64 KiB, instead of the tier's four 256-bit registers: its
  straight-line short path up to 191 bytes, and from 192 bytes its eight
  128-bit streams in the AVX encoding. These cores run each 256-bit
  operation as two 128-bit ones, so the 256-bit fold saves them no work
  and its entry and tail cost more. Reported by cemeyer in crc-turbo#13,
  CRC-16/T10-DIF over a 4 KiB sector: about 564 cycles on the 256-bit
  fold against about 528 on this crate's own `x86_64-sse-pclmulqdq` tier.
  Median over the 48 algorithms: 1.53x at 128 bytes, 1.48x at 160, 1.39x
  at 192, 1.52x at 256, 1.30x at 512, 1.22x at 1 KiB, 1.11x at 2 KiB,
  1.06x at 4 KiB, 1.10x at 4152 bytes (a sector and its 56 bytes of
  protection information), 1.03x at 8 KiB, level from 32 KiB. CRC-16/T10-DIF
  at 4096 bytes: 22.7 to 24.0 GB/s, and 21.4 to 23.8 at 4152. The tier's
  fold from 128 bytes is now a test of the plan and a jump, made before
  any register is saved, so the plan does not pay for the 256-bit fold's
  frame. Below 128 bytes the tier's code is unchanged and the median of
  the 48 is 1.00 at every length, but three of them (CRC-32/AIXM,
  CRC-32/XFER, CRC-32/MPEG-2) run 96 bytes at 10.6 GB/s where 1.11.1 ran
  them at 11.5: 10.6 to 10.9 is what the other CRC-32s that are not
  reflected run it at in both releases.
- From 64 KiB those algorithms and CRC-32/ISO-HDLC run the tier's 256-bit
  fold with a software prefetch 4 KiB ahead of it. The hardware prefetchers
  of these cores do not keep up with the fold once the buffer is past the
  L2: no change from 64 KiB to 1 MiB, 1.13x at 4 MiB and at 16 MiB (1.32x
  for CRC-32/ISO-HDLC, 18.4 to 24.3 GB/s), and 1.4x at 64 MiB with the
  core to itself, more with a second stream competing for memory.
  CRC-32/ISCSI's kernel is not changed.
- Fixed: on these parts a CRC-32/ISO-HDLC `checksum` of 16 bytes to 1 KiB
  whose length is not a multiple of 16 read its tail-shift table across a
  cache line, and across a page in about one build in 64, depending on
  where the linker put the table. In a build where it did, a 24-byte
  checksum ran at 1.5 GB/s where it should run at 4.7. The table now
  starts on a cache line, held by a compile-time assertion. The value was
  never wrong.
- No other CPU's choice changes: the plan is taken only when the selected
  tier is `x86_64-avx2-vpclmulqdq` and the CPU is one of those models,
  decided once when the tier is chosen. The tier still reports itself as
  `x86_64-avx2-vpclmulqdq`, and `CRC_TURBO_TIER=x86_64-sse-pclmulqdq`
  still selects the two-operand SSE tier. The other CPUs of that tier
  (Zen 3, the P-cores of the hybrid parts) gain one load, an untaken
  branch and a jump per call from 128 bytes. That was not timed on them;
  on the Xeon with the plan left off it cost a median 1% from 128 bytes to
  1 KiB (3% at 129 bytes) and nothing from 2 KiB.
- Not closed by this release, on the same Xeon: the forced
  `x86_64-sse-pclmulqdq` tier is still ahead of the default from 128 to
  191 bytes (median 0.90 at 128, 0.84 at 160, 0.94 at 192) and at some
  lengths below 128 (0.87 at 56, 0.90 at 24), because its short path is
  chosen in the tier's entry, ahead of the call to the fold. Choosing it
  there for these parts closed that (1.6x to 1.77x of 1.11.1 from 128 to
  191 bytes), but any change to that entry, even one never taken, moved
  single algorithms by 15% either way below 128 bytes, and a tier of
  their own for these parts lost 3% to 14% there; neither was taken.
- The 1.11.1 benchmark matrix compared these algorithms on Sierra Forest
  only with 1.11.0, which runs the same 256-bit fold, so it could not show
  any of this.
- `codegen/x86_64-unknown-linux-gnu.snap` and
  `codegen/x86_64-pc-windows-msvc.snap` re-blessed for
  `iso_hdlc_checksum_ecore`: its 64 KiB handoff adds a compare and a jump
  (2 instructions on Linux, 6 on Windows), no call, same assembly.

Apart from the E-core change above, no checksum, kernel or dispatch choice
changes in this release: a build outside Miri compiles the same code as
1.11.1 on every other CPU. It also adds three checks.

- `cargo xtask codegen check` refuses an `asm!` scratch operand of class
  `zmm_reg` with no type (`out(zmm_reg) _` or `lateout(zmm_reg) _`) anywhere
  in `src/`, before it builds anything. That form is what kept 1.11.1's
  first tree from building for `x86_64-pc-windows-msvc`: rustc prints such
  an operand as a register name that does not assemble when the allocator
  places it in `zmm16` to `zmm31`, with or without a `:z` modifier, and the
  same operand fails for Linux once the lower registers are taken. A build
  that passes shows only where this compiler placed it, so the rule is on
  the source. `xmm_reg` and `ymm_reg` operands are not placed above
  register 15 and are not held to it.
- The code generation snapshot covers `x86_64-pc-windows-msvc` and
  `aarch64-pc-windows-msvc`, on the pinned toolchain, the minimum one and
  as a dependent crate builds the library, and weekly on beta and nightly.
  Both are cross-built on a Linux runner. On x86_64 the inline assembly of
  every listed function is the same as on Linux, mnemonic for mnemonic, and
  the compiler's code around it is up to 16 instructions longer where it
  saves `xmm6` to `xmm15`. On aarch64 the whole-function assembly kernels
  are built for Linux and Android only, so the Windows snapshot lists the
  six lane kernels that target runs. The listing parser learned where a
  COFF function ends (`.seh_endproc`, or the next symbol's `.def`).
- Miri runs the suite for `aarch64-unknown-linux-gnu`. Until now nothing
  interpreted the aarch64 kernels. Three things stood in the way, each
  changed under `cfg(miri)` only:
  - the aarch64 inline assembly had no compiled path for Miri. Under Miri
    the Linux assembly kernels give way to the compiled lane kernels the
    other aarch64 targets run and the tests check the assembly against,
    and the adjacent multiply pair and the key load are intrinsics;
  - Miri does not implement EOR3, so the SHA3 kernels take two EORs in its
    place there;
  - the CPU model is read from a file, which Miri's isolation refuses; under
    Miri the model is unknown, as on a kernel without the file.

  Miri's aarch64 CPU reports no features, so the lane enables `crc`, `aes`
  and `sha3` at build time. One test of the held PMULL kernels takes its
  long lengths around 64 KiB under Miri rather than a megabyte, which runs
  the same stream loop; interpreted, the megabytes took most of an hour.

## 1.11.1 - 2026-11-24

- CRC-32/ISCSI is faster on x86 CPUs without AVX-512: the
  `x86_64-avx2-vpclmulqdq`, `x86_64-sse-pclmulqdq` and `x86-sse-pclmulqdq`
  tiers. Its fusion kernel shifts five partial CRCs back together at the end
  of a buffer, and worked out the multipliers for that by repeated squaring
  on every call. They now come from tables built at compile time (8 KiB for
  passes up to 32 KiB, and four entries for each doubling beyond that; a
  longer buffer is taken in a few passes, largest first). Measured on a
  Xeon 6731E (Sierra Forest, which selects `x86_64-avx2-vpclmulqdq`)
  against 1.11.0, user-mode cycles per call, median of six interleaved
  rounds, checksums compared first, the build timed being this release's
  source:

  | bytes | 1.11.0 | 1.11.1 | |
  |---:|---:|---:|---:|
  | 8 | 24.5 | 18.0 | 1.36x |
  | 16 | 29.0 | 18.4 | 1.58x |
  | 64 | 24.9 | 18.5 | 1.34x |
  | 128 | 38.0 | 34.0 | 1.12x |
  | 191 | 73.4 | 59.0 | 1.24x |
  | 264 | 151.2 | 58.2 | 2.60x |
  | 1024 | 278.8 | 125.0 | 2.23x |
  | 4096 | 602.4 | 342.3 | 1.76x |
  | 16384 | 1629 | 1209 | 1.35x |
  | 65536 | 5386 | 4958 | 1.09x |
  | 1048576 | 77878 | 76400 | 1.02x |
  | 4194304 | 358125 | 347063 | 1.03x |

  That is 6.8 to 12.0 bytes per cycle at 4 KiB and 13.5 to 13.7 at 1 MiB.
  Of the 34 lengths from 1 to 512 bytes timed separately, from an aligned
  start and from an unaligned one, and the 35 from 8 bytes to 4 MiB above,
  none was slower; the closest was 65 bytes from an aligned start, 23.8 to
  23.0. From 4 MiB to 128 MiB the two releases run the same kernel and
  measured within 1%. CRC-32/ISO-HDLC and CRC-64/NVME, which do not use this
  kernel, measured the same in both releases, and the same held with the
  tier pinned to `x86_64-sse-pclmulqdq`. Those figures are from the SSE
  build of the kernel taking over at 200 bytes. This release runs the
  kernel's AVX2 build and the per-CPU plan below, neither of which was
  timed on this CPU; the plan keeps the 200-byte handover for it.
- Below AVX-512 the kernels are built twice, once for SSE4.2 and once with
  AVX2 enabled as well, and an x86_64 CPU with AVX2 runs the second. The
  instructions are the same 128-bit ones; with AVX2 enabled they take the
  VEX encoding, three operands and no register copies. Against the SSE
  build, median of interleaved rounds on EC2: an EPYC 7R13 (Zen 3) 4% to
  27% faster, an EPYC 7R32 (Zen 2) 2% to 14% from 512 bytes and 27% to 36%
  from 4 MiB, a Xeon E5-2666 v3 (Haswell) 12% to 27% from 257 bytes to
  1 KiB, and a Xeon Platinum 8375C pinned to `x86_64-avx2-vpclmulqdq` 0% to
  5%. Built from fast-crc32's own generated C (commit `13f5289`), the same
  shapes give the same checksums; with AVX2 flags clang's build of them
  ran as fast as this crate's, and gcc's up to 1.40x faster on the EPYC
  7R13 from 1 MiB.
- Below AVX-512, CRC-32/ISCSI follows a plan chosen once per process from
  the CPU's vendor, family and model, measured on each CPU it names:
  - the CRC32 instruction loop runs up to 384 bytes: against the kernel's
    AVX2 build it was faster through 320 bytes on the EPYC 7R13 and the
    8375C and level at 384, and on the Haswell part faster through 320
    bytes from an aligned start and 384 from an unaligned one;
  - up to 288 bytes on AMD family 0x17 (Zen to Zen 2), through which the
    loop was faster on the 7R32;
  - up to 199 bytes on Intel's E-core parts (family 6, models 0xaf Sierra
    Forest, 0xb6 Grand Ridge, 0xdd Clearwater Forest and 0xbe Alder
    Lake-N), where the Xeon 6731E's kernel won from 200, and up to 159
    bytes there with the AVX2 build, whose vector-only window starts at
    160 (below);
  - on AMD family 0x19 (Zen 3, and Zen 4 pinned below AVX-512) on the
    `x86_64-avx2-vpclmulqdq` tier, buffers from 4 KiB go to that tier's
    256-bit fold instead of the fusion kernel: on the 7R13 it was 1.05x
    at 4 KiB to 1.14x from 1 MiB faster than the fusion kernel's AVX2
    build. On the 8375C, the 7R32 and the Haswell part the fold ran at
    about 0.6x the fusion kernel's speed, so they keep the kernel;
  - on Alder Lake's hybrid parts (Intel family 6, models 0x97 and 0x9a)
    the AVX2 build hands over to `v4s3x3` from 128 KiB instead of 3 MiB,
    and the loop keeps 384 bytes. Measured on a Core i5-1240P, P-core and
    E-core apart, in nanoseconds: on the P-cores the four-stream kernel
    was 1% to 2% behind 1.11.0's `v4s3x3` from 256 KiB to 2 MiB, and a
    200-byte handover up to 12% behind the loop from 200 to 256 bytes; on
    the E-cores the kernel overtook the loop at 200 bytes and the
    four-stream shape was 4% to 10% ahead. The fold was 1.02x to 1.07x
    on the P-cores from 64 KiB to 4 MiB but about 0.75x from 8 MiB and
    about 0.6x on the E-cores, so Alder Lake keeps the kernel. Against
    1.11.0, median of nine or fifteen interleaved rounds: P-cores 1.38x at
    64 bytes (3.15x unaligned), 2.0x to 2.6x from 257 bytes to 1 KiB,
    1.40x at 4 KiB, 1.04x at 64 KiB and 1.00x to 1.02x from 128 KiB to
    32 MiB; E-cores 1.26x to 3.0x up to 4 KiB, 1.18x to 1.30x from 64 KiB
    to 2 MiB and 1.03x to 1.16x from 3 MiB.

  Measured on EC2 spot instances against 1.11.0, nanoseconds per call,
  median of nine interleaved rounds pinned to one core, from an aligned
  start unless marked. Checksums of CRC-32/ISCSI, the fold with the same
  parameters, CRC-32/ISO-HDLC and CRC-64/NVME matched 1.11.0 first, over
  every length from 0 to 1,100 bytes and larger ones around 4 KiB and
  3 MiB, aligned and unaligned, with the tier pinned to each target string
  in turn; the full test suite passed on each CPU, natively and pinned to
  `x86-sse-pclmulqdq`:

  | bytes | 7R13 1.11.0 | 7R13 1.11.1 | 7R32 1.11.0 | 7R32 1.11.1 | E5-2666 v3 1.11.0 | E5-2666 v3 1.11.1 |
  |---:|---:|---:|---:|---:|---:|---:|
  | 64 | 6.4 | 4.7 | 7.9 | 5.2 | 8.7 | 5.9 |
  | 64, unaligned | 10.6 | 4.7 | 12.8 | 5.2 | 14.5 | 5.8 |
  | 256 | 18.6 | 16.2 | 25.1 | 22.1 | 17.4 | 13.6 |
  | 257 | 37.3 | 16.4 | 43.4 | 22.1 | 42.0 | 13.7 |
  | 384 | 47.4 | 28.9 | 61.1 | 32.7 | 51.8 | 22.8 |
  | 1024 | 87.3 | 53.4 | 105.2 | 58.5 | 77.6 | 36.2 |
  | 4096 | 252.9 | 159.9 | 276.8 | 182.1 | 167.1 | 101.6 |
  | 1048576 | 51664 | 38495 | 51892 | 43091 | 24946 | 24620 |
  | 4194304 | 206486 | 153751 | 208078 | 152591 | 157265 | 157143 |

  The 7R13 selects `x86_64-avx2-vpclmulqdq`, the other two
  `x86-sse-pclmulqdq`. Of the 21 lengths from 16 bytes to 4 MiB, aligned
  and from a start 3 bytes in, none was slower on any of the three; the
  closest were 1 MiB and 4 MiB on the Haswell part, 1.00x to 1.01x, where
  the same kernel runs, and 200 bytes on the 7R32, 1.10x. The 8375C pinned to `x86_64-avx2-vpclmulqdq` was 1.15x to 3.37x
  faster up to 1 KiB and 1.00x to 1.03x from 1 MiB. CRC-32/ISO-HDLC and
  CRC-64/NVME, which share none of this code, measured 0.95x to 1.08x
  across the same runs. Sierra Forest and the other E-core parts, Zen 4
  and Zen 5 without AVX-512, Alder Lake through Arrow Lake and Hygon were
  not measured with this build. The AVX-512 tiers keep their kernels and
  still compute their shifts per buffer; aarch64 is below.
- The SSE kernel itself is now the `v4x2s4x4` shape of
  [fast-crc32](https://github.com/corsix/fast-crc32/): two 64-byte vector
  steps beside four CRC32 instruction streams, in place of `v4s3x3`. On the
  Xeon 6731E the shape alone was worth 3% at 1 MiB and nothing at 4 KiB;
  the tables above are where the time was. Its fold keys are the generated
  ones (keys 16 and 15, 20 and 19, 2 and 1), its halves are sized in
  32-byte units so no more than 31 bytes of a pass fall to the CRC32
  instruction alone, and it takes over from the plain CRC32 instruction
  loop where the plan above says. On the Xeon 6731E it overtook the loop
  at 200 bytes, but on the EPYC 7R13 a build that took over there was up
  to 1.5x slower than 1.11.0 from 200 to 256 bytes (200 bytes 14.72 to
  22.56 ns), which is why the handover is per CPU.
- `v4s3x3` stays for buffers over 3 MiB. `v4x2s4x4` reads five places in a
  buffer at once, and on the Xeon 6731E, whose cores share 4 MiB of L2
  cache, it was 2% behind `v4s3x3` at 4 MiB and 12% to 15% behind from
  8 MiB to 128 MiB, whatever the pass size; software prefetch recovered
  part of that and cost the lengths that fit in the cache.
- CRC-32/ISCSI buffers up to the plan's limit, and up to 256 bytes on the
  AVX-512 tiers, no longer align before the CRC32 instruction loop. The loop takes unaligned 8-byte words from the start
  of the buffer and finishes with at most one each of four, two and one
  bytes, where it took up to seven single bytes at each end. On the Xeon
  6731E 64 bytes takes 18.5 cycles from any start; 1.11.0 took 22.4 to
  25.3 from an aligned start, run to run, and 44.0 from an unaligned one.
  These buffers are a direct call ahead of the kernel's function pointer,
  on every x86 tier with the CRC32 instructions, and the kernels are kept
  out of line so that a short buffer does not pay for the registers a
  kernel saves. That changes the AVX-512 tiers too, for buffers up to 256
  bytes, so they were timed on EC2 against 1.11.0: a c6i.xlarge (Xeon
  Platinum 8375C, Ice Lake, `x86_64-avx512-vpclmulqdq`) and a c5.xlarge
  (Xeon Platinum 8124M, Skylake-SP, `x86_64-avx512-pclmulqdq`), nanoseconds
  per call, median of nine interleaved rounds, checksums compared first
  (lengths 0 to 300 and larger, aligned and unaligned, on each tier pinned
  down to software), and the full test suite run on both:

  | bytes | 8375C 1.11.0 | 8375C 1.11.1 | 8124M 1.11.0 | 8124M 1.11.1 |
  |---:|---:|---:|---:|---:|
  | 8 | 7.45 | 5.44 | 9.43 | 8.14 |
  | 64 | 6.86 | 5.43 | 8.97 | 8.09 |
  | 64, unaligned | 14.33 | 5.43 | 15.14 | 8.09 |
  | 199 | 12.58 | 8.85 | 18.44 | 12.31 |
  | 256 | 12.76 | 11.20 | 19.27 | 17.84 |
  | 257 | 13.41 | 12.43 | 44.94 | 41.30 |
  | 4096 | 95.19 | 94.67 | 160.54 | 155.82 |

  Of the 36 lengths from 1 to 512 bytes, aligned and unaligned, none was
  slower on either CPU; 512 bytes on the 8375C read 0.97x once and 1.00x
  in a rerun of 15 rounds. From 1 KiB to 1 MiB 1.11.1 was 1.00x to 1.04x.
  From 2 MiB to 64 MiB both CPUs moved by up to 5% either way between runs,
  following which release ran first, and CRC-32/ISO-HDLC and CRC-64/NVME,
  whose code did not change, moved by as much. Those runs had the direct
  call stop at 199 bytes. With it at 256 the 8375C was timed again, and
  200 to 256 bytes ran 1.16x to 1.27x faster than 1.11.0 (256 bytes 12.79
  to 10.09 ns, 19.00 to 10.11 unaligned), with no length from 1 to 512
  bytes slower; the 8124M was not timed again. With the final source the
  8375C and a c5.large (Xeon Platinum 8275CL, Cascade Lake,
  `x86_64-avx512-pclmulqdq`) were timed once more over 21 lengths from
  16 bytes to 4 MiB, aligned and unaligned, with the checks and suite
  above: 64 bytes 5.8 to 4.0 and 7.2 to 5.8 ns (12.9 to 4.0 and 13.7 to
  5.8 unaligned), 256 bytes 12.6 to 9.5 and 17.3 to 13.6, and 1.00x to
  1.21x from 257 bytes up; the closest, 512 bytes unaligned on the 8375C,
  was 0.99x.
- The fusion kernel is chosen once per process, from the tier and the CRC32
  instructions. On x86 it is kept as a function pointer, which a checksum
  call loads and calls. On aarch64 the choice is one byte, read with a
  relaxed load, and the call to the CRC32 loop or the fold is direct, so
  where the target already has the features it is inlined into `checksum`.
  Before, every CRC-32/ISCSI call on x86 and every CRC-32/ISCSI and
  CRC-32/ISO-HDLC call on aarch64 ran feature detection first, up to four
  atomic loads. On a Graviton2 (Neoverse N1, a c6g.xlarge on EC2,
  `aarch64-neon-pmull`), checksums matched 1.11.0 and the test suite passed;
  with the function pointer CRC-32/ISCSI and CRC-32/ISO-HDLC were 1.03x to
  1.35x faster from 1 to 512 bytes, aligned and unaligned (the closest, 200
  bytes, 1.00x), and the same from 4 KiB up. With the direct call and the
  aarch64 work below, the final source against 1.11.0 is in the aarch64
  table further down; on the Apple M5 Max an intermediate build of the
  direct call was 0.85x to 0.91x from 128 to 200 bytes, a gap the final
  source no longer has (128 bytes 2.52x to 2.60x).
- These changes come from reports by cemeyer, crc-turbo#3 (dispatch) and
  crc-turbo#4 (the Sierra Forest gap, with the measurements against
  fast-crc32's kernels that showed it).
- CRC-32/ISO-HDLC and the other folded algorithms are faster on x86 below
  4 KiB, on every tier. The methods are the Linux kernel's x86 CRC template
  and libdeflate's, reimplemented here from their descriptions with this
  crate's generated keys; no code is taken from either:
  - a 256-bit fold for buffers from 32 to 255 bytes, two 16-byte blocks per
    carry-less multiply, in place of one block per multiply;
  - one Barrett reduction at the end of every buffer under 1 MiB, where the
    fold reduced each 128-byte pass;
  - the tail blocks of a buffer folded independently towards the end, each
    with its own key, and XORed together, rather than one after another;
  - CRC-32/ISO-HDLC entries that take their keys as constants of the
    algorithm rather than loading them through the parameters.

  A test forces each x86 tier onto these paths over every algorithm, both
  bit orders, every length up to 64 bytes and from 120 to 400, lengths
  around 512 bytes, 1 KiB, 4 KiB and 8 KiB, four starting offsets and a
  carried state, against the software path; swapping one coefficient of the
  256-bit fold fails 34 tests. Measured on EC2 against 1.11.0, CRC-32/ISO-HDLC,
  nanoseconds per call, median of seven interleaved rounds, checksums
  compared first, from an aligned start:

  | bytes | EPYC 7R32 1.11.0 | 1.11.1 | EPYC 7R13 1.11.0 | 1.11.1 | Xeon 8375C 1.11.0 | 1.11.1 |
  |---:|---:|---:|---:|---:|---:|---:|
  | 16 | 20.8 | 5.8 | 15.7 | 5.3 | 16.8 | 4.6 |
  | 64 | 27.6 | 10.6 | 22.0 | 8.1 | 36.8 | 6.3 |
  | 128 | 31.2 | 16.4 | 27.4 | 10.6 | 30.5 | 8.2 |
  | 256 | 39.9 | 26.7 | 28.6 | 14.2 | 38.3 | 14.8 |
  | 256, unaligned | 67.5 | 26.7 | 62.9 | 14.2 | 92.1 | 14.4 |
  | 512 | 56.1 | 46.1 | 35.9 | 22.0 | 37.5 | 20.0 |
  | 1024 | 94.3 | 84.8 | 53.1 | 39.8 | 38.8 | 31.9 |
  | 4096 | 327 | 318 | 160 | 147 | 95.7 | 92.2 |

  From 16 KiB to 1 MiB the three CPUs measured 0.99x to 1.02x. The other
  folded algorithms were 0.99x to 3.89x across the same lengths. Of 17
  lengths from 16 bytes to 1 MiB, aligned and unaligned, CRC-32/ISCSI and
  CRC-32/ISO-HDLC read 0.99x or better against 1.11.0 everywhere but
  CRC-32/ISCSI at 2 KiB and 4 KiB on the 8375C, 0.96x to 0.97x: that length is bimodal on that CPU in both
  releases (43.4 or 40.5 GB/s), and a rerun of the final source read 1.00x.
  Against the fastest of fast-crc32's generated C, libdeflate and zlib built
  in the same binary, this release does not yet match them everywhere:
  CRC-32/ISO-HDLC from 32 to 512 bytes on the 7R32 (0.74x to 0.93x), 128 to
  192 bytes on the 7R13 (0.84x) and 512 bytes to 4 KiB on the 8375C against
  fast-crc32's AVX-512 kernel (0.76x to 0.93x); CRC-32/ISCSI from 16 to 48
  bytes on the 7R13 and the 8375C (0.81x to 0.88x) and at 1 MiB on the
  8375C (0.81x).
- The AVX-512 tiers are faster again for short and middling buffers, and
  for CRC-32/ISCSI on the CPUs where the stream kernel lost to the fold.
  The methods are those of the Linux kernel's x86 CRC template (Eric
  Biggers): the two 512-bit registers left by the main loop are reduced to
  128 bits in one step, each 128-bit lane multiplied by the generated key
  for its distance from the last, the keys read as memory operands; no
  kernel code is taken.
  - CRC-32/ISO-HDLC from 128 bytes to 4 KiB is folded from where it starts
    by a function of its own, apart from the short arms and from the long
    fold's set-up; from 128 bytes the `x86_64-avx512-vpclmulqdq` tier takes
    the first 128 bytes as two 512-bit registers.
  - From 64 KiB the folds first run to a 64-byte boundary. On a Xeon 8488C
    a buffer whose 64-byte loads split cache lines ran at 0.80x to 0.85x of
    an aligned one.
  - CRC-32/ISCSI on the `x86_64-avx512-vpclmulqdq` tier takes the 512-bit
    fold from 4 KiB up to 8 KiB (16 KiB on Ice Lake server parts), except on
    Sapphire Rapids, where the `v3x2` kernel, now folding its leftover
    64-byte blocks, keeps every length past the short window as in 1.11.0:
    timed alone on a Xeon 8488C it ran 1.16x to 1.30x of that fold at nine
    lengths from 4096 to 8000 bytes three bytes off a boundary, and 1.04x
    to 1.12x aligned; and on
    Ice Lake and AMD family 0x19 a new kernel from 16 KiB and 64 KiB: four
    512-bit folding streams beside five CRC32-instruction streams, the
    streams shifted together with multipliers built at compile time. On
    Sapphire Rapids that kernel ran at 0.77x of the existing one, so it is
    not selected there.
  - CRC-32/ISCSI on the `x86_64-avx512-pclmulqdq` tier (Skylake-X, Cascade
    Lake) uses the AVX2 `v4x2s4x4` kernel below 32 KiB.

  Against this branch's previous commit, GB/s, median of seven interleaved
  rounds on EC2 `.large` instances, checksums compared first: CRC-32/ISCSI
  on a Xeon 8275CL 1.11x to 1.92x from 512 bytes to 16 KiB; CRC-32/ISO-HDLC
  on a Xeon 8488C 1.25x to 1.38x from 256 bytes to 2 KiB, and 1.25x and
  1.22x at 64 KiB and 1 MiB from an unaligned start; on an EPYC 9R14 1.30x
  to 1.33x at 128, 256 and 512 bytes. The tiers that did not change, on a Xeon
  E5-2666 v3, an EPYC 7R32 and an EPYC 7R13, were 0.99x to 1.02x from
  512 bytes to 1 MiB. Below 0.97x: CRC-32/ISCSI from 32 to 128 bytes on the
  E5-2666 v3 and the 8275CL (0.91x to 0.96x, with that path's source
  unchanged), and CRC-32/ISO-HDLC on the 8275CL at 16 bytes (0.80x) and
  128 bytes (0.90x); neither is explained. Against 1.11.0 every size from
  16 bytes to 1 MiB on those six CPUs was 0.99x or better. An Ice Lake
  server part (Xeon 8375C) measured the changes up to the stream kernel's
  thresholds; the last revision of the 128-byte entry and the 64-byte
  alignment were not measured there.
- x86, after the change above, against it, measured on the same seven EC2
  `.large` CPUs (Xeon E5-2666 v3, EPYC 7R32, EPYC 7R13, Xeon 8275CL, Xeon
  8375C, Xeon 8488C, EPYC 9R14):
  - The generic fold's 32 to 255 bytes (`process_32_to_255`) are back in
    the form they had before the fold was refactored through a shared
    helper, which had changed the code every tier inlines for those
    lengths; on aarch64 the entries and folds compile to the same
    instructions as before it. The entries for buffers under 128 bytes and the folds of the
    `x86-sse-pclmulqdq`, `x86_64-avx2-vpclmulqdq` and
    `x86_64-avx512-pclmulqdq` tiers compile to the same instructions as
    before it again.
  - The `x86_64-avx512-pclmulqdq` tier no longer enables AVX512BW in its
    code (detection still requires it, as above): with it the compiler
    replaced byte blends with mask-register sequences. The
    `x86_64-avx512-vpclmulqdq` tier enables it in its folds only.
  - Only the `x86_64-avx512-vpclmulqdq` tier, whose fold loads 64 bytes at
    a time, takes a buffer from 64 KiB to a 64-byte boundary first; on the
    other tiers it was no faster from an unaligned start at 64 KiB and
    1 MiB and made their folds larger.
  - On the `x86_64-avx512-vpclmulqdq` tier, 192 to 255 bytes fold their
    first 64 bytes 128 bytes on, onto the third 64, before the one-step
    reduction, rather than folding the four blocks after the eighth in
    256-bit registers: CRC-32/ISO-HDLC at 192 bytes 1.40x faster on the
    8375C, 1.26x on the 9R14 and 1.06x on the 8488C, the other algorithms
    1.12x to 1.29x (one link layout).
  - CRC-32/ISO-HDLC from 128 bytes to 4 KiB loads its fold keys on the
    `x86-sse-pclmulqdq`, `x86_64-sse-pclmulqdq` and
    `x86_64-avx512-pclmulqdq` tiers. With the parameters a constant, the
    compiler built each 64-bit key in a general register and moved it into
    the vector unit, on the port the carry-less multiplies use. Loaded:
    1.14x to 1.15x at 128 and 192 bytes and 1.08x at 256 on the E5-2666 v3,
    1.05x to 1.12x from 128 to 256 bytes on the 8275CL; on the 7R32 0.96x
    to 1.04x. On the other two tiers it was 0.93x to 1.03x, so they keep the
    built keys, as do buffers under 128 bytes, where the 7R32, the 7R13,
    the 8375C and the 8488C lost up to 10%.
  - Timing below 512 bytes depends on where the linker places the code as
    much as on the code. Rebuilt with the same source and only the link
    order shuffled (lld `--shuffle-sections`), the same cell moved by a
    median 3% to 12% per CPU and up to 2.7x; 60% to 87% of the cells up to
    512 bytes differed by more than 1% between two pairs of such builds.
    A single build's comparison against another therefore repeats its
    layout's bias from run to run. The figures above are geometric means
    over four link layouts per build.
- x86, `x86_64-avx2-vpclmulqdq` and `x86_64-avx512-vpclmulqdq` tiers, every
  algorithm: a buffer of 256 bytes or more that is a whole number of
  128-byte blocks goes from the fold straight to the final reduction, as
  fast-crc32's generated `avx512_vpclmulqdq_crc32_v4` kernel does. It went
  through the step for the blocks left over, which with none left was an
  indirect jump on the count. CRC-32/ISO-HDLC at 256 bytes from an aligned
  start, against the fastest other library (fast-crc32's `v4`), GB/s,
  geometric mean of two interleaved rounds over four link layouts on EC2
  `.large` instances, checksums compared first: 1.05x on a Xeon 8488C and
  1.07x on an EPYC 9R14, where the same build without the change measured
  0.90x and 0.97x; from an unaligned start 1.25x on the 8488C, where it
  measured 1.04x. On a Xeon 8375C it was 1.45x with the change and 1.46x
  without. Against 1.11.0 at 256 bytes: 5.36x on the 8488C, 2.91x on the
  9R14, 3.96x on the 8375C. Lengths that are not a whole number of blocks
  take the path they took before.
- x86: the folds of 16 to 255 bytes on the `x86-sse-pclmulqdq` and
  `x86_64-sse-pclmulqdq` tiers, and of 16 to 127 bytes on the three wider
  tiers, are inline assembly, for every algorithm, so that a new LLVM
  cannot change their shape. Each length of 16-byte blocks has a
  straight-line arm folding each block onto the last across its own
  distance with the generated key for it, read from the key table; the
  bytes after the last whole block are folded in with one overlapping read.
  The wider tiers' 256-bit fold of 64 to 127 bytes, which LLVM had left as
  a call out of line, is no longer used there for the generic algorithms;
  CRC-32/ISO-HDLC has its own wide arms, below. Each fold sits in one function per tier, width and bit
  order, never inlined and not generic; Miri and 32-bit x86 run the intrinsics they are tested against.
  CRC-32/ISO-HDLC has an entry of its own per tier with the assembly in
  line, and on the SSE tier of a CPU with AVX takes the AVX encoding. A
  test checks each fold against the software path over every algorithm,
  every length it takes, four starting offsets and a carried
  state, and changing one key offset, multiply selector or blend operand
  fails it.
- x86, CRC-32/ISO-HDLC from 16 to 255 bytes takes libdeflate's shape for
  each register width (`crc32_pclmul_template.h`, reimplemented from its
  description; no code is taken). On the 128-bit tiers each fold's pair of
  multipliers is loaded into a register once and both multiplies read it,
  as libdeflate holds its multipliers in registers, instead of each
  multiply reading the pair from memory. The checksum entries of the
  `x86_64-avx2-vpclmulqdq` and `x86_64-avx512-vpclmulqdq` tiers fold 64 to
  255 and 64 to 127 bytes at their full width: the CRC and the first 32 or
  64 bytes in one register, every further 32 or 64 bytes folded onto the
  end across its distance, then 512 to 256 to 128 bits, with the bytes
  after the last whole block folded in by one overlapping read. Their keys
  are computed at compile time from the generated ones' powers of x,
  checked equal to them, in a 64-byte-aligned table. Tests check both
  widths against the software path from a carried state, every length to
  600 bytes and four starting offsets, and moving one key row in either
  width fails them. Measured on seven EC2 `.large` CPUs (E5-2666 v3,
  8275CL, EPYC 7R32, 7R13 and 9R14, 8375C and 8488C), median of two
  interleaved rounds over four link layouts, from an aligned and an
  unaligned start, 16 to 192 bytes: 2.24x to 10.15x 1.11.0's speed
  (geometric mean 5.10x). Against the fastest of fast-crc32's generated
  C, libdeflate and zlib: 0.86x to 1.82x (geometric mean 1.14x); the
  wide arms took the 7R13 from 0.85x to 0.97x at 80 to 192 bytes to 1.07x
  to 1.23x, and the 9R14 from 0.80x to 0.87x at 80 to 112 bytes to 1.16x
  to 1.30x. libdeflate still leads on the E5-2666 v3 from 32 to 96 bytes,
  at 128 from an unaligned start and at 192 (0.86x to 0.96x), the 8275CL
  from 32 to 96 bytes (0.87x to 0.96x) and the 7R32 from 80 to 112 bytes (0.93x to 0.96x). On those
  tiers its compiled path at 64 and 96 bytes runs the same number of
  multiplies and about the same number of instructions as this crate's,
  with a longer chain of dependent multiplies, and the E5-2666 v3's cells
  moved by up to 8% between two builds that differ only in code the CPU
  never runs.

- WebAssembly is faster for 43 of the 50 built-in algorithms. Every table
  load there is bounds-checked, so for a long input the software path now
  reduces the message by a sparse multiple of the generator first, in the
  manner of Sam Russell's Chorba (arXiv:2412.16398) for CRC-32/ISO-HDLC:
  when `x^n + x^(n - d_1) + ... + 1` is a multiple of the generator, each
  64-bit word is XORed `d` bits further on, for each offset `d`, with shifts
  in place of table lookups, and the last few words go through the tables.
  The offsets of each generator (three to five, all at least 64) are found by
  a search in `src/generate.rs` that a test checks the kernels against, and
  every kernel is checked against the tables over every algorithm, both bit
  orders, lengths from 0 to 4 KiB, unaligned starts and a carried state, on
  every target. Each algorithm's kernel is a constant of its calculator, and
  from which length it runs is set per generator and bit order from where it
  overtook the tables. Measured against 1.11.0 under wasmtime and Node on an
  Apple M-series Mac, `wasm32-wasip1`, nanoseconds per `checksum` call,
  median of five interleaved rounds, the slower of the two runtimes' ratios,
  checksums compared first for every algorithm from 0 to 1,100 bytes and
  larger, one-shot and split:

  | algorithm | 256 B | 1 KiB | 64 KiB |
  |---|---:|---:|---:|
  | CRC-16/DNP | 2.13x | 3.55x | 4.29x |
  | CRC-32/ISO-HDLC | 1.43x | 1.97x | 2.22x |
  | CRC-32/JAMCRC | 1.43x | 1.96x | 2.17x |
  | CRC-64/GO-ISO | 1.94x | 2.00x | 2.02x |
  | CRC-32/ISCSI | 1.36x | 1.62x | 1.73x |
  | CRC-32/AUTOSAR, BASE91-D, CD-ROM-EDC, MEF | 1.14x to 1.70x | 1.33x to 1.70x | 1.40x to 1.83x |
  | reflected CRC-16 (11 more) | 1.54x to 1.67x | 1.54x to 1.60x | 1.49x to 1.54x |
  | forward CRC-16 (19) | 0.98x to 1.22x | 1.15x to 1.56x | 1.19x to 1.92x |
  | CRC-32/BZIP2, CKSUM, MPEG-2 | 1.00x to 1.01x | 1.20x to 1.22x | 1.42x to 1.43x |
  | CRC-32/AIXM | 0.99x | 1.10x | 1.27x |

  No algorithm at any length from 32 bytes to 64 KiB was below 0.98x in
  either runtime, the seven algorithms without a kernel included, and below
  64 bytes every algorithm was 1.01x to 1.10x. Native targets keep the
  tables, which measured faster there.
- On those same targets each built-in algorithm has its own calculator,
  which links its algorithm's table alone: a `no_std` WebAssembly module
  computing CRC-64/NVME through `checksum`, `crc64_nvme` and `Digest`, built
  without LTO, is 38,267 bytes, from 718 KiB, and 56 KiB from 767 KiB with
  `std`. CI builds that module (`wasm-size/`) and fails above 64 KiB. Custom
  parameters without the `cache` feature built a table per call and leaked
  it; the table is now freed when the call returns. That table and the
  `generated-tables` ones are built in place on the heap, not as a 32 KiB
  stack temporary. From crc-fast#67 by Andres J Ruiz Torres; its
  slice-by-16 loop rewrite is not taken.
- A test forces each aarch64 tier, the SHA3 one on any CPU that has it, and
  checks every algorithm against the software path across the fold.
- CRC-32/ISCSI and CRC-32/ISO-HDLC are faster on aarch64 from 1 KiB, on
  the SHA3 tier. Over 1 KiB the fusion kernel runs three CRC32 instruction
  streams beside the PMULL fold and shifts them back together at the end,
  and worked out the three multipliers by repeated squaring on every call.
  They now come from tables built at compile time: one entry per 64-bit
  word up to 16 KiB, and one per 16 KiB step beyond that up to 16 MiB, two
  entries combined with a carry-less multiply and a CRC32 instruction; only
  a stream longer than 16 MiB still squares. A test checks every entry of
  both tables against the squaring, and another every length around the
  table boundaries against the software path; changing either table's
  starting power fails both. Measured against 1.11.0 on an Apple M5 Max,
  median of 15 interleaved rounds (21 from 128 to 512 KiB), checksums
  compared first for every algorithm:

  | bytes | CRC-32/ISCSI | CRC-32/ISO-HDLC |
  |---:|---:|---:|
  | 1025 | 2.23x | 2.26x |
  | 2048 | 2.07x | 2.07x |
  | 4096 | 1.85x | 1.84x |
  | 8192 | 1.48x | 1.42x |
  | 16384 | 1.22x | 1.26x |
  | 32768 | 1.12x | 1.16x |
  | 65536 | 1.03x | 1.11x |
  | 131072 | 1.05x | 1.05x |
  | 262144 | 1.03x | 1.02x |
  | 1048576 | 1.04x | 1.02x |

  Up to 1 KiB the kernel takes no shift. The PMULL tier without SHA3 and
  the other algorithms do not use this kernel.
- aarch64 off Apple, CRC-32/ISCSI and CRC-32/ISO-HDLC: the SHA3 tier runs
  the CRC32 instruction loop below 80 bytes, where the four-lane fold was
  slower at 64 bytes on Graviton 3 (9.2 to 10.4 GB/s against 12.8) and
  Graviton 4 (13.8 to 14.9 against 17.2 to 17.5). The PMULL tier, which
  Graviton 2 takes, runs the loop below 1 KiB and the four-stream kernel
  from 1 KiB, where the loop alone outran both lane folds at every length
  from 64 bytes and the stream kernel won from 1 KiB. The stream kernels
  finish their remainder with the loop. The SHA3 kernel's main loop issues
  all its multiplies before the three-way XORs again: XOR after each pair
  ran 0.94x to 0.96x of 1.11.0 on Graviton 3 at 1 MiB, this order 0.99x to
  1.02x. Below 64 bytes every tier calls a copy of the loop without its
  64-byte block step: with one copy called from three length ranges the
  compiler no longer specialised it, and from 16 to 48 bytes both
  algorithms ran 0.78x to 0.92x of the previous commit on Graviton 2, 3
  and 4. A test calls the short copies directly at every length below 64
  bytes from 16 start offsets with a carried state, and the dispatch test
  covers each new threshold on either side. Apple's paths are unchanged.
- aarch64 Linux and Android, CRC-32/ISCSI and CRC-32/ISO-HDLC: the CRC32
  instruction loops and the SHA3 tier's four-lane fold are now assembly in
  the crate (`crc32::fusion::aarch64::asm`), each one `asm!` block in a
  non-generic `#[inline(never)]` function with the C calling convention:
  the compiler adds only the return, and the block's opening `.p2align 6`
  raises the alignment of the function's own section, so the entry sits on
  a 64-byte boundary with no padding executed. Compiled, the short loop
  matched 2ee9ff1 instruction for instruction yet ran 0.90x to 0.93x of it
  from 16 to 48 bytes on Graviton 3 and 4, a cycle that moved with where the
  code sat; how a consumer's compiler and profile place compiled code is
  not this crate's to fix, so the hot code is no longer compiled. The SHA3
  tier runs the loop to 128 bytes on these targets, where it ran 1.17x to
  1.22x of the assembly fold from 80 to 112 bytes on Graviton 3 and 1.01x
  to 1.49x on Graviton 4 (aligned start; unaligned 0.99x to 1.18x). Tests
  call each assembly entry directly at every length to 1100 bytes from 16
  start offsets with a carried state; on Graviton 2, 3 and 4 a changed step
  bit or loop condition in the assembly failed them, and on Graviton 3 and
  4 a changed fold key. In two batches of seven interleaved rounds on
  Graviton 2, 3 and 4, from 16 bytes to 1 MiB, aligned and unaligned, both
  algorithms ran at or above 1.00x of 1.11.0 in every cell of the first
  batch (1.01x to 3.7x); in the second, one cell (Graviton 3, ISO-HDLC,
  64 KiB from an unaligned start) ran 0.96x. Against 2ee9ff1, Graviton 2
  was 0.96x to 1.67x; Graviton 3 ran 0.79x to 0.88x from 80 to 112 bytes
  from an unaligned start and 0.93x to 0.97x
  for some cells from 96 bytes to 1 KiB, and Graviton 4 0.89x to 0.98x for
  some cells from 96 bytes to 1 KiB, where the SHA3 tier's assembly fold
  ran slower than 2ee9ff1's compiled one. Built with Rust 1.101 beta and
  1.102 nightly on Graviton 3, CRC-32/ISCSI ran 0.96x to 1.05x of the
  pinned 1.97.1 build, but CRC-32/ISO-HDLC from 16 to 64 bytes ran 0.90x to
  0.92x: the dispatch around the assembly is still compiled. The other
  targets, Apple's included, keep the compiled code.
- aarch64, CRC-32/ISCSI and CRC-32/ISO-HDLC: each kernel takes the
  algorithm's final XOR and applies it before returning, the assembly ones
  with one more instruction (`eor w0, w0, w3`), the compiled ones in an
  out-of-line wrapper on Linux and Android. `checksum` naming either
  algorithm then compiles to a byte load, the length compares and a jump to
  the kernel, with no stack frame; fast-crc32's kernels, which apply their
  complement themselves, have the same shape. On Linux and Android the SHA3
  tier runs the four-lane fold from 96 bytes, where fast-crc32's `v4` wins
  on Graviton 4, rather than from 128. Against the best of fast-crc32's
  generated kernels, libdeflate, zlib and 1.11.0, median of seven
  interleaved rounds, checksums compared first: Graviton2 CRC-32/ISO-HDLC
  at 128 bytes ran 1.14x, Graviton3
  CRC-32/ISO-HDLC at 192 bytes 1.00x and at 112 bytes 1.06x (0.90x to
  0.94x with the loop to 128). Graviton2 CRC-32/ISCSI at 1 MiB ran 0.97x
  to 0.98x of fast-crc32's `v3s4x2e_v2` and 1.63x of 1.11.0. On Graviton4
  from 96 bytes to 1 KiB, two builds whose code is identical at a length
  differed by up to 29% in the same batch, more than any difference under
  test, so those lengths are not settled by these runs. A test checks every
  kernel's result with a final XOR against the reference across all
  lengths to 300 bytes and the fold thresholds; dropping the assembly's XOR
  failed it on Graviton 2, 3 and 4. On the Apple M5 Max, where the code
  shape is unchanged, both algorithms ran 1.07x to 3.2x of 1.11.0 from
  16 bytes to 1 MiB, aligned and unaligned.
- aarch64 Linux and Android, CRC-32/ISCSI and CRC-32/ISO-HDLC on Arm
  Neoverse V2 (Graviton 4): the SHA3 tier takes a plan of its own when the
  first CPU's `MIDR_EL1` (read from sysfs once, when the kernel is chosen)
  names implementer 0x41, part 0xd4f. Neoverse N1 and V1, Apple's cores, a
  pinned `aarch64-neon-pmull` tier and a core whose `MIDR_EL1` cannot be read
  keep the kernels they ran. The plan follows the fastest outside kernel at
  each length on a c8g.large, against fast-crc32's 32 generated NEON kernels,
  libdeflate and zlib: the CRC32 instruction loop below 128 bytes, where
  fast-crc32's `neon_eor3_*_v8` runs that instruction alone; its
  `neon_eor3_*_v4` shape from 128 to 255 bytes (four lanes, `ldp` loads, one
  EOR3 a lane), finished as it is by two CRC32 instructions and the CRC32
  instruction over the bytes past the last stride, where the SHA3 tier
  folds them 16 bytes at a time; and its `neon_eor3_*_v8` shape from 256
  bytes to 2 KiB, where the SHA3 tier runs the compiled eight-lane fold. All
  three are assembly (`crc32c_v2_v4`, `crc32_v2_v4`, 85 instructions;
  `crc32c_v2_v8`, `crc32_v2_v8`, 114). Median of nine process launches per
  arm, interleaved, seven rounds of 40 MiB samples each, checksums compared
  first; 1.11.0 built twice agreed within 1% at every length. Against the
  fastest of those references, aligned start, CRC-32/ISCSI and
  CRC-32/ISO-HDLC ran 1.09x and 1.03x at 96 bytes (0.85x and 0.84x before),
  1.06x and 1.07x at 112 (0.84x and 0.77x), and 0.64x to 1.09x from 128 to
  2 KiB, where 1.11.1's tree before this change ran 0.63x to 1.10x; the
  0.64x is CRC-32/ISO-HDLC at 240 bytes, seven of nine launches in a slow
  mode, the other two at 1.12x. Against
  1.11.0 every length from 80 bytes to 2 KiB, aligned and unaligned, ran
  1.13x to 2.85x. From 128 bytes to 512 bytes the same binary measured up to
  1.8x apart from one process launch to the next, the references and the
  tree before this change as well, so a cell there is settled by its median
  over launches; still below 0.97x of the fastest reference in both batches
  were CRC-32/ISCSI at 160, 176 and 512 bytes (0.88x to 0.95x) and
  CRC-32/ISO-HDLC at 160 and 176 bytes (0.91x to 0.96x), each a length
  where the kernel and fast-crc32's have the same structure. A test runs
  each new kernel directly and the plan's dispatch, on any CPU with SHA3,
  against the software path at every length to 600 bytes (2,200 through
  dispatch), from five start offsets, from the initial and a carried state,
  with two final XORs; a wrong fold key in either assembly kernel failed it
  on Graviton 4. Selection tests cover N1, V1, V2, Apple and an unread
  `MIDR_EL1`. On the Apple M5 Max, whose code is unchanged, both algorithms
  ran at least 0.99x of 1.11.0 from 16 bytes to 1 MiB, aligned and
  unaligned.
- With that kernel, the direct call above and this release's aarch64 short paths,
  CRC-32/ISCSI and CRC-32/ISO-HDLC against 1.11.0 on Graviton, median of
  seven interleaved rounds, checksums compared first and the test suite
  passed on each, aligned start (unaligned in brackets where it differs by
  more than a tenth):

  | bytes | Graviton2 c6g | Graviton3 c7g | Graviton4 c8g |
  |---:|---:|---:|---:|
  | 16 | 2.07x to 2.28x (2.80x) | 1.64x (2.26x) | 2.00x (2.45x) |
  | 64 | 1.57x to 1.62x (2.79x) | 1.52x (2.42x) | 1.61x (2.54x) |
  | 128 | 1.90x to 2.04x | 2.17x to 2.23x | 2.09x to 2.33x |
  | 256 | 1.60x to 1.64x | 1.94x | 1.69x to 1.76x |
  | 1024 | 1.18x to 1.23x | 1.58x to 1.66x | 1.58x to 1.62x |
  | 4096 | 1.55x | 1.62x to 1.63x | 1.68x to 1.70x |
  | 16384 | 1.64x to 1.65x | 1.08x to 1.30x | 1.26x to 1.27x |
  | 65536 | 1.62x | 1.04x to 1.10x | 1.06x to 1.08x |
  | 1048576 | 1.64x | 0.95x to 0.98x | 1.00x to 1.02x |

  On the Apple M5 Max the final source was 1.15x to 3.47x at every length
  from 16 bytes to 1 MiB, aligned and unaligned. Graviton3 at 1 MiB,
  0.95x to 0.98x in that table, ran 0.98x to 1.04x of 1.11.0 once the SHA3
  kernel issued its multiplies before its three-way XORs again (above),
  and Graviton4 0.99x to 1.01x; the table is from before that change. The
  other algorithms' fold, in two batches of seven interleaved rounds, ran
  0.97x to 3.5x of 1.11.0 on Graviton2, 0.87x to 9.1x on Graviton3 and
  0.80x to 9.4x on Graviton4. Below 0.99x were the forward (not reflected)
  algorithms from 8 KiB to 1 MiB on Graviton2 (0.97x to 0.98x), where the
  fold's loop has 1.11.0's instructions in another order; on Graviton3
  2 KiB to 64 KiB and on Graviton4 8 KiB to 1 MiB, cells that differ by
  algorithm though every algorithm of a bit order runs the same fold, and
  that move by as much against 2ee9ff1, whose fold for these lengths is
  the same code. Taking an aligned buffer from 2 KiB through 1.11.0's
  aligned fold moved as many of those cells down as up, and aligning the
  loops did not close them; they are not explained. On the M5 Max 4 KiB,
  8 KiB and 128 KiB ran 0.94x to 0.96x in both bit orders, also not
  explained.
- The other algorithms' fold on aarch64 is back at or above 1.11.0 from
  2 KiB. The forward algorithms' loop reversed each 16-byte block with a
  `REV64` and an `EXT`, the compiler's rewrite of the `TBL` the source
  asks for, once it saw the mask was the constant byte reversal: 55
  instructions per 128 bytes, 48 of them vector, on Neoverse N1's two
  vector pipes (one of which runs PMULL). 1.11.0 has the same 55 and ran
  ahead only by the order the compiler gave them. The mask is now read
  through a volatile load, so each block takes one `TBL`: 47 instructions
  on the PMULL tier, 39 on the SHA3 tier. The fold for buffers under the
  cutoff ran its loop on an offset and a byte count, 41 instructions to
  the aligned loop's 39 (33 to 31 on SHA3), and now runs a pointer to the
  end as the aligned loop does. Off Apple the cutoff from that fold to the
  aligned one drops from 256 KiB to 64 KiB, where an unaligned start's
  loads split cache lines on Graviton3 and Graviton4 (see the
  `UNALIGNED_FOLD_END` notes); Apple keeps 256 KiB. Against 1.11.0 in the
  same process, all 50 algorithms, median of seven processes of seven
  interleaved rounds (five on Apple), checksums compared first, slowest algorithm and the
  range of geometric means from 2 KiB to 1 MiB, aligned start (three bytes
  off in brackets):

  | CPU | slowest | geometric mean |
  |---|---:|---:|
  | Graviton2 c6g | 1.00x (1.01x) | 1.10x to 1.17x (1.10x to 1.54x) |
  | Graviton3 c7g | 0.98x (1.00x) | 1.01x to 1.16x (1.02x to 2.31x) |
  | Graviton4 c8g | 0.98x (1.00x) | 1.11x to 1.22x (1.11x to 2.67x) |
  | Apple M5 Max | 0.99x (0.99x) | 1.12x to 1.16x (1.12x to 1.51x) |

  Before the change the forward algorithms ran 0.97x to 0.98x on Graviton2
  from 8 KiB, and 132 cells were under 0.99x there, 66 on Graviton4. Under
  0.99x now: on Graviton3 five reflected algorithms at 256 KiB from an
  aligned start (0.98x to 0.99x, where the code is unchanged and 1.11.0
  against a copy of itself in the same process ran as low as 0.98x), and on
  Graviton4 three cells at 32 KiB and 64 KiB (0.98x to 0.99x; that copy ran
  as low as 0.95x there). From 16 bytes to 1 KiB the slowest algorithm
  stays at 1.04x of 1.11.0 or above on every CPU here.

- On x86, CRC-32/ISCSI's short buffers are checksummed inside the caller.
  The plan's direct limit is kept in a static the entry reads with one
  relaxed load, and the CRC32 instruction over those buffers is written as
  inline assembly: a `#[target_feature]` function cannot be inlined into a
  caller built without SSE4.2, so the direct call above still cost a call,
  and the entry around it saved four registers for the paths that make the
  plan and fold. Those paths are now out of line, the kernel's call is
  inline, and the entry is never `None` on x86. Miri and 32-bit x86 keep the
  intrinsic loop.
- CRC-32/ISCSI's x86 hot paths now have a fixed shape whatever the compiler
  version decides, so a later LLVM cannot slow them by reshaping them:
  - the short path is a single inline assembly block: a 64-byte loop of
    eight CRC32 instructions, then a ladder of 32, 16, 8, 4, 2 and 1 byte
    steps in which a step not needed costs one branch not taken. A first
    version that tested the length's bits, a taken branch over each absent
    step, ran at 0.85x to 0.9x of the intrinsic loop at 64 and 128 bytes on
    a Xeon Platinum 8488C;
  - the entry takes the final XOR as a const parameter, so every arm ends
    in its own XOR and the long arm is a tail jump to an out-of-line plan
    function. Inlined into a caller that keeps the 32-bit result, the entry
    saves no registers and keeps no stack frame; widened to `u64`, as
    `checksum` returns it, only the long arm sets up a frame. The plan function's first-call and fold arms are tail
    jumps to their own out-of-line functions;
  - the AVX-512 VPCLMULQDQ kernel's `v3x2` shape folds the 64-byte blocks
    left after its 384-byte steps at one 512-bit fold key, where 1.11.0 ran
    the 8-byte CRC32 loop over them. Its aligning head and its last bytes
    stay the intrinsic loops 1.11.0 has: written as inline assembly they
    measured 0.75x to 0.95x of 1.11.0 at 512 unaligned bytes on a Xeon
    Platinum 8488C in twelve of twelve layout runs, and the intrinsic head
    1.03x to 1.24x. The kernel's instruction count is pinned by the codegen
    snapshot instead.

  Miri runs the intrinsic versions. Each assembly block has a test against
  the software path over every alignment within 16 bytes and lengths
  through three blocks, and a changed instruction in the block fails it.
- Past the CRC32 instruction's limit, a kernel of carry-less folds alone,
  fast-crc32's `v4` shape (four 128-bit accumulators, no CRC32 streams to
  shift back together), takes a window of lengths on the CPUs where it
  measured ahead of both the instruction and the plan's kernel, aligned and
  three bytes off:

  | CPU | CRC32 instruction through | `v4` through |
  |---|---:|---:|
  | Xeon E5-2666 v3 (Haswell) | 240 | 768 |
  | Xeon Platinum 8124M (Skylake-SP) | 240 | 768 |
  | EPYC 7R32 (Zen 2) | 288 | 447 |
  | EPYC 7R13 (Zen 3), AVX2 build | 320 | 447 |
  | Xeon Platinum 8488C (Sapphire Rapids) | 256 | 383; 447 off a 64-byte boundary |
  | Xeon Platinum 8375C (Ice Lake) | 256 | 383; 447 off a 64-byte boundary |
  | EPYC 9R14 (Zen 4) | 256 | 447 off a 64-byte boundary only |
  | Xeon 6731E (Sierra Forest), AVX2 build | 159 | 703 |

  On the AVX-512 VPCLMULQDQ tier the 512-bit kernel stays ahead from a
  64-byte aligned start, where its loads do not split cache lines; from
  any other start `v4` was 1.17x to 1.5x faster at 320 and 384 bytes.
- On Intel's E-core parts (family 6, models 0xaf, 0xb6, 0xdd and 0xbe)
  with the AVX2 build, the `v4` window is inline assembly in the shape gcc
  gives fast-crc32's VEX `v4`: 18 instructions a 64-byte step (eight
  carry-less multiplies, four register XORs, four XORs folding the next
  loads, one pointer compare), where the intrinsics compiled to 21 with
  three counters, and the last bytes as one straight chain of CRC32
  instructions in place of a ladder out of line. Its keys come from the
  generated table; Miri and the other architectures keep the intrinsic
  version; a forced test checks it against the software path at every
  length through four windows and eight starts, and swapping its loop
  coefficient, skipping a tail word or keeping the head's length each
  fail it. It takes buffers from a 16-byte boundary, the bytes before it
  with the CRC32 instruction, from 112 bytes when the start is already
  aligned and from 160 from any other start; below 160 an unaligned start
  keeps the CRC32 instruction alone. The entry still loads one value: on
  these parts it holds 112, and the lengths past it reach an out-of-line
  function whose first test is the window's, so the kernel's call is its
  fall-through, and the unaligned arm and the plan are tail jumps; every
  other CPU pays one register compare more on lengths past its direct
  limit and no load. Measured on a Xeon 6731E only (model 0xaf; the other
  three models are planned as it is, unmeasured), GB/s, median of three
  interleaved rounds over four link layouts on two cores, checksums
  compared first, against 1.11.0, the build before this round, and the
  fastest of fast-crc32's generated kernels (the kit's and 49 generated
  `sse_` and `avx2_` shapes):

  | bytes | 1.11.0 | before | with | fastest other | with / other |
  |---:|---:|---:|---:|---|---:|
  | 96 | 8.5 | 14.1 | 14.1 | `avx2_v6` 16.5 | 0.86 |
  | 112 | 7.2 | 14.4 | 14.6 | `avx2_v6` 16.5 | 0.88 |
  | 128 | 10.0 | 13.4 | 17.2 | `avx2_v8` 20.2 | 0.85 |
  | 144 | – | 13.9 | 18.6 | `sse_v4` 18.6 | 1.00 |
  | 160 | 9.6 | 13.4 | 19.0 | `avx2_v4x2` 19.8 | 0.96 |
  | 192 | 10.2 | 12.9 | 20.8 | `avx2_v4` 21.8 | 0.96 |
  | 224 | 9.3 | 12.0 | 21.0 | `avx2_v4` 23.4 | 0.90 |
  | 256 | 9.4 | 13.2 | 22.2 | `avx2_v8x2` 22.8 | 0.97 |
  | 320 | 6.1 | 14.6 | 22.8 | `avx2_v4x2` 24.2 | 0.94 |
  | 384 | 6.4 | 16.3 | 23.0 | `avx2_v8` 23.5 | 0.98 |
  | 512 | 7.7 | 20.2 | 23.3 | `avx2_v6` 24.5 | 0.95 |
  | 112, off | 6.5 | 14.4 | 13.3 | `avx2_v6` 11.9 | 1.12 |
  | 144, off | – | 13.1 | 13.1 | `avx2_v4x2` 14.9 | 0.88 |
  | 160, off | 7.3 | 13.4 | 15.7 | `avx2_v4x2` 14.6 | 1.08 |
  | 256, off | 7.5 | 11.6 | 17.5 | `avx2_v4` 16.2 | 1.08 |
  | 512, off | 7.3 | 18.7 | 22.9 | `avx2_v4` 21.1 | 1.08 |

  "Before" is the build with the window behind a second relaxed load. That
  load cost lengths past the window: an A/A run of 48 runs a build showed
  the build with it slow in 24 at 4 KiB (38.7 against 40.9 GB/s median)
  and two identical builds without it slow in 0 and 1; with the single
  load, 4 to 16 KiB measure 0.99x to 1.00x the build without the window
  and 768 bytes to 2 KiB 0.98x to 0.99x, the compare and the jump. Inlined,
  the unaligned arm put the jump to the plan ahead of the window and the
  window lost up to 15% at 128 to 256 bytes, so it is kept out of line.
  A one-pass six- and eight-lane kernel for 96 to 143 bytes aligned,
  fast-crc32's `v6` and `v8` shapes in the same assembly, measured no
  faster than `v4` there through the out-of-line hop and was dropped. Open:
  the lane counts fast-crc32's `v6` and `v8` pick at 96, 112, 128, 320
  and 512 bytes aligned, and gcc's `v4` at 192 and 224 bytes, which runs
  the same instructions from inside one function.
- On Intel's E-core parts on the `x86_64-avx2-vpclmulqdq` tier,
  CRC-32/ISO-HDLC from 256 bytes to 4 KiB takes the SSE tier's 128-bit
  fold in the AVX encoding in place of the tier's 256-bit middle fold.
  These cores split each 256-bit operation in two, and the libdeflate on
  them (1.19, the distribution package's) runs `crc32_pclmul_avx`, 128-bit
  throughout, at every length. The checksum entry is the tier's ladder
  with this fold in place of its middle one, so lengths below 256 bytes
  take exactly the path they took. It replaces a reimplementation of
  libdeflate's 256-bit cascade (`crc32_x86_vpclmulqdq_avx2`), which the
  128-bit fold beat from 256 bytes to 2 KiB. Measured on a Xeon 6731E
  (Sierra Forest), two runs of four link layouts with interleaved rounds,
  GB/s, aligned (unaligned within 1%):

  | bytes | 1.11.0 | cascade | 128-bit fold | libdeflate | fold / libdeflate |
  |---:|---:|---:|---:|---:|---:|
  | 256 | 7.5 | 19.6 | 20.1 | 20.6 | 0.98 |
  | 512 | 11.5 | 21.8 | 22.9 | 22.2 | 1.03 |
  | 1024 | 15.7 | 23.2 | 23.8 | 23.6 | 1.01 |
  | 2048 | 19.3 | 23.9 | 24.3 | 24.2 | 1.00 |
  | 4096 | 21.7 | 24.3 | 24.3 | 24.5 | 0.99 |

  Below 256 bytes libdeflate led this entry at 16 and 32 bytes (0.86x) and
  at 96, 128 and 192 bytes (0.92x to 0.96x); the next entry is the change
  that closes those.
- On Intel's E-core parts on the `x86_64-avx2-vpclmulqdq` tier, a
  CRC-32/ISO-HDLC `checksum` of 16 bytes up to 1 KiB runs libdeflate's
  `crc32_pclmul_avx` shape as inline assembly
  (`src/arch/x86_64/iso_hdlc_ecore.rs`): one 128-bit accumulator taking
  each 16-byte block below 64 bytes, four accumulators from 64 bytes folded
  four onto two and two onto one, the last partial block through a shuffle
  table, and one Barrett reduction. It follows the instructions gcc gives
  libdeflate 1.19 (the Ubuntu 24.04 package's build; libdeflate is Eric
  Biggers's, MIT, and the file carries its notice), with the 16-to-63-byte
  block placed on the fall-through side of the length test. Its constants
  are checked equal to the generated keys at compile time. These cores
  have no micro-op cache and decode in clusters, and the same instructions
  compiled from intrinsics, or the same assembly behind one more call,
  measured 0.70x to 0.89x of libdeflate at 16 to 192 bytes. A forced test
  checks the assembly against the software path at every length from 16
  to 1023 bytes from four starts and two states, and the entry at every
  length from 0 to 1100; swapping a fold coefficient fails it. Measured on a
  Xeon 6731E (Sierra Forest) against 1.11.0 and libdeflate 1.19, two
  batches on different cores, four link layouts each, interleaved rounds,
  checksums compared first, GB/s, aligned:

  | bytes | 1.11.0 | 1.11.1 | libdeflate | 1.11.1 / best library |
  |---:|---:|---:|---:|---:|
  | 16 | 0.9 | 4.5 | 3.5 | 1.09 |
  | 32 | 1.5 | 8.2 | 6.2 | 1.23 |
  | 48 | 2.0 | 11.0 | 9.9 | 1.11 |
  | 64 | 2.5 | 11.6 | 11.6 | 1.00 |
  | 80 | 2.9 | 13.0 | 13.0 | 1.00 |
  | 96 | 3.2 | 15.6 | 14.7 | 1.06 |
  | 112 | 3.6 | 16.0 | 15.6 | 1.03 |
  | 128 | 4.1 | 17.9 | 16.6 | 1.08 |
  | 192 | 4.3 | 20.0 | 20.5 | 0.97 to 0.99 |
  | 256 | 7.4 | 21.4 | 20.6 | 1.03 to 1.04 |

  Three bytes off alignment the ratios are 1.27, 1.21, 1.11, 1.00, 1.00,
  1.07, 1.03, 1.11, 0.97 to 0.98 and 1.05; the best library at 16 bytes
  aligned is fast-crc32's `v4`, elsewhere libdeflate. The same source
  through `checksum` for all 50 algorithms at 19 sizes from 16 bytes to
  1 MiB, both alignments, has no cell below 0.99x of 1.11.0 in both
  batches (1900 cells). Open: 192 bytes, 0.97x to 0.99x of libdeflate
  across four batches of two runs, the same instructions one or two cycles
  a call behind. The timing of these short calls moves in whole cycles
  with the code around the call: called from a loop over all 50
  algorithms, the entry measured 0.84x of the previous shape at 16, 96 and
  112 bytes and 1.12x to 1.15x at 64 and 128 bytes, at 3x or more of
  1.11.0 everywhere. `Digest::update` keeps the path it had. Also open on
  this CPU: CRC-32/ISCSI at 112 bytes from a 16-byte aligned start, 0.95x
  of fast-crc32's `v4` called directly, the cost of reaching the same
  kernel through the dispatch entry.
- On Sapphire Rapids (Intel family 6, models 0x8f and 0xcf) on the
  `x86_64-avx512-vpclmulqdq` tier, CRC-32/ISO-HDLC from 256 bytes to 16 KiB
  takes a cascade of 512-bit folds, the shape of fast-crc32's
  `avx512_vpclmulqdq_crc32_v4` and `_v8` and of libdeflate's
  `crc32_pclmul_template.h` (reimplemented from them; no code is taken):
  four 512-bit accumulators over 256-byte steps up to 4 KiB, eight over
  512-byte steps from 4 KiB, each halving folding onto the accumulators a
  fixed distance ahead and taking the next piece of the buffer the length
  calls for, then 512 bits onto 128 lane by lane, 32- and 16-byte blocks,
  the last bytes by one overlapping read and the 96-bit Barrett reduction.
  The coefficient pairs are computed at compile time from powers of x and
  checked equal to the generated keys. Below 256 bytes and from 16 KiB the
  tier's own paths are unchanged. Measured on a Xeon Platinum 8488C, GB/s,
  aligned, median of eight interleaved rounds:

  | bytes | 1.11.0 | with | best library | with / best |
  |---:|---:|---:|---:|---:|
  | 256 | 8.5 | 44.1 | 43.5 (`v4`) | 1.01 |
  | 512 | 16.9 | 66.9 | 66.2 (libdeflate) | 1.01 |
  | 1024 | 31.9 | 82.8 | 85.1 (libdeflate) | 0.97 |
  | 2048 | 57.0 | 93.7 | 96.9 (`v8`) | 0.97 |
  | 4096 | 75.6 | 101.8 | 103.6 (libdeflate) | 0.98 |
  | 8192 | 90.2 | 105.6 | 106.8 (`v8`) | 0.99 |

  In a separate batch beside the tier's own fold, the cascade moved 2048
  bytes from 0.95x to 0.99x of libdeflate, 4 KiB from 0.97x to 0.98x and
  8 KiB from 0.97x to 1.02x; the eight-accumulator cascade lost at 16 KiB
  (0.97x against 0.99x), so it stops there. On Ice Lake (Xeon Platinum
  8375C) neither cascade moved 1024 and 2048 bytes (0.91x and 0.84x of
  fast-crc32's `v4`, which runs the same four-accumulator loop), and on
  Zen 4 both were 1% to 3% slower than the tier's fold, so both keep it.
- On AMD family 0x17 (Zen 2), CRC-32/ISCSI from 32 KiB runs three CRC32
  instruction streams alone, fast-crc32's `s3` shape, with the stream
  shifts from the compile-time tables above. The EPYC 7R32 issues the CRC32
  instruction once a cycle and its carry-less multiply is slow beside it;
  the fused kernel was 0.94x to 0.98x of fast-crc32's `s3` there.
  Against 1.11.0, CRC-32/ISCSI on the seven x86 CPUs above, aligned and
  three bytes off, in two batches of seven interleaved rounds each:

  | CPU | 16 to 256 bytes | 512 bytes to 1 MiB |
  |---|---:|---:|
  | Xeon E5-2666 v3 (Haswell) | 1.45x to 3.29x | 1.01x to 2.79x |
  | Xeon Platinum 8124M (Skylake-SP) | 1.46x to 3.16x | 0.97x to 2.67x |
  | EPYC 7R32 (Zen 2) | 1.25x to 3.53x | 1.29x to 1.92x |
  | EPYC 7R13 (Zen 3) | 1.25x to 3.13x | 1.34x to 1.80x |
  | Xeon Platinum 8375C (Ice Lake) | 1.44x to 4.91x | 1.05x to 1.44x |
  | Xeon Platinum 8488C (Sapphire Rapids) | 1.25x to 4.67x | 0.88x to 1.41x |
  | EPYC 9R14 (Zen 4) | 1.32x to 3.73x | 1.00x to 1.19x |

  No cell was below 0.99x in both batches. The lows came in one batch
  each: Sapphire Rapids three bytes off a boundary at 8 KiB to 32 KiB
  (0.88x to 0.97x, 1.00x and above in the other batch, where fast-crc32's
  AVX-512 kernels in the same binary moved as much), and Skylake-SP at
  1 MiB three bytes off (0.97x). Below 0.99x of fast-crc32's best kernel
  in both batches remain 16 to 48 bytes aligned on Haswell and Skylake-SP
  (0.94x to 0.96x, the call through the algorithm's dispatch), 128 to 256
  bytes aligned on Sapphire Rapids (0.96x to 0.98x, where the CRC32
  instruction runs at its 8 bytes a cycle and fast-crc32's `v4` runs above
  it), and 512 to 2048 bytes on Zen 4 (0.96x to 0.99x, the fold).
- A `no_std` build for x86_64 chose the AVX-512 tiers from its compile-time
  target features on AVX512VL alone. Those kernels also use AVX512BW, so a
  target that enables AVX512VL without AVX512BW, as for a guest whose
  hypervisor masks it, reached instructions the CPU may not have. It now
  takes the tiers below, as `std` builds already did; both detection paths
  decide through one rule. `std` builds are unchanged. The gap is item 3 of
  crc-fast#64 by GiorgioRegni, which 1.11.0 closed for `std` builds only.

- The compiled shape of the hot paths is now checked, not assumed. `cargo
  xtask codegen check` reads the assembly the compiler emitted for each
  function listed in `codegen/<target>.snap` and fails when a listed
  function's inline assembly differs, when the code generated around it grows
  past the snapshot's margin, or when it gains a call. It runs in CI on the
  pinned toolchain (exact), on the MSRV and under the profile a dependent
  crate gets by default, and weekly on beta and nightly as an early warning.
  It counts instructions and never times anything.

- The parameter set `checksum` hands the kernels for a built-in algorithm
  now never spans a page boundary. The linker packed the 272-byte constants
  8-byte aligned one after another, so in any build one of them could sit
  across a page, and each key pair the fold read from its far side was a
  load split across two pages. On an Apple M5 Max (16 KiB pages) it was
  CRC-64/MS in one build, at 0.35x to 0.49x of 1.11.0's speed from 64 to
  192 bytes while CRC-64/XZ ran the same code at full speed. Each is now
  kept in a copy aligned to 512 bytes. Measured against 1.11.0 on the
  M5 Max, all 50 algorithms through `checksum` at 19 sizes from 16 bytes to
  1 MiB, aligned and 3 bytes off, median of seven interleaved rounds, two
  runs, checksums compared first: no cell below 0.99x; CRC-64/MS at 64, 112
  and 192 bytes is 1.64x, 1.68x and 2.08x (10.6, 16.0, 23.9 to 17.4, 26.9,
  49.6 GB/s). A test checks the address `checksum` passes for every
  algorithm.
  Open on the M5 Max against fast-crc32's eight-lane kernels: CRC-32/ISCSI
  and CRC-32/ISO-HDLC at 256 bytes aligned (0.91x to 0.97x; the loop is
  the same instruction for instruction and the difference is one cycle a
  call) and at exactly 2 KiB aligned (0.93x), where the large kernel
  leaves a 128-byte tail. Running `neon_crc32_v8` from 2 KiB to 4 KiB
  instead measured 1.03x at 2048 bytes and 0.80x to 0.93x at ten other
  lengths from 2200 to 4095 bytes, so it is not taken.
  Folding the large kernel's leftover 16-byte blocks in the vector unit
  instead of its three-stream tail measured 1.01x to 1.06x at most lengths
  from 2048 to 4096 bytes but 0.975x at 3072 aligned, 0.97x at 3300 three
  bytes off and 0.99x at 5000 and 10000, and moved 2048 by 1% to 2%; it is
  not taken either.

- The stream kernel of the aarch64 PMULL tier (Graviton2) folds with each
  PMULL and its EOR written as one adjacent pair in assembly, the way
  fast-crc32's `neon_*_v3s4x2e_v2` writes them (Corsix, MIT); from
  intrinsics the compiler was free to schedule the EOR away from its
  product. On a Graviton2 (c6g.large), one run of six interleaved rounds,
  checksums compared first, at 1 MiB: CRC-32/ISCSI 1.05x of
  `neon_crc32c_v3s4x2e_v2` aligned and 1.03x 3 bytes off, CRC-32/ISO-HDLC
  1.03x of `neon_crc32_v3s4x2e_v2` both ways, and 1.75x to 1.77x of 1.11.0.
  Graviton3 and Graviton4 do not run this kernel and measured unchanged.

- On Ice Lake server (family 6, models 0x6a and 0x6c), CRC-32/ISO-HDLC
  `checksum` folds 1024 to 4095 bytes with fast-crc32's
  `avx512_vpclmulqdq_crc32_v4` loop (Corsix, MIT), written in inline
  assembly in the order gcc compiles it: all four low products, then all
  four high products, then the four XORs with the next 256 bytes. The tier's
  own loop interleaved the three per accumulator and ran about 4.5 cycles
  an iteration slower. On a Xeon 8375C (m6i.large), checksums compared
  first, median of interleaved rounds over four link layouts, aligned
  against `avx512_vpclmulqdq_crc32_v4`, two runs: 1 KiB 0.935x to 1.013x
  and 1.005x, 2 KiB 0.846x to 1.005x and 1.003x; 1.57x and 1.27x of
  1.11.0. Off-grid, 21
  lengths from 20 to 4000 bytes aligned and 3 bytes off: at or above the
  previous path at every length from 1100 to 4000 bytes, unchanged below
  1024. The same loop in fast-crc32's source order measured no gain (1 KiB
  0.907x, 2 KiB 0.838x), so the order is the change. A test runs the Ice
  Lake entry against the software oracle at every length to 4200 bytes at
  three offsets, a selection test pins the model gate, and changing one
  load offset in the loop fails both tests. Sapphire Rapids and other
  CPUs on the tier select what they did, and every function they run
  compiles to the same release assembly as before.
- On AMD family 0x17 (Zen 2 measured) with AVX, CRC-32/ISO-HDLC `checksum`
  runs libdeflate's `crc32_pclmul_avx` entry (Eric Biggers, MIT) for 16
  to 1023 bytes, built for AVX, SSE4.1 and PCLMULQDQ. On an EPYC 7R32
  (c5a.large), one run, against libdeflate: 80, 96 and 112 bytes aligned
  0.961x, 0.979x, 0.966x to 0.969x, 0.983x, 0.987x, and 3 bytes off
  0.977x, 0.979x, 0.967x to 0.977x, 0.989x, 0.995x; 2.8x to 3.0x of
  1.11.0. Off-grid, 20 to 4000 bytes: 20, 40 and 200 bytes gain 5 to 15
  percent, 88 and 120 bytes are 1 percent lower, the rest is within 3
  percent. 80 bytes aligned stays just under 0.97x. A test runs the entry
  against the software oracle from 0 to 1100 and 4095 to 4200 bytes at
  four offsets, a selection test pins the family gate, and changing one
  load offset in the assembly fails it.

- Open, found off the bench grid on a Graviton4 (c8g.large): from 256 to
  2047 bytes the eight-lane kernel of the SHA3 tier folds whole 128-byte
  strides and runs the remainder through the CRC32 instruction, as
  fast-crc32's `neon_eor3_*_v8` does. With 64 bytes or more left over,
  fast-crc32's four-lane `v4`, which leaves at most 63, is ahead: 448 bytes
  0.63x, 480 bytes 0.72x to 0.84x, 576 bytes 0.75x to 0.82x, 992 bytes
  0.81x to 0.85x of the best reference, against 0.88x to 1.06x where the
  remainder is under 48 bytes. The bench sizes in that range are multiples
  of 128 and do not show it. Folding such a remainder as one four-lane
  stride lifted 448 bytes to 0.81x to 0.83x aligned and 576 to 0.96x to
  1.04x but ran 336 and 496 bytes at 0.73x to 0.93x of the unchanged
  kernel, and was not taken. The other aarch64 cores were not measured at
  these lengths.
- Open on Sapphire Rapids (Xeon 8488C): a 512-bit kernel run on unaligned
  data within a few milliseconds of a large call into this release's
  generic 512-bit fold runs 7% to 13% slower than the same pairing in
  1.11.0; fast-crc32's own `avx512_vpclmulqdq_crc32c_v3x2` shows it too.
  Aligned data shows nothing, clearing every vector and mask register in
  between changes nothing, and a 10 ms scalar gap removes it, so it is a
  power state of the core and not register state; the fold has 56 512-bit
  carry-less multiplies in its loop where 1.11.0's had 30, and is 1.2x to
  2.8x faster than it. In the bench, which times the kernels back to back,
  it reads as CRC-32/ISCSI at 0.88x to 0.93x of 1.11.0 at 2 KiB aligned and
  at 8 and 16 KiB three bytes off; timed alone those are 0.99x, 0.98x and
  1.08x.
- Open on Sapphire Rapids (Xeon 8488C): CRC-32/ISO-HDLC from an aligned
  start is 0.90x to 0.99x of libdeflate 1.26 at lengths from 1100 to 3900
  bytes that are not on the bench grid, and 0.95x at 2 KiB, while 1 KiB
  and 4 KiB are level or ahead. Four things were tried there and changed
  nothing: the four-accumulator loop in fast-crc32's `v4` instruction
  order, as Ice Lake takes it, from 1 KiB and from 256 bytes; and
  libdeflate's eight-accumulator loop, which this CPU takes from 4 KiB,
  from 1 KiB and from 2 KiB. Each timed within 0.1% of the unchanged path
  at almost every length, though running the fold twice halved the
  throughput, so the fold is what is being timed. Timing this crate in
  libdeflate's place in the bench order and libdeflate in this crate's,
  and timing over 80 MiB in place of 4 MiB, did not move either. The cause
  is not known.
- Open on Sapphire Rapids: CRC-32/ISCSI from an aligned start at 192 to
  272 bytes is 0.92x to 0.96x of fast-crc32's `sse_crc32c_v4`, which is
  itself 0.75x to 0.95x of this crate from three bytes off. Handing over
  from the CRC32 instruction loop to the vector kernel at 128 bytes in
  place of 256 ran at 0.73x to 0.99x of the loop from 128 to 256 bytes,
  and was not taken. In one run, 384 bytes aligned was 0.76x of
  `avx512_vpclmulqdq_crc32c_v3x2` and 448 bytes three bytes off 0.90x.
- Four faults in this release's own unreleased changes, found by the
  first CI run of the whole branch and fixed before publishing. None gave
  a wrong checksum.
  - The crate did not build for `x86_64-pc-windows-msvc`. The
    Ice Lake CRC-32/ISO-HDLC loop is inline assembly with four scratch
    `zmm` operands written `out(zmm_reg) _`; an operand with no type that
    the allocator places in `zmm16` to `zmm31` is printed as a register
    name that does not assemble, and on Windows, where `xmm6` to `xmm15`
    are callee-saved, that is where two of them went. They are typed
    outputs now. The Linux builds never placed them there, and the code
    generation snapshot for both Linux targets is unchanged.
  - An unoptimized build needed 1.7 MiB of stack for one checksum on
    aarch64 and 1.2 MiB on x86_64, against 67 KiB and 87 KiB in 1.11.0, and
    overflowed the 1 MiB main thread of a Windows process: the CLI and a
    doctest crashed on `i686-pc-windows-msvc` and `aarch64-pc-windows-msvc`.
    The kernels' size classes are `#[inline(always)]`, and without
    optimization every temporary of every one, in each width and bit
    order's copy, had its own slot in a single frame. Built with
    `debug_assertions` they now stay out of line, which takes it to 51 KiB
    and 63 KiB; optimized builds inline them as before and needed 7 KiB
    throughout. A new test runs every algorithm, over the lengths that
    reach each kernel, on a thread with a 256 KiB stack.
  - The crate did not build with Rust 1.89, its minimum: `__cpuid` is an
    unsafe function there, and the CPU identification added for the
    per-CPU kernels called it as the safe function it is in current
    compilers.
  - A test added with the per-CPU kernels compared two casts of one
    function to a pointer, which are equal in a compiled build and not
    under Miri, and failed the Miri lane. The comparison is skipped
    there; the rest of that test and of the suite runs under Miri as
    before.

## 1.11.0 - 2026-10-20

The first release of the fork. It is everything in the
[Fork](https://github.com/scryer-media/crc-turbo/blob/main/CHANGELOG.md#fork)
section of `CHANGELOG.md`.

## [1.10.0](https://github.com/awesomized/crc-fast-rust/releases/tag/1.10.0) - 2025-12-26
* [Rust 1.89 baseline](https://github.com/awesomized/crc-fast-rust/pull/27)
* [Remove 'crc' dependency](https://github.com/awesomized/crc-fast-rust/pull/40)

## [1.9.0](https://github.com/awesomized/crc-fast-rust/releases/tag/1.9.0) - 2025-12-22
* [Optimize performance for smaller sizes](https://github.com/awesomized/crc-fast-rust/pull/38)
* [Add CRC-16 support](https://github.com/awesomized/crc-fast-rust/pull/39)

## [1.8.2](https://github.com/awesomized/crc-fast-rust/releases/tag/1.8.2) - 2025-12-14
* [Fix the crc dependency minimum](https://github.com/awesomized/crc-fast-rust/pull/33)
* [Fix no_std build for embedded targets](https://github.com/awesomized/crc-fast-rust/pull/35)

## [1.8.1](https://github.com/awesomized/crc-fast-rust/releases/tag/1.8.1) - 2025-11-16
* [Add support for fuzz testing using libFuzzer](https://github.com/awesomized/crc-fast-rust/pull/30)

## [1.8.0](https://github.com/awesomized/crc-fast-rust/releases/tag/1.8.0) - 2025-11-14
* [Add no_std and WASM support with full backward compatibility](https://github.com/awesomized/crc-fast-rust/pull/28)
* [Use feature_detection instead of func calls for fusion](https://github.com/awesomized/crc-fast-rust/commit/3af5cdbec9cf85ed5ce325c131845514873e2e3e)
* [Improve test and release coverage for x86](https://github.com/awesomized/crc-fast-rust/commit/bba891b97cc5cb32b3320e717749f76e2f46c053)

## [1.7.1](https://github.com/awesomized/crc-fast-rust/releases/tag/1.7.1) - 2025-11-10
* [Ensure Miri passes on x86_64 and x86](https://github.com/awesomized/crc-fast-rust/pull/26)

## [1.7.0](https://github.com/awesomized/crc-fast-rust/releases/tag/1.7.0) - 2025-11-07
* [Fix/no std feature (currently wasm compatible; groundwork for no_std)](https://github.com/awesomized/crc-fast-rust/pull/25)
* Support and publish [immutable releases](https://github.blog/changelog/2025-10-28-immutable-releases-are-now-generally-available/) on GitHub

## [1.6.0](https://github.com/awesomized/crc-fast-rust/releases/tag/1.6.0) - 2025-10-30
* [Improve runtime feature detection (and performance)](https://github.com/awesomized/crc-fast-rust/pull/21)
* [remove libc](https://github.com/awesomized/crc-fast-rust/pull/20)
* [Enable generating and publishing binary packages](https://github.com/awesomized/crc-fast-rust/pull/22)

## [1.5.0](https://github.com/awesomized/crc-fast-rust/releases/tag/1.5.0) - 2025-09-01
* [Improve state handling](https://github.com/awesomized/crc-fast-rust/pull/16)
* [Add support for building a static library](https://github.com/awesomized/crc-fast-rust/pull/17)

## [1.4.1](https://github.com/awesomized/crc-fast-rust/releases/tag/1.4.1) - 2025-09-01
* [change unconditional x86-64-v4 reliance to the former x86-64-v2 reliance](https://github.com/awesomized/crc-fast-rust/pull/15)

## [1.4.0](https://github.com/awesomized/crc-fast-rust/releases/tag/1.4.0) - 2025-08-08
* [Enable VPCLMULQDQ support on Rust 1.89+](https://github.com/awesomized/crc-fast-rust/pull/10)
* [Support custom CRC parameters](https://github.com/awesomized/crc-fast-rust/pull/11)
* [Add checksum command-line utility](https://github.com/awesomized/crc-fast-rust/pull/12)
* [Remove bindgen](https://github.com/awesomized/crc-fast-rust/pull/13)

## [1.3.0](https://github.com/awesomized/crc-fast-rust/releases/tag/1.3.0) - 2025-06-10
* [Replace C bindings for CRC32 fusion calculation](https://github.com/awesomized/crc-fast-rust/pull/9)
* [Improve VPCLMULQDQ to use 512-bit wide registers](https://github.com/awesomized/crc-fast-rust/pull/8)
* [Implement hardware accelerated XOR3 support](https://github.com/awesomized/crc-fast-rust/pull/9)

## [1.2.2](https://github.com/awesomized/crc-fast-rust/releases/tag/1.2.2) - 2025-06-02
* [Remove println! from software fallback](https://github.com/awesomized/crc-fast-rust/pull/4)

## [1.2.1](https://github.com/awesomized/crc-fast-rust/releases/tag/1.2.1) - 2025-05-10
* [Limit FFI to supported architectures](https://github.com/awesomized/crc-fast-rust/commit/55b967bf623953879fdce74447a9b84f820ac879)

## [1.2.0](https://github.com/awesomized/crc-fast-rust/releases/tag/1.2.0) - 2025-05-08
* [Add table-based software fallback](https://github.com/awesomized/crc-fast-rust/commit/9432876eb47e322a35046485b498e18053f889f9)

## [1.1.0](https://github.com/awesomized/crc-fast-rust/releases/tag/1.1.0) - 2025-05-02
* [Add digest::DynDigest::box_clone() and Debug support](https://github.com/awesomized/crc-fast-rust/commit/8a494c30ef8ff640ddb113d9fe171611dfb211e5)

## [1.0.1](https://github.com/awesomized/crc-fast-rust/releases/tag/1.0.1) - 2025-04-30
* [Use Rust 1.81+](https://github.com/awesomized/crc-fast-rust/pull/1)

## [1.0.0](https://github.com/awesomized/crc-fast-rust/releases/tag/1.0.0) - 2025-04-10
- First release for crates.io