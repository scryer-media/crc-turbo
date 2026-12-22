//! What Linux and Android tell a process about its CPU, on aarch64 and 32-bit arm, without the
//! standard library and without libc: files read with direct system calls. They are
//! `/proc/self/auxv`, the auxiliary vector the kernel gave the process, for the HWCAP bits, and on
//! aarch64 the sysfs file that holds the first CPU's `MIDR_EL1`.

use core::arch::asm;
use core::ffi::CStr;

/// System call numbers, from Linux's `include/uapi/asm-generic/unistd.h`.
#[cfg(target_arch = "aarch64")]
mod number {
    pub(super) const OPENAT: usize = 56;
    pub(super) const CLOSE: usize = 57;
    pub(super) const READ: usize = 63;
}

/// System call numbers, from Linux's `arch/arm/tools/syscall.tbl`.
#[cfg(target_arch = "arm")]
mod number {
    pub(super) const READ: usize = 3;
    pub(super) const CLOSE: usize = 6;
    pub(super) const OPENAT: usize = 322;
}

/// The process's `AT_HWCAP` and `AT_HWCAP2`. An entry the vector does not have is 0, as from
/// libc's `getauxval`, and both are where the file cannot be opened or read, as in a sandbox that
/// refuses it.
#[cold]
#[cfg(any(test, not(feature = "getauxval")))]
pub(crate) fn hwcaps() -> (u64, u64) {
    use crate::feature_detection::hwcaps_from_auxv;

    match File::open(c"/proc/self/auxv") {
        Some(file) => {
            hwcaps_from_auxv::<{ core::mem::size_of::<usize>() }>(|buffer| file.read(buffer))
        }
        None => (0, 0),
    }
}

/// The first CPU's `MIDR_EL1`, or 0 where its file cannot be opened or read, as on a kernel
/// without it or in a sandbox that refuses it, or does not hold a register's value.
#[cold]
#[cfg(target_arch = "aarch64")]
pub(crate) fn first_cpu_midr() -> u64 {
    let Some(file) = File::open(c"/sys/devices/system/cpu/cpu0/regs/identification/midr_el1")
    else {
        return 0;
    };

    // Longer than any text that parses, so a file that fills it gives 0
    let mut buffer = [0u8; 32];
    let mut held = 0;
    while held < buffer.len() {
        match file.read(&mut buffer[held..]) {
            Some(0) => break,
            Some(read) => held += read,
            None => return 0,
        }
    }
    crate::feature_detection::midr_from_sysfs(&buffer[..held])
}

/// A file open for reading, closed when dropped.
struct File(usize);

impl File {
    /// Opens the file at `path`, an absolute path.
    fn open(path: &CStr) -> Option<Self> {
        // The current directory, which an absolute path does not use
        const AT_FDCWD: isize = -100;
        // `O_RDONLY` is no bits
        const O_CLOEXEC: usize = 0o2_000_000;

        // SAFETY: openat reads the path, which ends in a NUL. Without `O_CREAT` it reads no mode.
        let file = unsafe {
            retried(
                number::OPENAT,
                [AT_FDCWD as usize, path.as_ptr() as usize, O_CLOEXEC],
            )
        };
        file.map(Self)
    }

    /// Reads into `buffer` and gives the bytes read, 0 at the end of the file, or `None` for an
    /// error.
    fn read(&self, buffer: &mut [u8]) -> Option<usize> {
        let args = [self.0, buffer.as_mut_ptr() as usize, buffer.len()];
        // SAFETY: read writes at most `buffer.len()` bytes to `buffer`, which is borrowed for
        // the call
        unsafe { retried(number::READ, args) }
    }
}

impl Drop for File {
    fn drop(&mut self) {
        // Not retried: Linux has released the descriptor whatever close returns
        // SAFETY: the descriptor is this value's own, and nothing uses it after this
        unsafe { syscall(number::CLOSE, [self.0, 0, 0]) };
    }
}

/// A system call made again for as long as a signal interrupts it, with `None` for any other
/// error.
///
/// # Safety
/// As for [`syscall`].
unsafe fn retried(number: usize, args: [usize; 3]) -> Option<usize> {
    const EINTR: isize = 4;

    loop {
        // SAFETY: the caller's promise
        let result = unsafe { syscall(number, args) };
        if result != -EINTR {
            return usize::try_from(result).ok();
        }
    }
}

