//! The oracle's passes, shared by every test of this binary. The oracle (the tree interpreter) is nearly all of what
//! a corpus run costs, and what it does with a log does not depend on how the C was built: the six builds of the
//! corpus ask for the same passes, and each is made once. Tests that run at the same time share the work too: a
//! test plays the logs no one has started first, and waits only for what is left.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

struct Slot<T> {
    started: AtomicBool,
    /// `None`: making it failed (the oracle panicked), which every asker is told.
    value: OnceLock<Option<Arc<T>>>,
}

/// Values made once for each key, for the life of the process.
pub struct Memo<T> {
    slots: Mutex<HashMap<String, Arc<Slot<T>>>>,
}

impl<T> Memo<T> {
    pub fn new() -> Memo<T> {
        Memo {
            slots: Mutex::new(HashMap::new()),
        }
    }

    fn slot(&self, key: &str) -> Arc<Slot<T>> {
        let mut slots = self.slots.lock().expect("slots");
        slots
            .entry(key.to_string())
            .or_insert_with(|| {
                Arc::new(Slot {
                    started: AtomicBool::new(false),
                    value: OnceLock::new(),
                })
            })
            .clone()
    }

    /// The value of `key`, made by `make` for the first asker; a later one waits for it. `make` must not ask the
    /// memo for the same key.
    pub fn get(&self, key: &str, make: impl FnOnce() -> Option<T>) -> Option<Arc<T>> {
        let slot = self.slot(key);
        slot.started.store(true, Ordering::SeqCst);
        slot.value.get_or_init(|| make().map(Arc::new)).clone()
    }

    /// Calls `visit` once with each position of `keys`: first those that are made or that no one has started, then
    /// the ones another thread was making.
    pub fn each(&self, keys: &[String], mut visit: impl FnMut(usize)) {
        let mut busy = Vec::new();
        for (i, key) in keys.iter().enumerate() {
            let slot = self.slot(key);
            if slot.started.swap(true, Ordering::SeqCst) && slot.value.get().is_none() {
                busy.push(i);
            } else {
                visit(i);
            }
        }
        busy.into_iter().for_each(visit);
    }
}

/// `0..n` in at most `most` runs of near-equal length, each given to `f` on a thread of its own; what they answered,
/// in order. A log is its number, so a split changes no log.
pub fn split<R: Send>(n: u64, most: u64, f: impl Fn(std::ops::Range<u64>) -> R + Sync) -> Vec<R> {
    let runs = most.min(n).max(1);
    let f = &f;
    std::thread::scope(|sc| {
        let threads: Vec<_> = (0..runs)
            .map(|i| sc.spawn(move || f(n * i / runs..n * (i + 1) / runs)))
            .collect();
        threads
            .into_iter()
            .map(|t| t.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
            .collect()
    })
}

mod tests {
    use super::*;
    use std::sync::Barrier;
    use std::sync::atomic::AtomicUsize;

    fn keys(names: &[&str]) -> Vec<String> {
        names.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn a_key_is_made_once_and_another_key_is_its_own() {
        let (memo, made) = (Memo::new(), AtomicUsize::new(0));
        let make = |v: u32| {
            made.fetch_add(1, Ordering::SeqCst);
            Some(v)
        };
        assert_eq!(memo.get("a", || make(1)).as_deref(), Some(&1));
        assert_eq!(memo.get("a", || make(2)).as_deref(), Some(&1));
        assert_eq!(memo.get("b", || make(3)).as_deref(), Some(&3));
        assert_eq!(made.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn a_failure_is_told_to_every_asker() {
        let memo: Memo<u32> = Memo::new();
        assert!(memo.get("a", || None).is_none());
        assert!(memo.get("a", || Some(1)).is_none(), "the first answer stands");
    }

    #[test]
    fn what_another_thread_is_making_is_visited_last_and_everything_once() {
        let memo: Memo<u32> = Memo::new();
        let ks = keys(&["a", "b", "c"]);
        let (begun, finish) = (Barrier::new(2), Barrier::new(2));
        std::thread::scope(|sc| {
            sc.spawn(|| {
                memo.each(&ks[..1], |_| {
                    memo.get("a", || {
                        begun.wait();
                        finish.wait();
                        Some(1)
                    });
                });
            });
            begun.wait();
            let mut seen = Vec::new();
            memo.each(&ks, |i| {
                seen.push(i);
                if seen.len() == 2 {
                    finish.wait();
                }
                memo.get(&ks[i], || Some(9));
            });
            assert_eq!(seen, [1, 2, 0]);
        });
        assert_eq!(memo.get("a", || Some(9)).as_deref(), Some(&1));
    }

    #[test]
    fn a_split_covers_every_log_once_in_order() {
        for (n, most, runs) in [(50, 6, 6), (3, 6, 3), (1, 6, 1), (12, 1, 1)] {
            let parts = split(n, most, |r| r.collect::<Vec<_>>());
            assert_eq!(parts.len(), runs, "{n} logs, at most {most}");
            assert_eq!(parts.concat(), (0..n).collect::<Vec<_>>());
            let (lo, hi) = (parts.iter().map(Vec::len).min(), parts.iter().map(Vec::len).max());
            assert!(hi.expect("a run") - lo.expect("a run") <= 1);
        }
    }
}
