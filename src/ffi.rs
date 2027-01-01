// Copyright 2025 Don MacAskill. Licensed under MIT or Apache-2.0.

//! FFI bindings for the Rust library
//!
//! This module provides a C-compatible interface for the Rust library, allowing
//! C programs to use the library's functionality.

#![cfg(all(
    feature = "ffi",
    any(
        target_arch = "aarch64",
        target_arch = "x86_64",
        target_arch = "x86",
        target_arch = "arm"
    )
))]

use crate::CrcAlgorithm;
use crate::CrcParams;
use crate::{get_calculator_target, Digest};
use std::collections::HashSet;
use std::ffi::CStr;
use std::os::raw::c_char;
use std::slice;
use std::sync::{Mutex, OnceLock};

/// Error codes for FFI operations
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrcTurboError {
    /// Operation completed successfully
    Success = 0,
    /// Lock was poisoned (thread panicked while holding lock)
    LockPoisoned = 1,
    /// Null pointer was passed where non-null required
    NullPointer = 2,
    /// Invalid key count for CRC parameters
    InvalidKeyCount = 3,
    /// Unsupported CRC width (must be 5, 8, 16, 31, 32 or 64)
    UnsupportedWidth = 4,
    /// Invalid UTF-8 string
    InvalidUtf8 = 5,
    /// File I/O error
    IoError = 6,
    /// Internal string conversion error
    StringConversionError = 7,
    /// The algorithm is a custom variant, which carries its parameters in a CrcTurboParams:
    /// use the `_with_params` function
    UnsupportedAlgorithm = 8,
    /// `refin` and `refout` differ, which the library does not support
    MismatchedReflection = 9,
    /// The polynomial has a bit set at or above bit `width`
    PolyOutsideWidth = 10,
    /// The library already holds the most distinct key sets it keeps for C callers (1024); the
    /// parameters are returned without keys
    KeyStorageFull = 11,
    /// A length is larger than any one object can be (PTRDIFF_MAX bytes); nothing was read
    LengthTooLarge = 12,
}

impl CrcTurboError {
    /// Returns a static string describing the error
    fn message(&self) -> &'static CStr {
        match self {
            CrcTurboError::Success => c"Operation completed successfully",
            CrcTurboError::LockPoisoned => {
                c"Lock was poisoned (thread panicked while holding lock)"
            }
            CrcTurboError::NullPointer => c"Null pointer was passed where non-null required",
            CrcTurboError::InvalidKeyCount => c"Invalid key count for CRC parameters",
            CrcTurboError::UnsupportedWidth => {
                c"Unsupported CRC width (must be 5, 8, 16, 31, 32 or 64)"
            }
            CrcTurboError::InvalidUtf8 => c"Invalid UTF-8 string",
            CrcTurboError::IoError => c"File I/O error",
            CrcTurboError::StringConversionError => c"Internal string conversion error",
            CrcTurboError::UnsupportedAlgorithm => {
                c"Custom algorithm without parameters (use the _with_params function)"
            }
            CrcTurboError::MismatchedReflection => {
                c"refin and refout differ (both must be true or both false)"
            }
            CrcTurboError::PolyOutsideWidth => {
                c"Polynomial has bits set at or above bit width (the top bit is implicit)"
            }
            CrcTurboError::KeyStorageFull => {
                c"Too many distinct custom parameter sets: no more keys can be stored"
            }
            CrcTurboError::LengthTooLarge => c"Length is larger than PTRDIFF_MAX bytes",
        }
    }
}

// Thread-local storage for the last error that occurred
thread_local! {
    static LAST_ERROR: std::cell::Cell<CrcTurboError> = const { std::cell::Cell::new(CrcTurboError::Success) };
}

/// Sets the thread-local last error
fn set_last_error(error: CrcTurboError) {
    LAST_ERROR.with(|e| e.set(error));
}

/// Clears the thread-local last error (sets it to Success)
fn clear_last_error() {
    LAST_ERROR.with(|e| e.set(CrcTurboError::Success));
}

/// The keys handed to C callers. A pointer into this storage is held by the caller for as long
/// as it likes, so an entry is never removed or moved; entries are keyed by the key values
/// themselves, so the storage grows only with distinct key sets (one per distinct width,
/// polynomial and bit order), never with repeated calls.
static STABLE_KEY_STORAGE: OnceLock<Mutex<HashSet<Box<[u64]>>>> = OnceLock::new();

/// The most distinct key sets [`STABLE_KEY_STORAGE`] holds: 1024, about 200 KiB. Past it, a new
/// key set is not stored and the parameters are returned without keys, with `KeyStorageFull`;
/// every pointer already returned stays valid.
const MAX_STABLE_KEY_SETS: usize = 1024;

/// Creates a stable pointer to the keys for FFI usage.
/// The keys are stored in global memory to ensure the pointer remains valid.
/// Returns (pointer, count) on success, or (null, 0) on error, setting LockPoisoned on lock
/// failure and KeyStorageFull when the storage holds [`MAX_STABLE_KEY_SETS`] other key sets.
fn create_stable_key_pointer(keys: &crate::CrcKeysStorage) -> (*const u64, u32) {
    let storage = STABLE_KEY_STORAGE.get_or_init(|| Mutex::new(HashSet::new()));
    stable_key_pointer_in(storage, keys, MAX_STABLE_KEY_SETS)
}

/// [`create_stable_key_pointer`] against a given storage and cap, so the cap can be tested
/// without filling the process-wide storage.
fn stable_key_pointer_in(
    storage: &Mutex<HashSet<Box<[u64]>>>,
    keys: &crate::CrcKeysStorage,
    cap: usize,
) -> (*const u64, u32) {
    let key_slice: &[u64] = match keys {
        crate::CrcKeysStorage::KeysFold256(keys) => keys,
        crate::CrcKeysStorage::KeysFutureTest(keys) => keys,
    };

    let mut storage_set = match storage.lock() {
        Ok(guard) => guard,
        Err(_) => {
            set_last_error(CrcTurboError::LockPoisoned);
            return (std::ptr::null(), 0);
        }
    };

    // The boxed slice's heap allocation does not move when the set rehashes, so a pointer into
    // it stays valid for the life of the process.
    if let Some(stored_keys) = storage_set.get(key_slice) {
        return (stored_keys.as_ptr(), stored_keys.len() as u32);
    }
    if storage_set.len() >= cap {
        set_last_error(CrcTurboError::KeyStorageFull);
        return (std::ptr::null(), 0);
    }

    // The pointer is taken from the stored box, after the move into the set.
    storage_set.insert(key_slice.into());
    let stored_keys = storage_set.get(key_slice).expect("just inserted");

    (stored_keys.as_ptr(), stored_keys.len() as u32)
}

/// A handle to the Digest object
#[repr(C)]
pub struct CrcTurboDigestHandle(*mut Digest);

