//! Red probes from the independent review of commit 8a18b9ad (rev49-mod). Each fails today and
//! is ignored until its finding is fixed; the fix removes the `ignore`.
//!
//! The golden tests skip a source when `common::stage2` says it is stage 2, to keep the stage 1
//! parity oracle honest. The heuristic is wider than stage 2, so stage 1 sources lose their check.

mod common;
use common::{big_stack, dump_hash, goldens, mutate, stage2};

#[test]
#[ignore = "red probe for AhbIZw (rev49-mod)"]
fn red_probe_stage2_skip_does_not_skip_matching_corpus_files() {
    // A corpus file that the Rust parser still dumps exactly as the JS parser did is stage 1 for
    // the oracle's purpose and must be compared, not skipped (19 of 50 skipped files today).
    big_stack(|| {
        let skipped_but_equal: Vec<String> = goldens::corpus()
            .into_iter()
            .filter(|f| stage2(&f.source) && dump_hash(&f.source) == f.dump_hash)
            .map(|f| f.path)
            .collect();
        assert!(
            skipped_but_equal.is_empty(),
            "skipped though equal: {skipped_but_equal:?}"
        );
    });
}

#[test]
#[ignore = "red probe for AhbIZw (rev49-mod)"]
fn red_probe_stage2_skip_does_not_skip_matching_mutants() {
    // 261 of the 577 skipped mutants still match their golden hash.
    big_stack(|| {
        let (corpus, strings, golden) = (goldens::corpus(), goldens::test_strings(), goldens::mutants());
        let pool = goldens::pool(&corpus, &strings);
        let mutants = mutate::mutants(&pool, golden.seed, golden.count);
        let wrongly = mutants
            .iter()
            .zip(&golden.hashes)
            .filter(|(src, want)| want.as_ref().is_some_and(|w| stage2(src) && &dump_hash(src) == w))
            .count();
        assert_eq!(wrongly, 0, "mutants skipped though they still match their golden");
    });
}

#[test]
#[ignore = "red probe for AhbIZw (rev49-mod)"]
fn red_probe_stage2_does_not_take_a_comparison_for_a_generic() {
    // `a<b` is a stage 1 comparison, not `Name<T>`.
    assert!(!stage2("bench 1\nfn f(a: int, b: int) -> bool { return a<b }\n"));
}

#[test]
#[ignore = "red probe for AhbIZw (rev49-mod)"]
fn red_probe_stage2_needs_a_whole_word_for_a_declaration() {
    // `files.push(x)` and `names` at a line start are stage 1 identifiers, not `file`/`name`.
    assert!(!stage2("bench 1\nfn f(files: [int]) {\n  files\n    .count\n}\n"));
    assert!(!stage2("bench 1\nfn f(names: [int]) {\n  names\n    .count\n}\n"));
}

#[test]
#[ignore = "red probe for AhbIZw (rev49-mod)"]
fn red_probe_stage2_ignores_dots_in_comments_and_strings() {
    assert!(!stage2("bench 1\nfn f() -> String { return \"wait...\" }\n"));
}
