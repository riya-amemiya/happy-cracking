use std::cell::Cell;
use std::hint;
use std::num::NonZero;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread;

#[cfg(test)]
mod tests;

const BLOCKS: u128 = 1024;

static THREADS: OnceLock<usize> = OnceLock::new();
static BUSY: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    static HELPER: Cell<bool> = const { Cell::new(false) };
}

pub trait Index: Copy + Send + Sync {
    fn to_wide(self) -> u128;

    fn from_wide(wide: u128) -> Self;
}

impl Index for usize {
    fn to_wide(self) -> u128 {
        self as u128
    }

    fn from_wide(wide: u128) -> Self {
        wide as usize
    }
}

impl Index for u64 {
    fn to_wide(self) -> u128 {
        u128::from(self)
    }

    fn from_wide(wide: u128) -> Self {
        wide as u64
    }
}

impl Index for u128 {
    fn to_wide(self) -> u128 {
        self
    }

    fn from_wide(wide: u128) -> Self {
        wide
    }
}

#[must_use]
pub fn threads() -> usize {
    *THREADS.get_or_init(|| thread::available_parallelism().map_or(1, NonZero::get))
}

#[must_use]
pub fn on_helper() -> bool {
    HELPER.get()
}

pub struct Lease {
    helpers: usize,
}

impl Lease {
    #[must_use]
    pub fn helpers(&self) -> usize {
        self.helpers
    }
}

impl Drop for Lease {
    fn drop(&mut self) {
        BUSY.fetch_sub(self.helpers, Ordering::AcqRel);
    }
}

#[must_use]
pub fn lease(want: usize) -> Lease {
    let limit = threads();
    let mut busy = BUSY.load(Ordering::Acquire);
    loop {
        let helpers = want.min(limit.saturating_sub(busy));
        match BUSY.compare_exchange_weak(busy, busy + helpers, Ordering::AcqRel, Ordering::Acquire)
        {
            Ok(_) => return Lease { helpers },
            Err(now) => busy = now,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Scope<'scope, 'env: 'scope> {
    inner: &'scope thread::Scope<'scope, 'env>,
}

impl<'scope> Scope<'scope, '_> {
    pub fn spawn<F: FnOnce() + Send + 'scope>(self, work: F) {
        self.inner.spawn(move || {
            HELPER.set(true);
            let spare = hold_spare_blocks();
            work();
            drop(spare);
        });
    }
}

fn hold_spare_blocks() -> [Vec<u8>; 2] {
    hint::black_box([Vec::with_capacity(16), Vec::with_capacity(16)])
}

pub fn scope<'env, F, T>(f: F) -> T
where
    F: for<'scope> FnOnce(Scope<'scope, 'env>) -> T,
{
    thread::scope(|inner| f(Scope { inner }))
}

pub fn run<F: Fn() + Sync>(workers: usize, work: F) {
    let lease = lease(workers.saturating_sub(1));
    scope(|scope| {
        for _ in 0..lease.helpers() {
            scope.spawn(&work);
        }
        work();
    });
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

struct Part {
    start: u128,
    end: u128,
    block: u128,
    next: AtomicU64,
}

impl Part {
    fn split(total: u128, count: usize) -> Vec<Part> {
        let count = count as u128;
        let (size, extra) = (total / count, total % count);
        (0..count)
            .map(|k| {
                let start = k * size + k.min(extra);
                let end = start + size + u128::from(k < extra);
                Part {
                    start,
                    end,
                    block: (end - start).div_ceil(BLOCKS).max(1),
                    next: AtomicU64::new(0),
                }
            })
            .collect()
    }

    fn claim(&self) -> Option<(u128, u128)> {
        let k = u128::from(self.next.fetch_add(1, Ordering::Relaxed));
        let from = self.start.checked_add(k.checked_mul(self.block)?)?;
        (from < self.end).then(|| (from, from + (self.end - from).min(self.block)))
    }
}

struct Halt<'a>(&'a AtomicBool);

