//! Every arm tier against the table path, for every algorithm the tests know.

use super::{detect, update};
use crate::arch::software;
use crate::feature_detection::{get_arch_ops, CpuFeatures, PerformanceTier};
use crate::test::consts::TEST_ALL_CONFIGS;
use crate::test::enums::AnyCrcTestConfig;
use rand::{rng, RngExt};

/// The features of the CPU the tests run on.
fn cpu_features() -> CpuFeatures {
    #[cfg(all(any(target_os = "linux", target_os = "android"), not(miri)))]
    {
        super::auxval_features()
    }
    #[cfg(not(all(any(target_os = "linux", target_os = "android"), not(miri))))]
    {
        CpuFeatures::NONE
    }
}

/// The tiers this CPU can run, best first.
fn tiers() -> Vec<PerformanceTier> {
    tiers_of(cpu_features())
}

/// The tiers a CPU with `features` can run, best first.
fn tiers_of(features: CpuFeatures) -> Vec<PerformanceTier> {
    let pmull = features.contains(CpuFeatures::AES);
    let crc = features.contains(CpuFeatures::CRC);
    let mut tiers = Vec::new();
    if pmull && crc {
        tiers.push(PerformanceTier::ArmNeonPmullCrc);
    }
    if pmull {
        tiers.push(PerformanceTier::ArmNeonPmull);
    }
    if crc {
        tiers.push(PerformanceTier::ArmCrc);
    }
    tiers
}

/// Lengths through two vector widths past every loop boundary of every kernel: the fold's 16 and
/// 128, the lanes' 64, and the streams' blocks of 768 and 192 with their word tail.
fn lengths() -> Vec<usize> {
    let mut lengths: Vec<usize> = (0..=300).collect();
    for base in [384, 512, 576, 640, 768, 960, 1024, 1152, 1536, 2304, 3072] {
        lengths.extend(base - 3..=base + 33);
    }
    lengths.extend([4095, 4096, 4097, 8192 + 77]);
    lengths
}

/// A buffer 64-byte aligned at its start, so offsets 0 to 15 give every alignment.
struct Aligned {
    storage: Vec<u8>,
    start: usize,
}

impl Aligned {
    fn new(len: usize, fill: impl Fn(&mut [u8])) -> Self {
        let mut storage = vec![0u8; len + 64];
        let start = (64 - storage.as_ptr() as usize % 64) % 64;
        fill(&mut storage[start..start + len]);
        Self { storage, start }
    }

    fn at(&self, offset: usize, len: usize) -> &[u8] {
        &self.storage[self.start + offset..self.start + offset + len]
    }
}

fn check(config: &AnyCrcTestConfig, tiers: &[PerformanceTier], data: &Aligned, lengths: &[usize]) {
    let params = config.get_params();
    let init = config.get_init_algorithm();
    let carried = software::update(init, data.at(0, 7), params);
    for offset in 0..16 {
        for &len in lengths {
            let input = data.at(offset, len);
            for state in [init, carried] {
                let expected = software::update(state, input, params);
                for &tier in tiers {
                    let got = unsafe { update(tier, state, input, params) };
                    assert_eq!(
                        got,
                        expected,
                        "{:?} {} offset {} len {} state {:#x}",
                        tier,
                        config.get_name(),
                        offset,
                        len,
                        state
                    );
                }
            }
        }
    }
}

#[test]
fn every_tier_matches_the_table_path() {
    let tiers = tiers();
    eprintln!("arm tiers under test: {tiers:?}");
    let lengths = lengths();
    let longest = *lengths.iter().max().unwrap() + 16;
    let random = Aligned::new(longest, |b| rng().fill(b));
    for config in TEST_ALL_CONFIGS {
        check(config, &tiers, &random, &lengths);
    }
}

#[test]
fn every_tier_matches_the_table_path_on_constant_bytes() {
    let tiers = tiers();
    let lengths: Vec<usize> = (0..=160).chain([767, 768, 769, 2304, 2305]).collect();
    for byte in [0x00u8, 0xff, 0x80, 0x01] {
        let data = Aligned::new(2305 + 16, |b| b.fill(byte));
        for config in TEST_ALL_CONFIGS {
            check(config, &tiers, &data, &lengths);
        }
    }
}

#[test]
fn chunked_updates_equal_one_shot() {
    let tiers = tiers();
    let data = Aligned::new(2400, |b| rng().fill(b));
    let input = data.at(0, 2400);
    let splits: Vec<usize> = (0..=200).chain(700..=900).chain(2200..=2400).collect();
    for config in TEST_ALL_CONFIGS {
        let params = config.get_params();
        let init = config.get_init_algorithm();
        let expected = software::update(init, input, params);
        for &tier in &tiers {
            for &split in &splits {
                let (head, tail) = input.split_at(split);
                let got = unsafe {
                    let state = update(tier, init, head, params);
                    update(tier, state, tail, params)
                };
                assert_eq!(
                    got,
                    expected,
                    "{:?} {} split at {}",
                    tier,
                    config.get_name(),
                    split
                );
            }
        }
    }
}