/// The supported CRC algorithms
///
/// As with any C enum passed by value, a value outside this list is undefined behaviour. The
/// custom variants carry no parameters of their own: they are valid only inside a
/// CrcTurboParams, and the functions that take an algorithm alone report UnsupportedAlgorithm
/// for them.
#[repr(C)]
#[derive(Clone, Copy)]
pub enum CrcTurboAlgorithm {
    // CrcCustom works with any supported widths (5, 8, 16, 31, 32, 64)
    CrcCustom,
    Crc16Arc,
    Crc16Cdma2000,
    Crc16Cms,
    Crc16Dds110,
    Crc16DectR,
    Crc16DectX,
    Crc16Dnp,
    Crc16En13757,
    Crc16Genibus,
    Crc16Gsm,
    Crc16Ibm3740,
    Crc16IbmSdlc,
    Crc16IsoIec144433A,
    Crc16Kermit,
    Crc16Lj1200,
    Crc16M17,
    Crc16MaximDow,
    Crc16Mcrf4xx,
    Crc16Modbus,
    Crc16Nrsc5,
    Crc16OpensafetyA,
    Crc16OpensafetyB,
    Crc16Profibus,
    Crc16Riello,
    Crc16SpiFujitsu,
    Crc16T10Dif,
    Crc16Teledisk,
    Crc16Tms37157,
    Crc16Umts,
    Crc16Usb,
    Crc16Xmodem,
    Crc32Aixm,
    Crc32Autosar,
    Crc32Base91D,
    Crc32Bzip2,
    Crc32CdRomEdc,
    Crc32Cksum,
    Crc32Custom,
    Crc32Iscsi,
    Crc32IsoHdlc,
    Crc32Jamcrc,
    Crc32Mef,
    Crc32Mpeg2,
    Crc32Xfer,
    Crc64Custom,
    Crc64Ecma182,
    Crc64GoIso,
    Crc64Ms,
    Crc64Nvme,
    Crc64Redis,
    Crc64We,
    Crc64Xz,
    Crc5Usb,
    Crc5EpcC1G2,
    Crc5G704,
    Crc8Smbus,
    Crc8I4321,
    Crc8Rohc,
    Crc8GsmA,
    Crc8MifareMad,
    Crc8ICode,
    Crc8Hitag,
    Crc8SaeJ1850,
    Crc8Tech3250,
    Crc8Opensafety,
    Crc8Autosar,
    Crc8MaximDow,
    Crc8Nrsc5,
    Crc8Darc,
    Crc8GsmB,
    Crc8Lte,
    Crc8Wcdma,
    Crc8Cdma2000,
    Crc8Bluetooth,
    Crc8DvbS2,
    Crc31Philips,
}

// Convert from FFI enum to internal enum
impl From<CrcTurboAlgorithm> for CrcAlgorithm {
    fn from(value: CrcTurboAlgorithm) -> Self {
        match value {
            CrcTurboAlgorithm::Crc16Arc => CrcAlgorithm::Crc16Arc,
            CrcTurboAlgorithm::Crc16Cdma2000 => CrcAlgorithm::Crc16Cdma2000,
            CrcTurboAlgorithm::Crc16Cms => CrcAlgorithm::Crc16Cms,
            CrcTurboAlgorithm::Crc16Dds110 => CrcAlgorithm::Crc16Dds110,
            CrcTurboAlgorithm::Crc16DectR => CrcAlgorithm::Crc16DectR,
            CrcTurboAlgorithm::Crc16DectX => CrcAlgorithm::Crc16DectX,
            CrcTurboAlgorithm::Crc16Dnp => CrcAlgorithm::Crc16Dnp,
            CrcTurboAlgorithm::Crc16En13757 => CrcAlgorithm::Crc16En13757,
            CrcTurboAlgorithm::Crc16Genibus => CrcAlgorithm::Crc16Genibus,
            CrcTurboAlgorithm::Crc16Gsm => CrcAlgorithm::Crc16Gsm,
            CrcTurboAlgorithm::Crc16Ibm3740 => CrcAlgorithm::Crc16Ibm3740,
            CrcTurboAlgorithm::Crc16IbmSdlc => CrcAlgorithm::Crc16IbmSdlc,
            CrcTurboAlgorithm::Crc16IsoIec144433A => CrcAlgorithm::Crc16IsoIec144433A,
            CrcTurboAlgorithm::Crc16Kermit => CrcAlgorithm::Crc16Kermit,
            CrcTurboAlgorithm::Crc16Lj1200 => CrcAlgorithm::Crc16Lj1200,
            CrcTurboAlgorithm::Crc16M17 => CrcAlgorithm::Crc16M17,
            CrcTurboAlgorithm::Crc16MaximDow => CrcAlgorithm::Crc16MaximDow,
            CrcTurboAlgorithm::Crc16Mcrf4xx => CrcAlgorithm::Crc16Mcrf4xx,
            CrcTurboAlgorithm::Crc16Modbus => CrcAlgorithm::Crc16Modbus,
            CrcTurboAlgorithm::Crc16Nrsc5 => CrcAlgorithm::Crc16Nrsc5,
            CrcTurboAlgorithm::Crc16OpensafetyA => CrcAlgorithm::Crc16OpensafetyA,
            CrcTurboAlgorithm::Crc16OpensafetyB => CrcAlgorithm::Crc16OpensafetyB,
            CrcTurboAlgorithm::Crc16Profibus => CrcAlgorithm::Crc16Profibus,
            CrcTurboAlgorithm::Crc16Riello => CrcAlgorithm::Crc16Riello,
            CrcTurboAlgorithm::Crc16SpiFujitsu => CrcAlgorithm::Crc16SpiFujitsu,
            CrcTurboAlgorithm::Crc16T10Dif => CrcAlgorithm::Crc16T10Dif,
            CrcTurboAlgorithm::Crc16Teledisk => CrcAlgorithm::Crc16Teledisk,
            CrcTurboAlgorithm::Crc16Tms37157 => CrcAlgorithm::Crc16Tms37157,
            CrcTurboAlgorithm::Crc16Umts => CrcAlgorithm::Crc16Umts,
            CrcTurboAlgorithm::Crc16Usb => CrcAlgorithm::Crc16Usb,
            CrcTurboAlgorithm::Crc16Xmodem => CrcAlgorithm::Crc16Xmodem,
            CrcTurboAlgorithm::Crc5Usb => CrcAlgorithm::Crc5Usb,
            CrcTurboAlgorithm::Crc5EpcC1G2 => CrcAlgorithm::Crc5EpcC1G2,
            CrcTurboAlgorithm::Crc5G704 => CrcAlgorithm::Crc5G704,
            CrcTurboAlgorithm::Crc8Smbus => CrcAlgorithm::Crc8Smbus,
            CrcTurboAlgorithm::Crc8I4321 => CrcAlgorithm::Crc8I4321,
            CrcTurboAlgorithm::Crc8Rohc => CrcAlgorithm::Crc8Rohc,
            CrcTurboAlgorithm::Crc8GsmA => CrcAlgorithm::Crc8GsmA,
            CrcTurboAlgorithm::Crc8MifareMad => CrcAlgorithm::Crc8MifareMad,
            CrcTurboAlgorithm::Crc8ICode => CrcAlgorithm::Crc8ICode,
            CrcTurboAlgorithm::Crc8Hitag => CrcAlgorithm::Crc8Hitag,
            CrcTurboAlgorithm::Crc8SaeJ1850 => CrcAlgorithm::Crc8SaeJ1850,
            CrcTurboAlgorithm::Crc8Tech3250 => CrcAlgorithm::Crc8Tech3250,
            CrcTurboAlgorithm::Crc8Opensafety => CrcAlgorithm::Crc8Opensafety,
            CrcTurboAlgorithm::Crc8Autosar => CrcAlgorithm::Crc8Autosar,
            CrcTurboAlgorithm::Crc8MaximDow => CrcAlgorithm::Crc8MaximDow,
            CrcTurboAlgorithm::Crc8Nrsc5 => CrcAlgorithm::Crc8Nrsc5,
            CrcTurboAlgorithm::Crc8Darc => CrcAlgorithm::Crc8Darc,
            CrcTurboAlgorithm::Crc8GsmB => CrcAlgorithm::Crc8GsmB,
            CrcTurboAlgorithm::Crc8Lte => CrcAlgorithm::Crc8Lte,
            CrcTurboAlgorithm::Crc8Wcdma => CrcAlgorithm::Crc8Wcdma,
            CrcTurboAlgorithm::Crc8Cdma2000 => CrcAlgorithm::Crc8Cdma2000,
            CrcTurboAlgorithm::Crc8Bluetooth => CrcAlgorithm::Crc8Bluetooth,
            CrcTurboAlgorithm::Crc8DvbS2 => CrcAlgorithm::Crc8DvbS2,
            CrcTurboAlgorithm::Crc31Philips => CrcAlgorithm::Crc31Philips,
            CrcTurboAlgorithm::Crc32Aixm => CrcAlgorithm::Crc32Aixm,
            CrcTurboAlgorithm::Crc32Autosar => CrcAlgorithm::Crc32Autosar,
            CrcTurboAlgorithm::Crc32Base91D => CrcAlgorithm::Crc32Base91D,
            CrcTurboAlgorithm::Crc32Bzip2 => CrcAlgorithm::Crc32Bzip2,
            CrcTurboAlgorithm::Crc32CdRomEdc => CrcAlgorithm::Crc32CdRomEdc,
            CrcTurboAlgorithm::Crc32Cksum => CrcAlgorithm::Crc32Cksum,
            CrcTurboAlgorithm::Crc32Custom => CrcAlgorithm::CrcCustom,
            CrcTurboAlgorithm::Crc32Iscsi => CrcAlgorithm::Crc32Iscsi,
            CrcTurboAlgorithm::Crc32IsoHdlc => CrcAlgorithm::Crc32IsoHdlc,
            CrcTurboAlgorithm::Crc32Jamcrc => CrcAlgorithm::Crc32Jamcrc,
            CrcTurboAlgorithm::Crc32Mef => CrcAlgorithm::Crc32Mef,
            CrcTurboAlgorithm::Crc32Mpeg2 => CrcAlgorithm::Crc32Mpeg2,
            CrcTurboAlgorithm::Crc32Xfer => CrcAlgorithm::Crc32Xfer,
            CrcTurboAlgorithm::CrcCustom => CrcAlgorithm::CrcCustom,
            CrcTurboAlgorithm::Crc64Custom => CrcAlgorithm::CrcCustom,
            CrcTurboAlgorithm::Crc64Ecma182 => CrcAlgorithm::Crc64Ecma182,
            CrcTurboAlgorithm::Crc64GoIso => CrcAlgorithm::Crc64GoIso,
            CrcTurboAlgorithm::Crc64Ms => CrcAlgorithm::Crc64Ms,
            CrcTurboAlgorithm::Crc64Nvme => CrcAlgorithm::Crc64Nvme,
            CrcTurboAlgorithm::Crc64Redis => CrcAlgorithm::Crc64Redis,
            CrcTurboAlgorithm::Crc64We => CrcAlgorithm::Crc64We,
            CrcTurboAlgorithm::Crc64Xz => CrcAlgorithm::Crc64Xz,
        }
    }
}

