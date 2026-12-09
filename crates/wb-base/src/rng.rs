//! A seeded generator (mulberry32) whose stream equals the JS kit's seeded streams.

/// mulberry32: a 32-bit state, one `u32` per step, the same stream on every machine and in
/// the JS tests that use it (the retired JS bench-port checker's random.js, `the retired JS run module's test/*-walk.js`).
#[derive(Clone, Debug)]
pub struct Rng {
    state: u32,
}

impl Rng {
    pub fn new(seed: u32) -> Rng {
        Rng { state: seed }
    }
    /// The state now: what a host keeps between draws to carry the stream on (`[decide.rng]`).
    pub fn state(&self) -> u32 {
        self.state
    }
    pub fn next_u32(&mut self) -> u32 {
        self.state = self.state.wrapping_add(0x6d2b79f5);
        let mut t = self.state;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        t ^ (t >> 14)
    }
    /// In [0, 1): `next_u32() / 2^32`, the JS generator's `next()`.
    pub fn next_f64(&mut self) -> f64 {
        self.next_u32() as f64 / 4294967296.0
    }
    /// A float in [lo, hi).
    pub fn between(&mut self, lo: f64, hi: f64) -> f64 {
        lo + self.next_f64() * (hi - lo)
    }
    /// An integer in [lo, hi], both inclusive; `lo` must not exceed `hi`.
    pub fn int(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next_f64() * (hi - lo + 1) as f64).floor() as i64
    }
    /// True with probability `p`.
    pub fn chance(&mut self, p: f64) -> bool {
        self.next_f64() < p
    }
    /// One element of a non-empty slice.
    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[(self.next_f64() * items.len() as f64).floor() as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // From the JS reference, the retired JS bench-port checker's random.js (parity: scripts/parity).
    const STREAMS: [(u32, [u32; 4]); 4] = [
        (0, [1144304738, 1416247, 958946056, 627933444]),
        (1, [2693262067, 11749833, 2265367787, 4213581821]),
        (42, [2581720956, 1925393290, 3661312704, 2876485805]),
        (4294967295, [3850105811, 813802916, 3073704848, 4054706436]),
    ];

    #[test]
    fn matches_the_js_stream() {
        for (seed, want) in STREAMS {
            let mut r = Rng::new(seed);
            let got: Vec<u32> = (0..4).map(|_| r.next_u32()).collect();
            assert_eq!(got, want, "seed {seed}");
        }
    }

    #[test]
    fn floats_are_the_integer_over_2_pow_32() {
        let mut r = Rng::new(1);
        assert_eq!(r.next_f64(), 2693262067.0 / 4294967296.0);
        assert_eq!(r.next_f64(), 11749833.0 / 4294967296.0);
    }

    #[test]
    fn same_seed_same_stream_and_clone_forks() {
        let mut a = Rng::new(7);
        let mut b = Rng::new(7);
        a.next_u32();
        let mut c = a.clone();
        b.next_u32();
        assert_eq!(a.next_u32(), b.next_u32());
        assert_eq!(c.next_u32(), Rng::new(7).tap(2));
    }

    #[test]
    fn helpers_follow_the_js_formulas() {
        // JS: between = lo + next*(hi-lo); int = lo + floor(next*(hi-lo+1)); chance = next < p; pick = xs[floor(next*len)].
        let mut r = Rng::new(42);
        let f = 2581720956.0 / 4294967296.0;
        assert_eq!(r.between(10.0, 20.0), 10.0 + f * 10.0);
        let mut r = Rng::new(42);
        assert_eq!(r.int(-3, 3), -3 + (f * 7.0).floor() as i64);
        let mut r = Rng::new(42);
        assert!(!r.chance(0.5), "0.601 is not below 0.5");
        let mut r = Rng::new(42);
        assert!(r.chance(0.7));
        let mut r = Rng::new(42);
        assert_eq!(*r.pick(&["a", "b", "c", "d", "e"]), "d");
    }

    #[test]
    fn int_stays_in_range_and_hits_both_ends() {
        let mut r = Rng::new(3);
        let mut seen = [false; 4];
        for _ in 0..200 {
            let v = r.int(5, 8);
            assert!((5..=8).contains(&v));
            seen[(v - 5) as usize] = true;
        }
        assert!(seen.iter().all(|s| *s));
        assert_eq!(r.int(9, 9), 9);
    }

    impl Rng {
        /// The nth next_u32 from this state, for the fork test.
        fn tap(mut self, n: usize) -> u32 {
            let mut v = 0;
            for _ in 0..n {
                v = self.next_u32();
            }
            v
        }
    }
}
