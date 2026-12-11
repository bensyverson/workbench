//! The Rust parser's dump against the frozen goldens the retired JS `parseBench` wrote (2026-12-04), over
//! the corpus, the strings its tests parsed and a seeded mutation fuzz. The JS reference is gone and nothing
//! regenerates the goldens: a change to the parser's output changes a golden by hand, with a written reason.
//!
//! The JS parser knew stage 1 only, so a source written in stage 2 module syntax (`common::stage2`) has no
//! golden to match: the JS parser refused it with E006. Those sources are tested in `modules.rs`.
//! Two mutant hashes (13 and 346, a union case `not(e)` whose field has no name) were changed by hand on
//! 2026-12-04: a one-field case may now omit the field's name (`[case.one-field-binder]`), so `not(e)` parses
//! where the JS parser refused it.
//! On 2026-12-06 (R4mVUm) five corpus dumps (the `prims.bench` legs, which label `Node(type: …)`) and 39
//! mutant hashes were changed by hand: a keyword may label an argument or a record literal field
//! (`[lines.keyword-fields]`), where the JS parser gave E001. Each new hash is the Rust dump's, and each of
//! those mutants holds a `<keyword>:` label (checked by scanning the sources).
//! On 2026-12-08 (iR9eAk) three test strings and 22 mutant hashes were changed by hand: E008's tip now
//! quotes the author's own lines (`messages.rs`), where the JS parser's tip was one fixed sentence. Each
//! new value is the Rust dump's, and each of those sources holds a line that starts with a binary operator.
//! On 2026-12-08 (OBVmQg) three mutant hashes (1460, 1850, 2342) were changed by hand: E008's tip now falls
//! back to the generic sentence when the operator is not first on its line or the line before holds `//`
//! or ends with `;`, so those mutants' message text changed by design, nothing else. Each new hash is the
//! Rust dump's, and each of those sources holds a line that starts with an operator.

//! On 2026-12-08 (8Nsqmz) one test string's dump and five mutant hashes (392, 499, 1441, 2856, 2967) were changed
//! by hand: a `use` followed by no name now says it expects a package name or a quoted file path (a package
//! is named bare, `[lines.imports]`), where it expected a quoted name of either. Each new hash is the Rust
//! dump's, and each of those sources holds a `use` followed by something that is no name.
//! On 2026-12-09 (tYSo4t) one test string's dump and nineteen mutant hashes (264, 299, 951, 1168, 1318, 1352,
//! 1452, 1799, 2516, 2687, 2788, 2900, 3330, 3472, 3541, 3572, 3611, 3734, 3791) were changed by hand: E012's
//! tip now lists the hex formats beside the decimal ones (`[str.hex]`), and each of those sources holds an
//! interpolation whose format is still refused, tip and all.
//! On 2026-12-11 (gXnL1Q) one mutant hash (2568) was changed by hand: E001's tip on the words `and` and `or`
//! now names the logic operators `&&` and `||` (`messages.rs`), and this mutant holds `or` as an identifier
//! at the end of a line (`féor` lexes the `é` as E003, then `or` stands where a statement ends). The new
//! hash is the Rust dump's, and that is the only diagnostic of the three whose text changed.

use crate::common;

use bench_syntax::parse;
use common::{big_stack, canonical_dump, dump_hash, goldens, mutate, save_dump, stage2};

#[test]
fn corpus_dumps_match_the_js_parser() {
    big_stack(corpus_dumps);
}

fn corpus_dumps() {
    let corpus = goldens::corpus();
    assert!(corpus.len() >= 60, "the corpus shrank to {}", corpus.len());
    for file in corpus.iter().filter(|f| !stage2(&f.source)) {
        let got = dump_hash(&file.source);
        assert_eq!(
            got,
            file.dump_hash,
            "{}: {}",
            file.path,
            save_dump(&file.path.replace('/', "_"), &file.source)
        );
    }
}

#[test]
fn test_string_dumps_match_the_js_parser() {
    big_stack(test_string_dumps);
}

fn test_string_dumps() {
    let strings = goldens::test_strings();
    assert!(strings.len() >= 300, "the strings shrank to {}", strings.len());
    for (i, (source, want)) in strings.iter().enumerate() {
        if stage2(source) {
            continue;
        }
        let got = canonical_dump(source);
        if got != *want {
            let at = got.bytes().zip(want.bytes()).take_while(|(a, b)| a == b).count();
            let near = |t: &str| t.chars().skip(at.saturating_sub(60)).take(160).collect::<String>();
            panic!(
                "string {i} {:?}: first difference at byte {at}\n  rust: ...{}\n  js:   ...{}\n{}",
                source,
                near(&got),
                near(want),
                save_dump(&format!("string-{i}.json"), source)
            );
        }
    }
}

#[test]
fn mutant_dumps_match_the_js_parser() {
    big_stack(mutant_dumps);
}

/// Stage 1 mutants that do not parse, whose error recovery differs from the JS parser's because the
/// Rust parser knows stage 2 words (`name`, `Name<T`, a case's unnamed field), and (1929, 2026-12-05) a
/// statement `match` arm may be an assignment (`[rec.match-assign]`), so `<expr> = <expr>` in an arm
/// recovers differently. Found by comparing every mutant `stage2` does not skip; each is asserted still
/// to differ and still not to parse.
const RECOVERY_DIFFERS: [usize; 5] = [1929, 2229, 2865, 3289, 3686];

fn mutant_dumps() {
    let (corpus, strings, golden) = (goldens::corpus(), goldens::test_strings(), goldens::mutants());
    let pool = goldens::pool(&corpus, &strings);
    let mutants = mutate::mutants(&pool, golden.seed, golden.count);
    assert_eq!(mutants.len(), golden.hashes.len());
    let (mut compared, mut skipped) = (0, 0);
    for (i, (src, want)) in mutants.iter().zip(&golden.hashes).enumerate() {
        let Some(want) = want else { continue };
        if stage2(src) {
            skipped += 1;
            continue;
        }
        let got = dump_hash(src);
        if RECOVERY_DIFFERS.contains(&i) {
            // A source with a parse error: the tree after recovery follows stage 2 grammar now.
            assert!(!parse(src).ok(), "mutant {i} parses now: compare it");
            assert_ne!(&got, want, "mutant {i} matches its golden now: compare it");
            skipped += 1;
            continue;
        }
        compared += 1;
        assert_eq!(
            &got,
            want,
            "mutant {i} {:?}: {}",
            src.chars().take(80).collect::<String>(),
            save_dump(&format!("mutant-{i}.json"), src)
        );
    }
    // The rest hold a character the JS lexer splits into surrogate halves, or a range past the end; the
    // stage 2 ones (`skipped`) have no golden. Stage 1 keeps most of the pool.
    assert!(
        compared + skipped >= golden.count * 95 / 100 && compared >= golden.count * 75 / 100,
        "only {compared} of {} mutants are comparable",
        golden.count
    );
}
