//! The seeded mutation generator, the same one the retired `bench-parse.js` ran to write the goldens: operations
//! on code points, drawing from mulberry32, so both languages make the same mutants.

use wb_base::Rng;

const JUNK: [&str; 18] = [
    "{",
    "}",
    "(",
    ")",
    "\"",
    "'",
    "\n",
    "//",
    "/*",
    "..",
    ">>",
    "é",
    "\u{1F600}",
    "{x:",
    "0x",
    "1e",
    "\\q",
    ";",
];

/// `count` mutants of strings drawn from `pool`.
pub fn mutants(pool: &[String], seed: u32, count: usize) -> Vec<String> {
    let mut rng = Rng::new(seed);
    let mut rnd = |n: usize| rng.int(0, n as i64 - 1) as usize;
    (0..count)
        .map(|_| {
            let mut s: Vec<char> = pool[rnd(pool.len())].chars().collect();
            for _ in 0..1 + rnd(3) {
                let at = rnd(s.len() + 1);
                match rnd(3) {
                    0 => {
                        let from = (at + 1 + rnd(4)).min(s.len());
                        s.drain(at..from);
                    }
                    1 => {
                        let junk: Vec<char> = JUNK[rnd(JUNK.len())].chars().collect();
                        s.splice(at..at, junk);
                    }
                    _ => {
                        let to = (at + 1 + rnd(30)).min(s.len());
                        let copy = s[at..to].to_vec();
                        s.splice(at..at, copy);
                    }
                }
            }
            s.into_iter().collect()
        })
        .collect()
}
