//! A sweep's two forms: its extremes plus a seeded random sample of the middle, or all of it.
//!
//! A test that sweeps a domain (every year, a million floats, every corpus program) calls `Sweep::new()` and draws
//! its cases from it. `npm run test:prerelease` runs the sampled form; `npm run test:release` sets `WB_SWEEP=full` and
//! runs the whole sweep. The sample's seed is new each run (`WB_SEED` replays one) and is printed when the test
//! panics, so a failure found by chance can be found again.

use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};
use wb_base::Rng;

/// The environment variable that holds a seed to replay.
pub const SEED_VAR: &str = "WB_SEED";
/// The environment variable that asks for every case: set to `full`.
pub const SWEEP_VAR: &str = "WB_SWEEP";

/// This process's seed: `WB_SEED` when set, else the clock's. One per process, so one `WB_SEED` replays every test.
fn process_seed() -> u32 {
    static SEED: OnceLock<u32> = OnceLock::new();
    *SEED.get_or_init(|| {
        if let Some(n) = std::env::var(SEED_VAR).ok().and_then(|s| s.trim().parse::<u32>().ok()) {
            return n;
        }
        let t = SystemTime::now().duration_since(UNIX_EPOCH).map_or(1, |d| d.as_nanos());
        (t ^ (t >> 32) ^ (t >> 64)) as u32
    })
}

/// One test's draw of a sweep. Dropping it during a panic prints the seed that replays the run.
pub struct Sweep {
    seed: u32,
    full: bool,
    name: String,
}

impl Sweep {
    /// The sweep of the test now running, as the environment asks for it.
    pub fn new() -> Sweep {
        let name = std::thread::current().name().unwrap_or("?").to_string();
        let full = std::env::var(SWEEP_VAR).is_ok_and(|v| v == "full");
        Sweep {
            seed: process_seed(),
            full,
            name,
        }
    }

    /// A sweep with the given seed and form, whatever the environment says (for this module's own tests).
    pub fn with(seed: u32, full: bool) -> Sweep {
        Sweep {
            seed,
            full,
            name: "?".into(),
        }
    }

    pub fn seed(&self) -> u32 {
        self.seed
    }

    /// True when every case is asked for.
    pub fn full(&self) -> bool {
        self.full
    }

    /// A generator for `salt`-th use in this test: the same seed and salt give the same stream, and different salts
    /// give different ones.
    pub fn rng(&self, salt: u32) -> Rng {
        Rng::new(self.seed ^ salt.wrapping_mul(0x9e37_79b9))
    }

    /// How many cases of a generated stream to run: `sampled` normally, `full` under `WB_SWEEP=full`.
    pub fn count(&self, sampled: usize, full: usize) -> usize {
        if self.full { full } else { sampled }
    }

    /// The integers of `lo..=hi` to run, ascending and without repeats: both ends, each of `extremes` that lies in the
    /// range, and `sample` more drawn from the rest by the seed; all of `lo..=hi` under `WB_SWEEP=full`.
    pub fn ints(&self, lo: i64, hi: i64, extremes: &[i64], sample: usize) -> Vec<i64> {
        self.ints_salted(0, lo, hi, extremes, sample)
    }

    /// `ints`, drawn from the stream of `salt`: two sweeps of one range with different salts sample different middles.
    pub fn ints_salted(&self, salt: u32, lo: i64, hi: i64, extremes: &[i64], sample: usize) -> Vec<i64> {
        assert!(lo <= hi, "an empty range {lo}..={hi}");
        if self.full {
            return (lo..=hi).collect();
        }
        let mut out: Vec<i64> = [lo, hi]
            .into_iter()
            .chain(extremes.iter().copied().filter(|e| (lo..=hi).contains(e)))
            .collect();
        let room = (hi - lo + 1) as usize;
        let want = (out.len() + sample).min(room);
        let mut r = self.rng(salt ^ lo as u32 ^ (hi as u32).rotate_left(16));
        out.sort_unstable();
        out.dedup();
        while out.len() < want {
            let v = r.int(lo, hi);
            if let Err(at) = out.binary_search(&v) {
                out.insert(at, v);
            }
        }
        out
    }