/// Gets the last error that occurred in the current thread
/// Returns CrcTurboError::Success if no error has occurred
#[no_mangle]
pub extern "C" fn crc_turbo_get_last_error() -> CrcTurboError {
    LAST_ERROR.with(|e| e.get())
}

/// Clears the last error for the current thread
#[no_mangle]
pub extern "C" fn crc_turbo_clear_error() {
    clear_last_error();
}

/// Gets a human-readable error message for the given error code
/// Returns a pointer to a static string (do not free)
#[no_mangle]
pub extern "C" fn crc_turbo_error_message(error: CrcTurboError) -> *const c_char {
    error.message().as_ptr()
}

/// Custom CRC parameters
///
/// Take these from crc_turbo_get_custom_params() and pass them on unmodified. The library does
/// not check, on each call, that algorithm, width, poly, refin and keys belong together: keys
/// must be the ones the library generated for that width, poly and bit order, and algorithm
/// must be the custom variant it returned (or a built-in whose catalogued parameters these are).
/// A struct whose fields were changed can abort the process or give results that differ between
/// CPUs. This is by design, so that checksumming pays for no validation.
#[repr(C)]
pub struct CrcTurboParams {
    pub algorithm: CrcTurboAlgorithm,
    pub width: u8,
    pub poly: u64,
    pub init: u64,
    pub refin: bool,
    pub refout: bool,
    pub xorout: u64,
    pub check: u64,
    pub key_count: u32,
    pub keys: *const u64,
}

/// Fallible conversion from FFI struct to internal struct
///
/// Rejects a null or misaligned key pointer (`NullPointer`), a key count other than 23 or 25
/// (`InvalidKeyCount`), a width other than 5, 8, 16, 31, 32 or 64 (`UnsupportedWidth`) and `refin`
/// differing from `refout` (`MismatchedReflection`), so that no caller-supplied value reaches a
/// panic inside the library.
fn try_params_from_ffi(value: &CrcTurboParams) -> Result<CrcParams, CrcTurboError> {
    if value.keys.is_null() || !value.keys.is_aligned() {
        return Err(CrcTurboError::NullPointer);
    }
    if !matches!(value.width, 5 | 8 | 16 | 31 | 32 | 64) {
        return Err(CrcTurboError::UnsupportedWidth);
    }
    if value.refin != value.refout {
        return Err(CrcTurboError::MismatchedReflection);
    }

    // The keys are read only once the count names one of the two supported array sizes, so the
    // read never runs past the array a caller passes with that count.
    let storage = match value.key_count {
        23 => {
            let keys = unsafe { *(value.keys as *const [u64; 23]) };
            crate::CrcKeysStorage::from_keys_fold_256(keys)
        }
        25 => {
            let keys = unsafe { *(value.keys as *const [u64; 25]) };
            crate::CrcKeysStorage::from_keys_fold_future_test(keys)
        }
        _ => return Err(CrcTurboError::InvalidKeyCount),
    };

    let init_algorithm = crate::structs::initial_state(value.width, value.init, value.refin);

    Ok(CrcParams {
        algorithm: value.algorithm.into(),
        name: "custom", // C interface doesn't need the name field
        width: value.width,
        poly: value.poly,
        init: value.init,
        init_algorithm,
        refin: value.refin,
        refout: value.refout,
        xorout: value.xorout & crate::combine::mask(value.width),
        check: value.check,
        keys: storage,
    })
}

// Convert from FFI struct to internal struct (legacy, may panic)
// For backwards compatibility, but prefer try_params_from_ffi
impl From<CrcTurboParams> for CrcParams {
    fn from(value: CrcTurboParams) -> Self {
        try_params_from_ffi(&value)
            .expect("Invalid CRC parameters: unsupported key count or null pointer")
    }
}