#[test]
fn dispatch_picks_the_best_tier_detection_finds() {
    let tier = get_arch_ops().get_tier();
    let detected = detect();
    eprintln!("arm dispatch: detected {detected:?} tier {tier:?}");
    if cfg!(feature = "std") && std::env::var_os("CRC_TURBO_TIER").is_some() {
        return;
    }
    // The choice is made once, and read back as it was made
    assert_eq!(get_arch_ops().get_tier(), tier);
    let best = tiers_of(detected)
        .first()
        .copied()
        .unwrap_or(PerformanceTier::SoftwareTable);
    assert_eq!(tier, best);
}

/// The CPU time this thread has used, in seconds.
fn thread_cpu_seconds() -> f64 {
    let mut ts = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `ts` is a valid timespec for the call to fill
    let rc = unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut ts) };
    assert_eq!(rc, 0);
    ts.tv_sec as f64 + ts.tv_nsec as f64 * 1e-9
}

/// MB/s of `rounds` calls of `f` over `bytes` each, by wall time and by this thread's CPU time.
/// The two part when other processes take the core: the CPU-time rate is the kernel's own.
fn rate(bytes: usize, rounds: usize, f: &dyn Fn(u64) -> u64) -> (f64, f64) {
    use std::hint::black_box;
    use std::time::Instant;

    let wall = Instant::now();
    let cpu = thread_cpu_seconds();
    let mut state = 0u64;
    for _ in 0..rounds {
        state = f(black_box(state));
    }
    black_box(state);
    let cpu = thread_cpu_seconds() - cpu;
    let wall = wall.elapsed().as_secs_f64();
    let mb = (bytes * rounds) as f64 / 1e6;
    (mb / wall, mb / cpu)
}

/// MB/s by CPU time of the table path, each kernel called directly and each tier through
/// `update`, for every length the cut-overs are chosen from. Four rounds, the order of the paths
/// reversed every other round. Prints only; run with `--ignored --nocapture` in a release build.
#[test]
#[ignore]
fn throughput() {
    use crate::test::consts::{
        TEST_CRC16_ARC, TEST_CRC32_BZIP2, TEST_CRC32_ISCSI, TEST_CRC32_ISO_HDLC,
        TEST_CRC64_ECMA_182, TEST_CRC64_NVME,
    };

    type Path<'a> = (String, Box<dyn Fn(u64) -> u64 + 'a>);

    let configs = [
        AnyCrcTestConfig::CRC32(&TEST_CRC32_ISO_HDLC),
        AnyCrcTestConfig::CRC32(&TEST_CRC32_ISCSI),
        AnyCrcTestConfig::CRC32(&TEST_CRC32_BZIP2),
        AnyCrcTestConfig::CRC64(&TEST_CRC64_NVME),
        AnyCrcTestConfig::CRC64(&TEST_CRC64_ECMA_182),
        AnyCrcTestConfig::CRC16(&TEST_CRC16_ARC),
    ];
    let sizes = [
        1usize,
        2,
        3,
        4,
        8,
        12,
        16,
        24,
        32,
        48,
        64,
        96,
        128,
        192,
        256,
        384,
        512,
        1024,
        4096,
        1 << 20,
    ];
    let data = Aligned::new(1 << 20, |b| rng().fill(b));
    for config in configs {
        let params = config.get_params();
        let crc32 = params.width == 32 && params.refin && {
            use crate::crc32::consts::{CRC32_ISCSI, CRC32_ISO_HDLC};
            params.poly == CRC32_ISO_HDLC.poly || params.poly == CRC32_ISCSI.poly
        };
        let iscsi = params.poly == crate::crc32::consts::CRC32_ISCSI.poly;
        for size in sizes {
            let input = data.at(0, size);
            let rounds = ((32 << 20) / size).min(4 << 20);
            let mut paths: Vec<Path> = vec![(
                "table".into(),
                Box::new(move |s| software::update(s, input, params)),
            )];
            let kernel = move |s: u64, pmull: bool| unsafe {
                u64::from(if iscsi {
                    super::crc32::iscsi(s as u32, input, pmull)
                } else {
                    super::crc32::iso_hdlc(s as u32, input, pmull)
                })
            };
            if crc32 {
                paths.push(("streams".into(), Box::new(move |s| kernel(s, false))));
                if size >= 64 {
                    paths.push(("lanes".into(), Box::new(move |s| kernel(s, true))));
                }
            }
            if size >= 16 {
                paths.push((
                    "fold".into(),
                    Box::new(move |s| unsafe { super::fold::update(s, input, params) }),
                ));
            }
            for tier in tiers() {
                paths.push((
                    format!("{tier:?}"),
                    Box::new(move |s| unsafe { update(tier, s, input, params) }),
                ));
            }
            let mut results = vec![Vec::new(); paths.len()];
            for round in 0..4 {
                let order: Vec<usize> = if round % 2 == 0 {
                    (0..paths.len()).collect()
                } else {
                    (0..paths.len()).rev().collect()
                };
                for i in order {
                    results[i].push(rate(size, rounds, &*paths[i].1).1);
                }
            }
            let mut line = format!("{:<16} {:>7} B:", config.get_name(), size);
            for ((name, _), r) in paths.iter().zip(&mut results) {
                r.sort_by(f64::total_cmp);
                line += &format!(
                    " {name} {:.0} [{:.0}-{:.0}]",
                    (r[1] + r[2]) / 2.0,
                    r[0],
                    r[3]
                );
            }
            eprintln!("{line} MB/s (CPU time, median [min-max] of 4)");
        }
    }
}