impl Drop for Halt<'_> {
    fn drop(&mut self) {
        if thread::panicking() {
            self.0.store(true, Ordering::Relaxed);
        }
    }
}

fn drive<T, S, R, F>(
    parts: &[Part],
    me: usize,
    stop: &AtomicBool,
    state: &mut S,
    f: &F,
) -> Option<R>
where
    T: Index,
    F: Fn(&mut S, T) -> Option<R>,
{
    for k in 0..parts.len() {
        let part = &parts[(me + k) % parts.len()];
        while let Some((from, to)) = part.claim() {
            for i in from..to {
                if stop.load(Ordering::Relaxed) {
                    return None;
                }
                if let Some(found) = f(state, T::from_wide(i)) {
                    return Some(found);
                }
            }
        }
    }
    None
}

pub fn find_map_any_init<T, S, R, I, F>(len: T, init: I, f: F) -> Option<R>
where
    T: Index,
    R: Send,
    I: Fn() -> S + Sync,
    F: Fn(&mut S, T) -> Option<R> + Sync,
{
    let total = len.to_wide();
    if total == 0 {
        return None;
    }
    let lease = lease(threads().min(usize::try_from(total).unwrap_or(usize::MAX)));
    let workers = lease.helpers();
    if workers < 2 {
        drop(lease);
        let mut state = init();
        return (0..total).find_map(|i| f(&mut state, T::from_wide(i)));
    }
    let parts = Part::split(total, workers);
    let stop = AtomicBool::new(false);
    let found = Mutex::new(None);
    let work = |me: usize| {
        let _halt = Halt(&stop);
        let mut state = init();
        if let Some(hit) = drive(&parts, me, &stop, &mut state, &f) {
            stop.store(true, Ordering::Relaxed);
            lock(&found).get_or_insert(hit);
        }
    };
    scope(|scope| {
        for me in 0..workers {
            scope.spawn(move || work(me));
        }
    });
    found.into_inner().unwrap_or_else(PoisonError::into_inner)
}

pub fn find_map_any<T, R, F>(len: T, f: F) -> Option<R>
where
    T: Index,
    R: Send,
    F: Fn(T) -> Option<R> + Sync,
{
    find_map_any_init(len, || (), |(), i| f(i))
}

pub fn find_map_chunks<T, R, F>(items: &[T], size: usize, f: F) -> Option<R>
where
    T: Sync,
    R: Send,
    F: Fn(&[T]) -> Option<R> + Sync,
{
    find_map_any(items.len().div_ceil(size), |k| {
        f(&items[k * size..items.len().min((k + 1) * size)])
    })
}

pub fn map_init<S, R, I, F>(len: usize, init: I, f: F) -> Vec<R>
where
    R: Send,
    I: Fn() -> S + Sync,
    F: Fn(&mut S, usize) -> R + Sync,
{
    let lease = lease(threads().min(len));
    if lease.helpers() < 2 {
        drop(lease);
        let mut state = init();
        return (0..len).map(|i| f(&mut state, i)).collect();
    }
    let next = AtomicUsize::new(0);
    let done = Mutex::new(Vec::with_capacity(len));
    let work = || {
        let mut state = None;
        let mut mine = Vec::new();
        loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            if i >= len {
                break;
            }
            mine.push((i, f(state.get_or_insert_with(&init), i)));
        }
        lock(&done).append(&mut mine);
    };
    scope(|scope| {
        for _ in 0..lease.helpers() {
            scope.spawn(work);
        }
    });
    let mut done = done.into_inner().unwrap_or_else(PoisonError::into_inner);
    done.sort_unstable_by_key(|&(i, _)| i);
    done.into_iter().map(|(_, r)| r).collect()
}

pub fn map<R, F>(len: usize, f: F) -> Vec<R>
where
    R: Send,
    F: Fn(usize) -> R + Sync,
{
    map_init(len, || (), |(), i| f(i))
}