// Convert from internal struct to FFI struct
impl From<CrcParams> for CrcTurboParams {
    fn from(params: CrcParams) -> Self {
        // Create stable key pointer for FFI usage
        let (keys_ptr, key_count) = create_stable_key_pointer(&params.keys);

        CrcTurboParams {
            algorithm: match params.algorithm {
                CrcAlgorithm::Crc16Arc => CrcTurboAlgorithm::Crc16Arc,
                CrcAlgorithm::Crc16Cdma2000 => CrcTurboAlgorithm::Crc16Cdma2000,
                CrcAlgorithm::Crc16Cms => CrcTurboAlgorithm::Crc16Cms,
                CrcAlgorithm::Crc16Dds110 => CrcTurboAlgorithm::Crc16Dds110,
                CrcAlgorithm::Crc16DectR => CrcTurboAlgorithm::Crc16DectR,
                CrcAlgorithm::Crc16DectX => CrcTurboAlgorithm::Crc16DectX,
                CrcAlgorithm::Crc16Dnp => CrcTurboAlgorithm::Crc16Dnp,
                CrcAlgorithm::Crc16En13757 => CrcTurboAlgorithm::Crc16En13757,
                CrcAlgorithm::Crc16Genibus => CrcTurboAlgorithm::Crc16Genibus,
                CrcAlgorithm::Crc16Gsm => CrcTurboAlgorithm::Crc16Gsm,
                CrcAlgorithm::Crc16Ibm3740 => CrcTurboAlgorithm::Crc16Ibm3740,
                CrcAlgorithm::Crc16IbmSdlc => CrcTurboAlgorithm::Crc16IbmSdlc,
                CrcAlgorithm::Crc16IsoIec144433A => CrcTurboAlgorithm::Crc16IsoIec144433A,
                CrcAlgorithm::Crc16Kermit => CrcTurboAlgorithm::Crc16Kermit,
                CrcAlgorithm::Crc16Lj1200 => CrcTurboAlgorithm::Crc16Lj1200,
                CrcAlgorithm::Crc16M17 => CrcTurboAlgorithm::Crc16M17,
                CrcAlgorithm::Crc16MaximDow => CrcTurboAlgorithm::Crc16MaximDow,
                CrcAlgorithm::Crc16Mcrf4xx => CrcTurboAlgorithm::Crc16Mcrf4xx,
                CrcAlgorithm::Crc16Modbus => CrcTurboAlgorithm::Crc16Modbus,
                CrcAlgorithm::Crc16Nrsc5 => CrcTurboAlgorithm::Crc16Nrsc5,
                CrcAlgorithm::Crc16OpensafetyA => CrcTurboAlgorithm::Crc16OpensafetyA,
                CrcAlgorithm::Crc16OpensafetyB => CrcTurboAlgorithm::Crc16OpensafetyB,
                CrcAlgorithm::Crc16Profibus => CrcTurboAlgorithm::Crc16Profibus,
                CrcAlgorithm::Crc16Riello => CrcTurboAlgorithm::Crc16Riello,
                CrcAlgorithm::Crc16SpiFujitsu => CrcTurboAlgorithm::Crc16SpiFujitsu,
                CrcAlgorithm::Crc16T10Dif => CrcTurboAlgorithm::Crc16T10Dif,
                CrcAlgorithm::Crc16Teledisk => CrcTurboAlgorithm::Crc16Teledisk,
                CrcAlgorithm::Crc16Tms37157 => CrcTurboAlgorithm::Crc16Tms37157,
                CrcAlgorithm::Crc16Umts => CrcTurboAlgorithm::Crc16Umts,
                CrcAlgorithm::Crc16Usb => CrcTurboAlgorithm::Crc16Usb,
                CrcAlgorithm::Crc16Xmodem => CrcTurboAlgorithm::Crc16Xmodem,
                CrcAlgorithm::Crc5Usb => CrcTurboAlgorithm::Crc5Usb,
                CrcAlgorithm::Crc5EpcC1G2 => CrcTurboAlgorithm::Crc5EpcC1G2,
                CrcAlgorithm::Crc5G704 => CrcTurboAlgorithm::Crc5G704,
                CrcAlgorithm::Crc8Smbus => CrcTurboAlgorithm::Crc8Smbus,
                CrcAlgorithm::Crc8I4321 => CrcTurboAlgorithm::Crc8I4321,
                CrcAlgorithm::Crc8Rohc => CrcTurboAlgorithm::Crc8Rohc,
                CrcAlgorithm::Crc8GsmA => CrcTurboAlgorithm::Crc8GsmA,
                CrcAlgorithm::Crc8MifareMad => CrcTurboAlgorithm::Crc8MifareMad,
                CrcAlgorithm::Crc8ICode => CrcTurboAlgorithm::Crc8ICode,
                CrcAlgorithm::Crc8Hitag => CrcTurboAlgorithm::Crc8Hitag,
                CrcAlgorithm::Crc8SaeJ1850 => CrcTurboAlgorithm::Crc8SaeJ1850,
                CrcAlgorithm::Crc8Tech3250 => CrcTurboAlgorithm::Crc8Tech3250,
                CrcAlgorithm::Crc8Opensafety => CrcTurboAlgorithm::Crc8Opensafety,
                CrcAlgorithm::Crc8Autosar => CrcTurboAlgorithm::Crc8Autosar,
                CrcAlgorithm::Crc8MaximDow => CrcTurboAlgorithm::Crc8MaximDow,
                CrcAlgorithm::Crc8Nrsc5 => CrcTurboAlgorithm::Crc8Nrsc5,
                CrcAlgorithm::Crc8Darc => CrcTurboAlgorithm::Crc8Darc,
                CrcAlgorithm::Crc8GsmB => CrcTurboAlgorithm::Crc8GsmB,
                CrcAlgorithm::Crc8Lte => CrcTurboAlgorithm::Crc8Lte,
                CrcAlgorithm::Crc8Wcdma => CrcTurboAlgorithm::Crc8Wcdma,
                CrcAlgorithm::Crc8Cdma2000 => CrcTurboAlgorithm::Crc8Cdma2000,
                CrcAlgorithm::Crc8Bluetooth => CrcTurboAlgorithm::Crc8Bluetooth,
                CrcAlgorithm::Crc8DvbS2 => CrcTurboAlgorithm::Crc8DvbS2,
                CrcAlgorithm::Crc31Philips => CrcTurboAlgorithm::Crc31Philips,
                CrcAlgorithm::Crc32Aixm => CrcTurboAlgorithm::Crc32Aixm,
                CrcAlgorithm::Crc32Autosar => CrcTurboAlgorithm::Crc32Autosar,
                CrcAlgorithm::Crc32Base91D => CrcTurboAlgorithm::Crc32Base91D,
                CrcAlgorithm::Crc32Bzip2 => CrcTurboAlgorithm::Crc32Bzip2,
                CrcAlgorithm::Crc32CdRomEdc => CrcTurboAlgorithm::Crc32CdRomEdc,
                CrcAlgorithm::Crc32Cksum => CrcTurboAlgorithm::Crc32Cksum,
                CrcAlgorithm::Crc32Iscsi => CrcTurboAlgorithm::Crc32Iscsi,
                CrcAlgorithm::Crc32IsoHdlc => CrcTurboAlgorithm::Crc32IsoHdlc,
                CrcAlgorithm::Crc32Jamcrc => CrcTurboAlgorithm::Crc32Jamcrc,
                CrcAlgorithm::Crc32Mef => CrcTurboAlgorithm::Crc32Mef,
                CrcAlgorithm::Crc32Mpeg2 => CrcTurboAlgorithm::Crc32Mpeg2,
                CrcAlgorithm::Crc32Xfer => CrcTurboAlgorithm::Crc32Xfer,
                CrcAlgorithm::CrcCustom => CrcTurboAlgorithm::CrcCustom,
                CrcAlgorithm::Crc64Ecma182 => CrcTurboAlgorithm::Crc64Ecma182,
                CrcAlgorithm::Crc64GoIso => CrcTurboAlgorithm::Crc64GoIso,
                CrcAlgorithm::Crc64Ms => CrcTurboAlgorithm::Crc64Ms,
                CrcAlgorithm::Crc64Nvme => CrcTurboAlgorithm::Crc64Nvme,
                CrcAlgorithm::Crc64Redis => CrcTurboAlgorithm::Crc64Redis,
                CrcAlgorithm::Crc64We => CrcTurboAlgorithm::Crc64We,
                CrcAlgorithm::Crc64Xz => CrcTurboAlgorithm::Crc64Xz,
            },
            width: params.width,
            poly: params.poly,
            init: params.init,
            refin: params.refin,
            refout: params.refout,
            xorout: params.xorout,
            check: params.check,
            key_count,
            keys: keys_ptr,
        }
    }
}

