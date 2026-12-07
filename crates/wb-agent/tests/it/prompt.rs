//! The one prompt: a pure function of strings, within the sample cap, naming no package's vocabulary.

use wb_agent::{MAX_PROMPT_BYTES, PackageText, PromptInput, VERBS, build_prompt, host_decls};

fn input<'a>(packages: &'a [PackageText], text: &'a str, request: &'a str) -> PromptInput<'a> {
    PromptInput {
        guide: "THE GUIDE",
        packages,
        text,
        diagnostics: &[],
        request,
    }
}

#[test]
fn the_prompt_holds_the_guide_the_files_the_text_and_the_request() {
    let pk = [PackageText {
        label: "optics".into(),
        files: vec![("optics.bench".into(), "pub let lens = 1".into())],
    }];
    let diags = ["a.bench:2:1 A001 something".to_string()];
    let p = build_prompt(&PromptInput {
        diagnostics: &diags,
        ..input(&pk, "bench 1\nlet a = 1", "make it blue")
    })
    .unwrap();
    assert!(p.contains("THE GUIDE"));
    assert!(p.contains("## Package optics"));
    assert!(p.contains("optics.bench"));
    assert!(p.contains("pub let lens = 1"));
    assert!(p.contains("let a = 1"));
    assert!(p.contains("A001 something"));
    assert!(p.trim_end().ends_with("make it blue"));
}

#[test]
fn an_empty_request_is_refused() {
    assert!(build_prompt(&input(&[], "t", "   ")).is_err());
}

#[test]
fn a_prompt_over_the_cap_is_refused_with_its_size() {
    let big = "x".repeat(MAX_PROMPT_BYTES);
    let e = build_prompt(&input(&[], &big, "go")).unwrap_err();
    assert!(e.contains("bytes"), "{e}");
    assert!(e.contains(&MAX_PROMPT_BYTES.to_string()), "{e}");
}

#[test]
fn a_text_with_backticks_is_fenced_with_more() {
    let p = build_prompt(&input(&[], "a ``` b", "go")).unwrap();
    assert!(p.contains("````"), "{p}");
}

#[test]
fn the_prompt_says_what_each_verb_does_and_names_no_other() {
    let p = build_prompt(&input(&[], "t", "go")).unwrap();
    for (name, _) in VERBS {
        assert!(p.contains(&format!("`{name}(")), "the prompt does not name {name}");
    }
    // every function the prompt lists as a verb is declared to the checker, and the reverse
    let decls = host_decls();
    for (name, _) in VERBS {
        assert!(decls.contains(&format!("fn {name}(")), "{name} is not declared");
    }
    assert_eq!(decls.matches("fn ").count(), VERBS.len());
}

#[test]
fn the_prompt_names_no_package_of_its_own() {
    let p = build_prompt(&input(&[], "t", "go")).unwrap();
    for word in ["Lens", "DMG", "synth", "fields", "game", "shader", "optics"] {
        assert!(
            !p.to_lowercase().contains(&word.to_lowercase()),
            "the instructions say {word}"
        );
    }
}
