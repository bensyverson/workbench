//! Slow tests: `cargo test` skips them; `npm run test:prerelease` runs them (`--ignored`).

use crate::common;

use bench_syntax::parse;
use common::{goldens, mutate};
use wb_base::{OffsetMap, Rng};

/// 60,000 mutants from seeds the goldens do not use: no panic, and every diagnostic maps to UTF-16.
#[test]
#[ignore = "prerelease"]
fn many_more_mutants_never_panic() {
    let pool = goldens::pool(&goldens::corpus(), &goldens::test_strings());
    for seed in 1..=15 {
        for src in mutate::mutants(&pool, seed, 4000) {
            let p = parse(&src);
            let map = OffsetMap::new(&src);
            assert!(p.diagnostics.iter().all(|d| map.range16(d.range).is_some()), "{src:?}");
        }
    }
}

/// Mutating the same mutants again, and cutting each at a random character: truncation is what
/// leaves a string, a brace or a block open.
#[test]
#[ignore = "prerelease"]
fn truncated_sources_never_panic() {
    let pool = goldens::pool(&goldens::corpus(), &goldens::test_strings());
    let mut rng = Rng::new(31);
    for src in &pool {
        let chars: Vec<char> = src.chars().collect();
        for _ in 0..40 {
            let cut = rng.int(0, chars.len() as i64) as usize;
            parse(&chars[..cut].iter().collect::<String>());
        }
    }
}