/// The library's algorithm for a C enum value, or `UnsupportedAlgorithm` for the custom
/// variants, whose parameters the library would otherwise panic looking for.
fn builtin_algorithm(algorithm: CrcTurboAlgorithm) -> Result<CrcAlgorithm, CrcTurboError> {
    match algorithm {
        CrcTurboAlgorithm::CrcCustom
        | CrcTurboAlgorithm::Crc32Custom
        | CrcTurboAlgorithm::Crc64Custom => Err(CrcTurboError::UnsupportedAlgorithm),
        builtin => Ok(builtin.into()),
    }
}

/// Creates a new Digest to compute CRC checksums using algorithm
/// Returns NULL for a custom algorithm variant (use crc_turbo_digest_new_with_params)
#[no_mangle]
pub extern "C" fn crc_turbo_digest_new(algorithm: CrcTurboAlgorithm) -> *mut CrcTurboDigestHandle {
    let algorithm = match builtin_algorithm(algorithm) {
        Ok(algorithm) => algorithm,
        Err(error) => {
            set_last_error(error);
            return std::ptr::null_mut();
        }
    };
    clear_last_error();
    let digest = Box::new(Digest::new(algorithm));
    let handle = Box::new(CrcTurboDigestHandle(Box::into_raw(digest)));
    Box::into_raw(handle)
}

/// Creates a new Digest with a custom initial state
/// Returns NULL for a custom algorithm variant
#[no_mangle]
pub extern "C" fn crc_turbo_digest_new_with_init_state(
    algorithm: CrcTurboAlgorithm,
    init_state: u64,
) -> *mut CrcTurboDigestHandle {
    let algorithm = match builtin_algorithm(algorithm) {
        Ok(algorithm) => algorithm,
        Err(error) => {
            set_last_error(error);
            return std::ptr::null_mut();
        }
    };
    clear_last_error();
    let digest = Box::new(Digest::new_with_init_state(algorithm, init_state));
    let handle = Box::new(CrcTurboDigestHandle(Box::into_raw(digest)));
    Box::into_raw(handle)
}

/// Creates a new Digest to compute CRC checksums using custom parameters
/// Returns NULL if parameters are invalid (invalid key count or null pointer)
/// Call crc_turbo_get_last_error() to get the specific error code
#[no_mangle]
pub extern "C" fn crc_turbo_digest_new_with_params(
    params: CrcTurboParams,
) -> *mut CrcTurboDigestHandle {
    clear_last_error();
    match try_params_from_ffi(&params) {
        Ok(crc_params) => {
            let digest = Box::new(Digest::new_with_params(crc_params));
            let handle = Box::new(CrcTurboDigestHandle(Box::into_raw(digest)));
            Box::into_raw(handle)
        }
        Err(error) => {
            set_last_error(error);
            std::ptr::null_mut()
        }
    }
}

/// Updates the Digest with data
/// len may be at most half the address space (PTRDIFF_MAX): a larger one sets LengthTooLarge and
/// leaves the Digest as it was
#[no_mangle]
pub extern "C" fn crc_turbo_digest_update(
    handle: *mut CrcTurboDigestHandle,
    data: *const c_char,
    len: usize,
) {
    if handle.is_null() {
        set_last_error(CrcTurboError::NullPointer);
        return;
    }
    if data.is_null() {
        set_last_error(CrcTurboError::NullPointer);
        return;
    }

    clear_last_error();
    unsafe {
        let digest = &mut *(*handle).0;

        let bytes = match bytes_from_ffi(data.cast(), len) {
            Ok(bytes) => bytes,
            Err(error) => {
                set_last_error(error);
                return;
            }
        };
        digest.update(bytes);
    }
}

/// Calculates the CRC checksum for data that's been written to the Digest
/// Returns 0 on error (e.g. null handle)
#[no_mangle]
pub extern "C" fn crc_turbo_digest_finalize(handle: *mut CrcTurboDigestHandle) -> u64 {
    if handle.is_null() {
        set_last_error(CrcTurboError::NullPointer);
        return 0;
    }

    clear_last_error();
    unsafe {
        let digest = &*(*handle).0;
        digest.finalize()
    }
}

/// Free the Digest resources without finalizing
#[no_mangle]
pub extern "C" fn crc_turbo_digest_free(handle: *mut CrcTurboDigestHandle) {
    if handle.is_null() {
        set_last_error(CrcTurboError::NullPointer);
        return;
    }

    clear_last_error();
    unsafe {
        let handle = Box::from_raw(handle);
        let _ = Box::from_raw(handle.0); // This drops the digest
    }
}

/// Reset the Digest state
#[no_mangle]
pub extern "C" fn crc_turbo_digest_reset(handle: *mut CrcTurboDigestHandle) {
    if handle.is_null() {
        set_last_error(CrcTurboError::NullPointer);
        return;
    }

    clear_last_error();
    unsafe {
        let digest = &mut *(*handle).0;

        digest.reset();
    }
}

/// Finalize and reset the Digest in one operation
/// Returns 0 on error (e.g. null handle)
#[no_mangle]
pub extern "C" fn crc_turbo_digest_finalize_reset(handle: *mut CrcTurboDigestHandle) -> u64 {
    if handle.is_null() {
        set_last_error(CrcTurboError::NullPointer);
        return 0;
    }

    clear_last_error();
    unsafe {
        let digest = &mut *(*handle).0;

        digest.finalize_reset()
    }
}

/// Combine two Digest checksums
#[no_mangle]
pub extern "C" fn crc_turbo_digest_combine(
    handle1: *mut CrcTurboDigestHandle,
    handle2: *mut CrcTurboDigestHandle,
) {
    if handle1.is_null() || handle2.is_null() {
        set_last_error(CrcTurboError::NullPointer);
        return;
    }

    clear_last_error();
    // The second digest is copied out first, so the same handle passed twice never holds a
    // mutable and a shared reference to one object at once.
    unsafe {
        let digest2 = *(*handle2).0;
        let digest1 = &mut *(*handle1).0;
        digest1.combine(&digest2);
    }
}

/// Gets the amount of data processed by the Digest so far
/// Returns 0 on error (e.g. null handle)
#[no_mangle]
pub extern "C" fn crc_turbo_digest_get_amount(handle: *mut CrcTurboDigestHandle) -> u64 {
    if handle.is_null() {
        set_last_error(CrcTurboError::NullPointer);
        return 0;
    }

    clear_last_error();
    unsafe {
        let digest = &*(*handle).0;
        digest.get_amount()
    }
}

/// Gets the current state of the Digest
/// Returns 0 on error (e.g. null handle)
#[no_mangle]
pub extern "C" fn crc_turbo_digest_get_state(handle: *mut CrcTurboDigestHandle) -> u64 {
    if handle.is_null() {
        set_last_error(CrcTurboError::NullPointer);
        return 0;
    }
    clear_last_error();
    unsafe {
        let digest = &*(*handle).0;
        digest.get_state()
    }
}