/// One Linux system call, whose result is the negated error number when it fails.
///
/// The kernel takes the number in `x8` and the arguments from `x0` up, and returns in `x0`. It
/// keeps the other general registers and the low 128 bits of the vector ones, and may clear the
/// rest of the SVE registers, predicates included, so the call declares everything a C call may
/// change.
///
/// # Safety
/// The system call is sound with these arguments.
#[cfg(target_arch = "aarch64")]
unsafe fn syscall(number: usize, args: [usize; 3]) -> isize {
    let result: isize;
    // SAFETY: the caller's promise; the registers are the ones above, and the kernel does not
    // use the caller's stack
    unsafe {
        asm!(
            "svc 0",
            in("x8") number,
            inlateout("x0") args[0] => result,
            in("x1") args[1],
            in("x2") args[2],
            clobber_abi("C"),
            options(nostack),
        );
    }
    result
}

/// One Linux system call, whose result is the negated error number when it fails.
///
/// The kernel takes the number in `r7` and the arguments from `r0` up, returns in `r0`, and keeps
/// every other register. `r7` may be the frame pointer, which an operand cannot name, so the
/// assembly puts the caller's back.
///
/// # Safety
/// The system call is sound with these arguments.
#[cfg(target_arch = "arm")]
unsafe fn syscall(number: usize, args: [usize; 3]) -> isize {
    let result: isize;
    // SAFETY: the caller's promise; the registers are the ones above, and the kernel does not
    // use the caller's stack
    unsafe {
        asm!(
            "mov {saved}, r7",
            "mov r7, {number}",
            "svc 0",
            "mov r7, {saved}",
            number = in(reg) number,
            saved = out(reg) _,
            inlateout("r0") args[0] => result,
            in("r1") args[1],
            in("r2") args[2],
            options(nostack),
        );
    }
    result
}

/// On the CPU the tests run on, the bits in the file agree with `is_aarch64_feature_detected!`.
#[test]
#[cfg(target_arch = "aarch64")]
fn agrees_with_the_standard_library() {
    use std::arch::is_aarch64_feature_detected;

    use crate::feature_detection::{aarch64_hwcap_features, CpuFeatures};

    let (hwcap, _) = hwcaps();
    assert_ne!(hwcap, 0, "every aarch64 CPU has bits in AT_HWCAP");
    let features = aarch64_hwcap_features(hwcap);
    let has = |feature| features.contains(feature);
    assert_eq!(
        has(CpuFeatures::AES),
        is_aarch64_feature_detected!("aes") && is_aarch64_feature_detected!("pmull")
    );
    assert_eq!(has(CpuFeatures::CRC), is_aarch64_feature_detected!("crc"));
    assert_eq!(has(CpuFeatures::SHA3), is_aarch64_feature_detected!("sha3"));
}

/// The system calls read the same `MIDR_EL1` as the standard library does, 0 where there is no
/// file.
#[test]
#[cfg(target_arch = "aarch64")]
fn midr_agrees_with_the_standard_library() {
    let text = std::fs::read("/sys/devices/system/cpu/cpu0/regs/identification/midr_el1");
    let midr = text.map_or(0, |text| crate::feature_detection::midr_from_sysfs(&text));
    assert_eq!(first_cpu_midr(), midr);
}

/// The two entries in the file are the ones libc's `getauxval` gives, and detection finds the
/// features in them.
#[test]
#[cfg(target_arch = "arm")]
fn agrees_with_getauxval() {
    use crate::arch::arm::{auxval_features, detect};
    use crate::feature_detection::{arm_hwcap_features, libc_hwcaps};

    let (hwcap, hwcap2) = hwcaps();
    assert_ne!(hwcap, 0, "every arm CPU has bits in AT_HWCAP");
    assert_eq!((hwcap, hwcap2), libc_hwcaps());
    assert_eq!(arm_hwcap_features(hwcap, hwcap2), auxval_features());
    assert_eq!(detect(), auxval_features());
}