/// CRC-32/ISO-HDLC against CRC-32/ISCSI, kernel by kernel and through `checksum`, in
/// alternating order over one buffer, by wall and by CPU time. Prints only; run with
/// `--ignored --nocapture` in release.
#[test]
#[ignore]
fn iso_hdlc_against_iscsi() {
    use crate::crc32::consts::{CRC32_ISCSI, CRC32_ISO_HDLC};
    use crate::CrcAlgorithm;

    let data = Aligned::new(1 << 20, |b| rng().fill(b));
    let input = data.at(0, 1 << 20);
    type Path<'a> = (&'a str, &'a dyn Fn(u64) -> u64, &'a dyn Fn(u64) -> u64);
    let paths: [Path; 4] = [
        (
            "lanes",
            &|s| unsafe { super::crc32::iso_hdlc(s as u32, input, true).into() },
            &|s| unsafe { super::crc32::iscsi(s as u32, input, true).into() },
        ),
        (
            "streams",
            &|s| unsafe { super::crc32::iso_hdlc(s as u32, input, false).into() },
            &|s| unsafe { super::crc32::iscsi(s as u32, input, false).into() },
        ),
        (
            "fold",
            &|s| unsafe { super::fold::update(s as u32 as u64, input, &CRC32_ISO_HDLC) },
            &|s| unsafe { super::fold::update(s as u32 as u64, input, &CRC32_ISCSI) },
        ),
        (
            "checksum",
            &|s| crate::checksum(CrcAlgorithm::Crc32IsoHdlc, &input[s as usize & 1..]),
            &|s| crate::checksum(CrcAlgorithm::Crc32Iscsi, &input[s as usize & 1..]),
        ),
    ];
    for round in 0..4 {
        for (name, iso, iscsi) in paths {
            let ((aw, ac), (bw, bc)) = if round % 2 == 0 {
                let a = rate(1 << 20, 256, iso);
                (a, rate(1 << 20, 256, iscsi))
            } else {
                let b = rate(1 << 20, 256, iscsi);
                (rate(1 << 20, 256, iso), b)
            };
            let first = if round % 2 == 0 { "iso" } else { "iscsi" };
            eprintln!(
                "round {round} {name:<9} first {first:<5} ISO-HDLC wall {aw:>6.0} cpu {ac:>6.0} \
                 ISCSI wall {bw:>6.0} cpu {bc:>6.0} MB/s"
            );
        }
    }
}

/// The lane kernel over 1 MiB pinned to one CPU, alone and then sharing that CPU with a thread
/// that spins, by wall and by CPU time. Prints only; run with `--ignored --nocapture` in release.
#[cfg(target_os = "linux")]
#[test]
#[ignore]
fn shared_core_halves_the_wall_rate_only() {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    fn pin(cpu: usize) {
        // SAFETY: the set is a valid, zeroed cpu_set_t that CPU_SET fills
        unsafe {
            let mut set: libc::cpu_set_t = std::mem::zeroed();
            libc::CPU_SET(cpu, &mut set);
            assert_eq!(
                libc::sched_setaffinity(0, std::mem::size_of::<libc::cpu_set_t>(), &set),
                0
            );
        }
    }

    let data = Aligned::new(1 << 20, |b| rng().fill(b));
    let input = data.at(0, 1 << 20);
    let lanes = |s: u64| unsafe { u64::from(super::crc32::iscsi(s as u32, input, true)) };
    pin(0);
    for round in 0..3 {
        let (wall, cpu) = rate(1 << 20, 512, &lanes);
        eprintln!("round {round} alone       wall {wall:>6.0} cpu {cpu:>6.0} MB/s");
        let stop = Arc::new(AtomicBool::new(false));
        let spinner = {
            let stop = stop.clone();
            std::thread::spawn(move || {
                pin(0);
                while !stop.load(Ordering::Relaxed) {
                    std::hint::spin_loop();
                }
            })
        };
        let (wall, cpu) = rate(1 << 20, 512, &lanes);
        stop.store(true, Ordering::Relaxed);
        spinner.join().unwrap();
        eprintln!("round {round} shared core wall {wall:>6.0} cpu {cpu:>6.0} MB/s");
    }
}