/// Helper method to calculate a CRC checksum directly for a string using algorithm
/// Returns 0 on error (e.g. null data pointer)
/// len may be at most half the address space (PTRDIFF_MAX): a larger one sets LengthTooLarge
#[no_mangle]
pub extern "C" fn crc_turbo_checksum(
    algorithm: CrcTurboAlgorithm,
    data: *const c_char,
    len: usize,
) -> u64 {
    if data.is_null() {
        set_last_error(CrcTurboError::NullPointer);
        return 0;
    }
    let algorithm = match builtin_algorithm(algorithm) {
        Ok(algorithm) => algorithm,
        Err(error) => {
            set_last_error(error);
            return 0;
        }
    };
    clear_last_error();
    unsafe {
        let bytes = match bytes_from_ffi(data.cast(), len) {
            Ok(bytes) => bytes,
            Err(error) => {
                set_last_error(error);
                return 0;
            }
        };
        crate::checksum(algorithm, bytes)
    }
}

/// Helper method to calculate a CRC checksum directly for data using custom parameters
/// Returns 0 if parameters are invalid or data is null
/// len may be at most half the address space (PTRDIFF_MAX): a larger one sets LengthTooLarge
/// Call crc_turbo_get_last_error() to get the specific error code
/// params must be as crc_turbo_get_custom_params() returned them: their keys are not checked
/// against width and poly on each call (see CrcTurboParams)
#[no_mangle]
pub extern "C" fn crc_turbo_checksum_with_params(
    params: CrcTurboParams,
    data: *const c_char,
    len: usize,
) -> u64 {
    if data.is_null() {
        set_last_error(CrcTurboError::NullPointer);
        return 0;
    }
    match try_params_from_ffi(&params) {
        Ok(crc_params) => {
            clear_last_error();
            unsafe {
                let bytes = match bytes_from_ffi(data.cast(), len) {
                    Ok(bytes) => bytes,
                    Err(error) => {
                        set_last_error(error);
                        return 0;
                    }
                };
                crate::checksum_with_params(crc_params, bytes)
            }
        }
        Err(error) => {
            set_last_error(error);
            0
        }
    }
}

/// Helper method to just calculate a CRC checksum directly for a file using algorithm
/// Returns 0 if path is null or file I/O fails
/// path_len may be at most half the address space (PTRDIFF_MAX): a larger one sets LengthTooLarge
/// Call crc_turbo_get_last_error() to get the specific error code
#[no_mangle]
pub extern "C" fn crc_turbo_checksum_file(
    algorithm: CrcTurboAlgorithm,
    path_ptr: *const u8,
    path_len: usize,
) -> u64 {
    if path_ptr.is_null() {
        set_last_error(CrcTurboError::NullPointer);
        return 0;
    }

    let algorithm = match builtin_algorithm(algorithm) {
        Ok(algorithm) => algorithm,
        Err(error) => {
            set_last_error(error);
            return 0;
        }
    };
    let path = match unsafe { convert_to_string(path_ptr, path_len) } {
        Ok(path) => path,
        Err(error) => {
            set_last_error(error);
            return 0;
        }
    };
    match crate::checksum_file(algorithm, &path, None) {
        Ok(result) => {
            clear_last_error();
            result
        }
        Err(_) => {
            set_last_error(CrcTurboError::IoError);
            0
        }
    }
}

/// Helper method to calculate a CRC checksum directly for a file using custom parameters
/// Returns 0 if parameters are invalid, path is null, or file I/O fails
/// path_len may be at most half the address space (PTRDIFF_MAX): a larger one sets LengthTooLarge
/// Call crc_turbo_get_last_error() to get the specific error code
#[no_mangle]
pub extern "C" fn crc_turbo_checksum_file_with_params(
    params: CrcTurboParams,
    path_ptr: *const u8,
    path_len: usize,
) -> u64 {
    if path_ptr.is_null() {
        set_last_error(CrcTurboError::NullPointer);
        return 0;
    }

    match try_params_from_ffi(&params) {
        Ok(crc_params) => {
            let path = match unsafe { convert_to_string(path_ptr, path_len) } {
                Ok(path) => path,
                Err(error) => {
                    set_last_error(error);
                    return 0;
                }
            };
            match crate::checksum_file_with_params(crc_params, &path, None) {
                Ok(result) => {
                    clear_last_error();
                    result
                }
                Err(_) => {
                    set_last_error(CrcTurboError::IoError);
                    0
                }
            }
        }
        Err(error) => {
            set_last_error(error);
            0
        }
    }
}

/// Combine two CRC checksums using algorithm
#[no_mangle]
pub extern "C" fn crc_turbo_checksum_combine(
    algorithm: CrcTurboAlgorithm,
    checksum1: u64,
    checksum2: u64,
    checksum2_len: u64,
) -> u64 {
    let algorithm = match builtin_algorithm(algorithm) {
        Ok(algorithm) => algorithm,
        Err(error) => {
            set_last_error(error);
            return 0;
        }
    };
    clear_last_error();
    crate::checksum_combine(algorithm, checksum1, checksum2, checksum2_len)
}

/// Combine two CRC checksums using custom parameters
/// Returns 0 if parameters are invalid
/// Call crc_turbo_get_last_error() to get the specific error code
#[no_mangle]
pub extern "C" fn crc_turbo_checksum_combine_with_params(
    params: CrcTurboParams,
    checksum1: u64,
    checksum2: u64,
    checksum2_len: u64,
) -> u64 {
    match try_params_from_ffi(&params) {
        Ok(crc_params) => {
            clear_last_error();
            crate::checksum_combine_with_params(crc_params, checksum1, checksum2, checksum2_len)
        }
        Err(error) => {
            set_last_error(error);
            0
        }
    }
}

/// Returns the custom CRC parameters for a given set of Rocksoft CRC parameters
///
/// If width is not 5, 8, 16, 31, 32 or 64, sets error to UnsupportedWidth; if poly has a bit set at or
/// above bit width, sets error to PolyOutsideWidth; if the library already holds the most key
/// sets it keeps, sets error to KeyStorageFull. In each of those cases the parameters are
/// returned without keys, which every _with_params function rejects.
///
/// The name is not stored or returned; a name that is not UTF-8 sets InvalidUtf8, and the
/// parameters are still returned with their keys.
#[no_mangle]
pub extern "C" fn crc_turbo_get_custom_params(
    name_ptr: *const c_char,
    width: u8,
    poly: u64,
    init: u64,
    reflected: bool,
    xorout: u64,
    check: u64,
) -> CrcTurboParams {
    let without_keys = CrcTurboParams {
        algorithm: CrcTurboAlgorithm::CrcCustom,
        width,
        poly,
        init,
        refin: reflected,
        refout: reflected,
        xorout,
        check,
        key_count: 0,
        keys: std::ptr::null(),
    };

    // Parameters CrcParams::new would panic on are handed back with no keys instead, which every
    // _with_params function rejects with NullPointer.
    let params = match CrcParams::try_new("custom", width, poly, init, reflected, xorout, check) {
        Ok(params) => params,
        Err(error) => {
            set_last_error(match error {
                crate::CrcError::PolyOutsideWidth { .. } => CrcTurboError::PolyOutsideWidth,
                crate::CrcError::MismatchedReflection => CrcTurboError::MismatchedReflection,
                crate::CrcError::UnsupportedWidth(_) | crate::CrcError::MissingParams(_) => {
                    CrcTurboError::UnsupportedWidth
                }
            });
            return without_keys;
        }
    };
    clear_last_error();

    if !name_ptr.is_null() && unsafe { CStr::from_ptr(name_ptr) }.to_str().is_err() {
        set_last_error(CrcTurboError::InvalidUtf8);
    }

    // Create stable key pointer for FFI usage
    let (keys_ptr, key_count) = create_stable_key_pointer(&params.keys);

    // Convert to FFI struct - use CrcCustom for all widths since CrcParams::new now uses it
    CrcTurboParams {
        algorithm: CrcTurboAlgorithm::CrcCustom,
        width: params.width,
        poly: params.poly,
        init: params.init,
        refin: params.refin,
        refout: params.refout,
        xorout: params.xorout,
        check: params.check,
        key_count,
        keys: keys_ptr,
    }
}

