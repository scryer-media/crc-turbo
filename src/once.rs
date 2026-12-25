// Copyright 2026 the crc-turbo authors. Licensed under MIT or Apache-2.0.

//! A value made once, for a build without `std`, where `std::sync::OnceLock` does not exist.
//!
//! The first caller makes the value; a caller that arrives while it is being made spins until
//! it is there. The values kept in one are a CPU's detected features, the kernels chosen for
//! it, and tables: each is made by a short computation that takes no lock and calls back into
//! nothing that waits on the same cell.

use core::cell::UnsafeCell;
use core::mem::MaybeUninit;
use core::sync::atomic::{AtomicU8, Ordering};

const EMPTY: u8 = 0;
const RUNNING: u8 = 1;
const READY: u8 = 2;
const POISONED: u8 = 3;

pub(crate) struct Once<T> {
    state: AtomicU8,
    value: UnsafeCell<MaybeUninit<T>>,
}

// SAFETY: the value is written once, by the one thread that moved `state` from `EMPTY` to
// `RUNNING`, and is shared only after `state` is `READY`; from then on it is only read. Sharing
// those reads needs `T: Sync`, and the value may be dropped on another thread than made it,
// which needs `T: Send`.
unsafe impl<T: Send + Sync> Sync for Once<T> {}

/// Marks the cell poisoned if the closure making its value unwinds, so that waiting threads
/// stop rather than spin for a value that will not come.
struct Poison<'a>(&'a AtomicU8);

impl Drop for Poison<'_> {
    fn drop(&mut self) {
        self.0.store(POISONED, Ordering::Release);
    }
}

impl<T> Once<T> {
    pub(crate) const fn new() -> Self {
        Self {
            state: AtomicU8::new(EMPTY),
            value: UnsafeCell::new(MaybeUninit::uninit()),
        }
    }

    /// The value, if it has been made.
    #[inline]
    pub(crate) fn get(&self) -> Option<&T> {
        if self.state.load(Ordering::Acquire) == READY {
            // SAFETY: as in `call_once`
            Some(unsafe { (*self.value.get()).assume_init_ref() })
        } else {
            None
        }
    }

    /// The value, made with `init` by the first caller.
    ///
    /// # Panics
    ///
    /// If an earlier `init` panicked.
    #[inline]
    pub(crate) fn call_once(&self, init: impl FnOnce() -> T) -> &T {
        if self.state.load(Ordering::Acquire) != READY {
            self.make(init);
        }
        // SAFETY: `state` is `READY`, which is stored only after the value is written, and
        // nothing writes it again
        unsafe { (*self.value.get()).assume_init_ref() }
    }

    #[cold]
    fn make(&self, init: impl FnOnce() -> T) {
        loop {
            match self.state.compare_exchange_weak(
                EMPTY,
                RUNNING,
                Ordering::Acquire,
                Ordering::Acquire,
            ) {
                Ok(_) => {
                    let poison = Poison(&self.state);
                    let value = init();
                    // SAFETY: this thread moved `state` to `RUNNING`, so no other writes the
                    // value, and none reads it before `READY`
                    unsafe { (*self.value.get()).write(value) };
                    core::mem::forget(poison);
                    self.state.store(READY, Ordering::Release);
                    return;
                }
                Err(READY) => return,
                Err(POISONED) => panic!("the value's initializer panicked"),
                Err(_) => core::hint::spin_loop(),
            }
        }
    }
}

impl<T> Drop for Once<T> {
    fn drop(&mut self) {
        if *self.state.get_mut() == READY {
            // SAFETY: `READY` means the value was written, and `&mut self` that nothing else
            // holds it
            unsafe { self.value.get_mut().assume_init_drop() };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Once;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Barrier};

    #[test]
    fn the_value_is_made_by_the_first_call_only() {
        let once = Once::new();
        assert_eq!(once.get(), None);
        assert_eq!(*once.call_once(|| 7), 7);
        assert_eq!(once.get(), Some(&7));
        assert_eq!(*once.call_once(|| 9), 7);
    }

    /// Threads released together all get the one value, and its initializer ran once.
    #[test]
    #[cfg_attr(target_family = "wasm", ignore = "spawns threads")]
    fn racing_callers_share_one_value() {
        let threads = if cfg!(miri) { 4 } else { 16 };
        let once = Arc::new(Once::new());
        let runs = Arc::new(AtomicUsize::new(0));
        let start = Arc::new(Barrier::new(threads));
        let handles: Vec<_> = (0..threads)
            .map(|n| {
                let (once, runs, start) = (once.clone(), runs.clone(), start.clone());
                std::thread::spawn(move || {
                    start.wait();
                    **once.call_once(|| {
                        runs.fetch_add(1, Ordering::Relaxed);
                        Box::new(n)
                    })
                })
            })
            .collect();
        let values: Vec<usize> = handles.into_iter().map(|h| h.join().unwrap()).collect();
        assert_eq!(runs.load(Ordering::Relaxed), 1);
        assert!(values.iter().all(|&v| v == values[0]));
    }

    /// A value that owns memory is dropped with its cell, and an unused cell drops nothing.
    #[test]
    fn the_value_is_dropped_with_the_cell() {
        let marker = Arc::new(());
        let once = Once::new();
        once.call_once(|| marker.clone());
        assert_eq!(Arc::strong_count(&marker), 2);
        drop(once);
        assert_eq!(Arc::strong_count(&marker), 1);
        drop(Once::<Arc<()>>::new());
    }

    #[test]
    #[cfg_attr(target_family = "wasm", ignore = "spawns threads")]
    fn a_panicking_initializer_poisons_the_cell() {
        let once = Arc::new(Once::<u32>::new());
        let first = once.clone();
        assert!(std::thread::spawn(move || {
            first.call_once(|| panic!("no value"));
        })
        .join()
        .is_err());
        let second = once.clone();
        assert!(std::thread::spawn(move || *second.call_once(|| 1))
            .join()
            .is_err());
    }
}