    /// The positions of a list of `len` to run: `ints` over `0..len`, with `edges` the positions of the known-hard
    /// cases.
    pub fn indices(&self, len: usize, edges: &[usize], sample: usize) -> Vec<usize> {
        if len == 0 {
            return Vec::new();
        }
        let edges: Vec<i64> = edges.iter().map(|e| *e as i64).collect();
        self.ints(0, len as i64 - 1, &edges, sample)
            .into_iter()
            .map(|i| i as usize)
            .collect()
    }
}

impl Default for Sweep {
    fn default() -> Self {
        Sweep::new()
    }
}

impl Drop for Sweep {
    fn drop(&mut self) {
        if std::thread::panicking() {
            eprintln!(
                "sweep of {} failed: replay with {SEED_VAR}={} (form: {})",
                self.name,
                self.seed,
                if self.full { "full" } else { "sampled" }
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_seed_gives_the_same_sample() {
        let a = Sweep::with(5, false).ints(1, 9999, &[], 30);
        let b = Sweep::with(5, false).ints(1, 9999, &[], 30);
        assert_eq!(a, b);
        assert_ne!(a, Sweep::with(6, false).ints(1, 9999, &[], 30));
    }

    #[test]
    fn the_extremes_are_always_in_and_the_sample_stays_in_range() {
        for seed in 0..50 {
            let v = Sweep::with(seed, false).ints(1, 9999, &[1600, 1700, 2000, 20000, 0], 25);
            for e in [1, 9999, 1600, 1700, 2000] {
                assert!(v.contains(&e), "seed {seed}: {e}");
            }
            assert!(
                !v.contains(&20000) && !v.contains(&0),
                "an extreme outside the range is dropped"
            );
            assert!(v.windows(2).all(|w| w[0] < w[1]), "ascending, no repeats");
            assert_eq!(v.len(), 5 + 25, "seed {seed}");
        }
    }

    #[test]
    fn the_sample_is_the_whole_range_when_the_range_is_small() {
        let v = Sweep::with(1, false).ints(3, 6, &[4], 100);
        assert_eq!(v, vec![3, 4, 5, 6]);
        assert_eq!(Sweep::with(1, false).ints(7, 7, &[], 3), vec![7]);
    }

    #[test]
    fn a_different_salt_samples_a_different_middle_of_the_same_range() {
        let s = Sweep::with(5, false);
        assert_eq!(s.ints_salted(0, 1, 9999, &[], 30), s.ints(1, 9999, &[], 30));
        let (a, b) = (s.ints_salted(1, 1, 9999, &[], 30), s.ints_salted(2, 1, 9999, &[], 30));
        assert_ne!(a, b);
        assert!(a.contains(&1) && b.contains(&9999));
    }

    #[test]
    fn the_sample_varies_with_the_seed() {
        let mut seen = std::collections::BTreeSet::new();
        for seed in 0..20 {
            seen.extend(Sweep::with(seed, false).ints(1, 1_000_000, &[], 10));
        }
        assert!(seen.len() > 150, "twenty seeds drew {} distinct values", seen.len());
    }

    #[test]
    fn full_is_every_integer_and_every_count() {
        let s = Sweep::with(1, true);
        assert_eq!(s.ints(1, 5, &[2], 1), vec![1, 2, 3, 4, 5]);
        assert_eq!(s.count(10, 1_000_000), 1_000_000);
        assert_eq!(Sweep::with(1, false).count(10, 1_000_000), 10);
    }

    #[test]
    fn indices_keep_both_ends_and_the_edges() {
        let v = Sweep::with(9, false).indices(100, &[40], 5);
        assert!(v.contains(&0) && v.contains(&99) && v.contains(&40));
        assert_eq!(v.len(), 8);
        assert!(Sweep::with(9, false).indices(0, &[], 5).is_empty());
    }

    #[test]
    fn rngs_follow_the_seed_and_the_salt() {
        let draw = |seed, salt| Sweep::with(seed, false).rng(salt).next_u32();
        assert_eq!(draw(3, 1), draw(3, 1));
        assert_ne!(draw(3, 1), draw(3, 2));
        assert_ne!(draw(3, 1), draw(4, 1));
    }
}