/// Gets the target build properties (CPU architecture and fine-tuning parameters) for this algorithm
/// Returns NULL if string conversion fails
/// Call crc_turbo_get_last_error() to get the specific error code
/// The string is allocated for the caller: release it with crc_turbo_free_string()
#[no_mangle]
pub extern "C" fn crc_turbo_get_calculator_target(algorithm: CrcTurboAlgorithm) -> *const c_char {
    let target = get_calculator_target(algorithm.into());

    match std::ffi::CString::new(target) {
        Ok(s) => {
            clear_last_error();
            s.into_raw()
        }
        Err(_) => {
            set_last_error(CrcTurboError::StringConversionError);
            std::ptr::null_mut()
        }
    }
}

/// Frees a string returned by crc_turbo_get_calculator_target()
/// A NULL pointer is ignored
#[no_mangle]
pub extern "C" fn crc_turbo_free_string(string: *mut c_char) {
    if !string.is_null() {
        unsafe { drop(std::ffi::CString::from_raw(string)) };
    }
}

/// Gets the version of this library
/// Returns a pointer to "unknown" if version string is invalid
#[no_mangle]
pub extern "C" fn crc_turbo_get_version() -> *const c_char {
    const VERSION: &CStr =
        match CStr::from_bytes_with_nul(concat!(env!("CARGO_PKG_VERSION"), "\0").as_bytes()) {
            Ok(version) => version,
            // Fallback to "unknown" if version string is malformed
            Err(_) => c"unknown",
        };

    VERSION.as_ptr()
}

/// Calculates the CRC-32/ISCSI checksum (commonly called "crc32c" in many, but not all,
/// implementations).
///
/// https://reveng.sourceforge.io/crc-catalogue/all.htm#crc.cat.crc-32-iscsi
///
/// Returns 0 on error (e.g. null data pointer)
/// len may be at most half the address space (PTRDIFF_MAX): a larger one sets LengthTooLarge
#[no_mangle]
pub extern "C" fn crc_turbo_crc32_iscsi(data: *const c_char, len: usize) -> u32 {
    if data.is_null() {
        set_last_error(CrcTurboError::NullPointer);
        return 0;
    }
    clear_last_error();
    unsafe {
        let bytes = match bytes_from_ffi(data.cast(), len) {
            Ok(bytes) => bytes,
            Err(error) => {
                set_last_error(error);
                return 0;
            }
        };
        crate::crc32_iscsi(bytes)
    }
}

/// Calculates the CRC-32/ISO-HDLC checksum (commonly called "crc32" in many, but not all,
/// implementations).
///
/// https://reveng.sourceforge.io/crc-catalogue/all.htm#crc.cat.crc-32-iso-hdlc
///
/// Returns 0 on error (e.g. null data pointer)
/// len may be at most half the address space (PTRDIFF_MAX): a larger one sets LengthTooLarge
#[no_mangle]
pub extern "C" fn crc_turbo_crc32_iso_hdlc(data: *const c_char, len: usize) -> u32 {
    if data.is_null() {
        set_last_error(CrcTurboError::NullPointer);
        return 0;
    }
    clear_last_error();
    unsafe {
        let bytes = match bytes_from_ffi(data.cast(), len) {
            Ok(bytes) => bytes,
            Err(error) => {
                set_last_error(error);
                return 0;
            }
        };
        crate::crc32_iso_hdlc(bytes)
    }
}

/// Calculates the CRC-64/NVME checksum.
///
/// https://reveng.sourceforge.io/crc-catalogue/all.htm#crc.cat.crc-64-nvme
///
/// Returns 0 on error (e.g. null data pointer)
/// len may be at most half the address space (PTRDIFF_MAX): a larger one sets LengthTooLarge
#[no_mangle]
pub extern "C" fn crc_turbo_crc64_nvme(data: *const c_char, len: usize) -> u64 {
    if data.is_null() {
        set_last_error(CrcTurboError::NullPointer);
        return 0;
    }
    clear_last_error();
    unsafe {
        let bytes = match bytes_from_ffi(data.cast(), len) {
            Ok(bytes) => bytes,
            Err(error) => {
                set_last_error(error);
                return 0;
            }
        };
        crate::crc64_nvme(bytes)
    }
}

/// The `len` bytes at `data`, or `LengthTooLarge` for more than `isize::MAX`, which no slice may
/// span, before anything is read.
///
/// # Safety
/// `data` is not null, and holds `len` readable bytes if `len` is at most `isize::MAX`, unchanged
/// while the slice is in use.
unsafe fn bytes_from_ffi<'a>(data: *const u8, len: usize) -> Result<&'a [u8], CrcTurboError> {
    if len > isize::MAX as usize {
        return Err(CrcTurboError::LengthTooLarge);
    }

    Ok(slice::from_raw_parts(data, len))
}

