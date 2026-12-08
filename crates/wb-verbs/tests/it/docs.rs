//! The verbs page is generated from the table, so it cannot drift: every verb and every argument has words.

use wb_verbs::VERBS;
use wb_verbs::docs::{ARG_DOCS, VERB_NOTES, arg_doc, page, verb_note};

#[test]
fn every_verb_has_a_note_and_every_argument_a_doc() {
    for spec in VERBS {
        assert!(verb_note(spec.verb).is_some(), "verb `{}` has no note", spec.name);
        for name in spec.arg_names() {
            assert!(
                arg_doc(spec.verb, name).is_some_and(|d| !d.is_empty()),
                "`{} {name}=` has no description in wb-verbs/src/docs.rs",
                spec.name
            );
        }
    }
}

#[test]
fn no_doc_describes_what_the_table_lacks() {
    for d in ARG_DOCS {
        for v in d.verbs {
            assert!(
                v.spec().arg_names().any(|n| n == d.arg),
                "docs describe `{} {}=`, which the table does not take",
                v.name(),
                d.arg
            );
        }
    }
    for (v, _) in VERB_NOTES {
        assert!(VERBS.iter().any(|s| s.verb == *v));
    }
}

#[test]
fn the_page_has_one_entry_per_verb_with_each_argument() {
    let text = page();
    assert!(!text.contains("(undocumented)"), "{text}");
    for spec in VERBS {
        assert!(
            text.contains(&format!("\n{}  {}\n", spec.name, spec.summary)),
            "{}",
            spec.name
        );
        for name in spec.arg_names() {
            assert!(text.contains(&format!("    {name}=")), "{} {name}", spec.name);
        }
    }
    for fact in [
        "cents",
        "until `release`",
        "does not consume",
        "\\n",
        "KeyZ",
        "<let>.<key path>",
        "frame units",
    ] {
        assert!(text.contains(fact), "the page says nothing of {fact}");
    }
}
