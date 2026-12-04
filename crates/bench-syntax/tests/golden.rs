//! The Rust parser's dump against what kit/bench's `parseBench` gave, over the corpus, the strings
//! kit/bench's tests parse and a seeded mutation fuzz. The goldens come from
//! `node scripts/parity/parity.js bench-parse`; to read a JS dump next to a Rust one on a failure,
//! `node scripts/parity/bench-parse.js dump corpus <path>` (or `string <n>`, `mutant <n>`).

mod common;

use common::{big_stack, canonical_dump, dump_hash, goldens, mutate, save_dump};

#[test]
fn corpus_dumps_match_the_js_parser() {
    big_stack(corpus_dumps);
}

fn corpus_dumps() {
    let corpus = goldens::corpus();
    assert!(corpus.len() >= 60, "the corpus shrank to {}", corpus.len());
    for file in &corpus {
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

fn mutant_dumps() {
    let (corpus, strings, golden) = (goldens::corpus(), goldens::test_strings(), goldens::mutants());
    let pool = goldens::pool(&corpus, &strings);
    let mutants = mutate::mutants(&pool, golden.seed, golden.count);
    assert_eq!(mutants.len(), golden.hashes.len());
    let mut compared = 0;
    for (i, (src, want)) in mutants.iter().zip(&golden.hashes).enumerate() {
        let Some(want) = want else { continue };
        compared += 1;
        let got = dump_hash(src);
        assert_eq!(
            &got,
            want,
            "mutant {i} {:?}: {}",
            src.chars().take(80).collect::<String>(),
            save_dump(&format!("mutant-{i}.json"), src)
        );
    }
    // The rest hold a character the JS lexer splits into surrogate halves, or a range past the end.
    assert!(
        compared >= golden.count * 95 / 100,
        "only {compared} of {} mutants are comparable",
        golden.count
    );
}