/// The path at `data`: empty for a null pointer and for invalid UTF-8, which then fails to open.
///
/// # Safety
/// As [`bytes_from_ffi`], but `data` may be null.
unsafe fn convert_to_string(data: *const u8, len: usize) -> Result<String, CrcTurboError> {
    if data.is_null() {
        return Ok(String::new());
    }

    let bytes = bytes_from_ffi(data, len)?;
    Ok(std::str::from_utf8(bytes).unwrap_or_default().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params(width: u8, init: u64, refin: bool, refout: bool, keys: &[u64; 23]) -> CrcTurboParams {
        CrcTurboParams {
            algorithm: CrcTurboAlgorithm::Crc32Custom,
            width,
            poly: 0x04c1_1db7,
            init,
            refin,
            refout,
            xorout: 0,
            check: 0,
            key_count: 23,
            keys: keys.as_ptr(),
        }
    }

    /// Every function that takes a pointer and a length refuses one no object can have, before it reads: the
    /// pointer here is dangling.
    #[test]
    fn a_length_past_isize_max_is_refused_unread() {
        fn refused(call: impl FnOnce() -> u64) {
            clear_last_error();
            assert_eq!(call(), 0);
            assert_eq!(crc_turbo_get_last_error(), CrcTurboError::LengthTooLarge);
        }

        let path = std::ptr::NonNull::<u8>::dangling().as_ptr().cast_const();
        let data = path.cast::<c_char>();
        let iso_hdlc = CrcTurboAlgorithm::Crc32IsoHdlc;
        let custom =
            || crc_turbo_get_custom_params(std::ptr::null(), 32, 0x04c1_1db7, 0, true, 0, 0);
        for len in [isize::MAX as usize + 1, usize::MAX] {
            refused(|| crc_turbo_checksum(iso_hdlc, data, len));
            refused(|| crc_turbo_checksum_with_params(custom(), data, len));
            refused(|| crc_turbo_checksum_file(iso_hdlc, path, len));
            refused(|| crc_turbo_checksum_file_with_params(custom(), path, len));
            refused(|| crc_turbo_crc32_iscsi(data, len).into());
            refused(|| crc_turbo_crc32_iso_hdlc(data, len).into());
            refused(|| crc_turbo_crc64_nvme(data, len));

            let digest = crc_turbo_digest_new(iso_hdlc);
            crc_turbo_digest_update(digest, c"123456789".as_ptr(), 9);
            crc_turbo_digest_update(digest, data, len);
            assert_eq!(crc_turbo_get_last_error(), CrcTurboError::LengthTooLarge);
            assert_eq!(crc_turbo_digest_get_amount(digest), 9);
            assert_eq!(crc_turbo_digest_finalize(digest), 0xcbf4_3926);
            crc_turbo_digest_free(digest);
        }

        // No bytes at all is no error, as before.
        assert_eq!(crc_turbo_checksum(iso_hdlc, data, 0), 0);
        assert_eq!(crc_turbo_get_last_error(), CrcTurboError::Success);
    }

    #[test]
    fn mismatched_reflection_is_rejected_at_the_boundary() {
        let keys = [0u64; 23];
        assert!(matches!(
            try_params_from_ffi(&params(32, 0, true, false, &keys)),
            Err(CrcTurboError::MismatchedReflection)
        ));
        assert!(matches!(
            try_params_from_ffi(&params(32, 0, false, true, &keys)),
            Err(CrcTurboError::MismatchedReflection)
        ));
        assert!(try_params_from_ffi(&params(32, 0, true, true, &keys)).is_ok());
        assert!(try_params_from_ffi(&params(32, 0, false, false, &keys)).is_ok());
    }

    #[test]
    fn a_reflected_init_is_reversed_within_its_width() {
        let keys = [0u64; 23];
        let reflected = try_params_from_ffi(&params(32, 0x1234_5678, true, true, &keys))
            .expect("valid parameters");
        assert_eq!(reflected.init, 0x1234_5678);
        assert_eq!(reflected.init_algorithm, 0x1e6a_2c48);
        let forward = try_params_from_ffi(&params(32, 0x1234_5678, false, false, &keys))
            .expect("valid parameters");
        assert_eq!(forward.init_algorithm, 0x1234_5678);
    }

    #[test]
    fn a_polynomial_outside_its_width_returns_no_keys() {
        let params = crc_turbo_get_custom_params(
            std::ptr::null(),
            32,
            0x1_04c1_1db7,
            0xffff_ffff,
            true,
            0xffff_ffff,
            0,
        );
        assert_eq!(crc_turbo_get_last_error(), CrcTurboError::PolyOutsideWidth);
        assert!(params.keys.is_null());
        assert_eq!(params.key_count, 0);
    }

    #[test]
    fn a_name_that_is_not_utf8_is_reported_and_not_kept() {
        let name = c"\xffcustom";
        let params = crc_turbo_get_custom_params(
            name.as_ptr(),
            32,
            0x04c1_1db7,
            0xffff_ffff,
            true,
            0xffff_ffff,
            0xcbf4_3926,
        );
        assert_eq!(crc_turbo_get_last_error(), CrcTurboError::InvalidUtf8);
        // The parameters still carry the stored keys for this CRC.
        let expected = CrcParams::new(
            "custom",
            32,
            0x04c1_1db7,
            0xffff_ffff,
            true,
            0xffff_ffff,
            0xcbf4_3926,
        );
        let (keys, key_count) = create_stable_key_pointer(&expected.keys);
        assert!(!keys.is_null());
        assert_eq!(params.keys, keys);
        assert_eq!(params.key_count, key_count);
    }

    /// Past its cap the storage refuses a new key set with KeyStorageFull, still returns the
    /// sets it holds, and never moves them. Uses its own storage, so the process-wide one other
    /// tests use is left alone.
    #[test]
    fn the_key_storage_stops_growing_at_its_cap() {
        let storage = Mutex::new(HashSet::new());
        let cap = 4;
        let key_set = |i: u64| crate::CrcKeysStorage::from_keys_fold_256([i; 23]);
        let mut pointers = Vec::new();
        for i in 0..cap as u64 {
            let (ptr, count) = stable_key_pointer_in(&storage, &key_set(i), cap);
            assert!(!ptr.is_null());
            assert_eq!(count, 23);
            pointers.push(ptr);
        }
        clear_last_error();
        let (ptr, count) = stable_key_pointer_in(&storage, &key_set(99), cap);
        assert!(ptr.is_null());
        assert_eq!(count, 0);
        assert_eq!(crc_turbo_get_last_error(), CrcTurboError::KeyStorageFull);
        assert_eq!(storage.lock().unwrap().len(), cap);
        for (i, &expected) in pointers.iter().enumerate() {
            let (ptr, _) = stable_key_pointer_in(&storage, &key_set(i as u64), cap);
            assert_eq!(ptr, expected);
            assert_eq!(unsafe { *ptr.add(22) }, i as u64);
        }
    }

    /// A path that opens but cannot be read (a directory, on Unix) reports IoError rather than
    /// a checksum of what was read before the failure.
    #[test]
    #[cfg_attr(miri, ignore)] // Miri's isolation forbids opening files
    fn a_read_failure_is_an_io_error() {
        let dir = ".";
        assert_eq!(
            crc_turbo_checksum_file(CrcTurboAlgorithm::Crc32IsoHdlc, dir.as_ptr(), dir.len()),
            0
        );
        assert_eq!(crc_turbo_get_last_error(), CrcTurboError::IoError);
    }

    /// CRC-5, CRC-8 and CRC-31 work through every C entry point: built-in and custom
    /// checksums, digests, combines, and the width-7 rejection.
    #[test]
    fn narrow_widths_work_through_the_c_api() {
        let data = b"123456789";
        let ptr = data.as_ptr().cast::<c_char>();
        let len = data.len();

        for (algorithm, check) in [
            (CrcTurboAlgorithm::Crc5Usb, 0x19),
            (CrcTurboAlgorithm::Crc8Smbus, 0xf4),
            (CrcTurboAlgorithm::Crc31Philips, 0x0ce9_e46c),
        ] {
            assert_eq!(crc_turbo_checksum(algorithm, ptr, len), check);
            let digest = crc_turbo_digest_new(algorithm);
            assert!(!digest.is_null());
            crc_turbo_digest_update(digest, ptr, len);
            assert_eq!(crc_turbo_digest_finalize(digest), check);
            crc_turbo_digest_free(digest);
        }

        let head = crc_turbo_checksum(CrcTurboAlgorithm::Crc8Smbus, ptr, 4);
        let tail = crc_turbo_checksum(CrcTurboAlgorithm::Crc8Smbus, ptr.wrapping_add(4), len - 4);
        assert_eq!(
            crc_turbo_checksum_combine(CrcTurboAlgorithm::Crc8Smbus, head, tail, (len - 4) as u64),
            0xf4
        );

        let custom = || {
            crc_turbo_get_custom_params(
                std::ptr::null(),
                31,
                0x04c1_1db7,
                0x7fff_ffff,
                false,
                0x7fff_ffff,
                0x0ce9_e46c,
            )
        };
        let params = custom();
        assert_eq!(crc_turbo_get_last_error(), CrcTurboError::Success);
        assert_eq!(
            crc_turbo_checksum_with_params(params, ptr, len),
            0x0ce9_e46c
        );

        let digest = crc_turbo_digest_new_with_params(custom());
        assert!(!digest.is_null());
        crc_turbo_digest_update(digest, ptr, len);
        assert_eq!(crc_turbo_digest_finalize(digest), 0x0ce9_e46c);
        crc_turbo_digest_free(digest);

        let bad = crc_turbo_get_custom_params(std::ptr::null(), 7, 0x07, 0, false, 0, 0);
        assert_eq!(crc_turbo_get_last_error(), CrcTurboError::UnsupportedWidth);
        assert!(bad.keys.is_null());
        assert_eq!(bad.key_count, 0);
    }
}
