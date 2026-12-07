//! The one prompt: a pure function of strings, within the sample cap, naming no package's vocabulary.

use wb_agent::{FileKind, MAX_PROMPT_BYTES, PackageText, ProgramInfo, PromptInput, VERBS, build_prompt, host_decls};

fn input<'a>(packages: &'a [PackageText], text: &'a str, request: &'a str) -> PromptInput<'a> {
    PromptInput {
        guide: "THE GUIDE",
        packages,
        text,
        diagnostics: &[],
        request,
        kind: &FileKind::Workbench,
    }
}

#[test]
fn the_prompt_says_which_kind_of_file_is_open() {
    let one = vec![ProgramInfo {
        name: "main".into(),
        views: vec![],
    }];
    let kinds = [FileKind::Programs(one), FileKind::Library(vec![]), FileKind::Workbench];
    let said: Vec<String> = kinds
        .iter()
        .map(|kind| {
            build_prompt(&PromptInput {
                kind,
                ..input(&[], "t", "go")
            })
            .unwrap()
        })
        .collect();
    assert!(said[0].contains("single-Program file"), "{}", said[0]);
    assert!(said[0].contains("`main`"), "it names the Program");
    assert!(said[1].contains("no Program and no workbench"));
    assert!(said[2].contains("a workbench file"));
    assert!(!said[2].contains("single-Program file"));
}

#[test]
fn the_prompt_says_the_files_records_and_functions_are_in_scope_and_names_no_run_verb() {
    let p = build_prompt(&input(&[], "t", "go")).unwrap();
    assert!(p.contains("records and functions"), "{p}");
    assert!(!p.contains("`run(function"), "run() is retired");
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
