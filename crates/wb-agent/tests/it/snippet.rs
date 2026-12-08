//! The tool's input: a Bench snippet calling the `wb` verbs as functions, checked and run by bench-eval with nothing but
//! those verbs, or a bare command line as shorthand.

use bench_check::MemorySources;
use wb_agent::{CliAnswer, Document, FileKind, ProgramInfo, World, command_to_snippet, run_input};

/// A workbench stand-in: a text, canned command rows and a log of what was written.
pub struct Fake {
    pub text: String,
    pub writes: Vec<String>,
    pub clis: Vec<Vec<String>>,
    /// The `run(lines)` calls.
    pub runs: Vec<Vec<String>>,
    pub refuse_write: Option<String>,
    /// The text is also the document the snippet sees.
    pub scoped: bool,
    pub kind: FileKind,
    /// The text moved since the agent last read it.
    pub moved: bool,
}

impl Fake {
    pub fn new(text: &str) -> Fake {
        Fake {
            text: text.into(),
            writes: vec![],
            clis: vec![],
            runs: vec![],
            refuse_write: None,
            scoped: false,
            kind: FileKind::Workbench,
            moved: false,
        }
    }

    /// A file of `kind` whose records and functions are in the snippet's scope.
    pub fn open(text: &str, kind: FileKind) -> Fake {
        Fake {
            scoped: true,
            kind,
            ..Fake::new(text)
        }
    }
}

impl World for Fake {
    fn kind(&mut self) -> FileKind {
        self.kind.clone()
    }
    fn moved(&mut self) -> bool {
        self.moved
    }
    fn document(&mut self) -> Option<Document> {
        self.scoped.then(|| Document {
            name: "a.bench".into(),
            text: self.text.clone(),
            sources: MemorySources::new(),
        })
    }
    fn source(&mut self) -> String {
        self.text.clone()
    }
    fn report(&mut self) -> String {
        "file a.bench, status running, nothing listed".into()
    }
    fn cli(&mut self, verb: &[&str], rest: &[String]) -> CliAnswer {
        let args: Vec<String> = verb.iter().map(|s| s.to_string()).chain(rest.iter().cloned()).collect();
        self.clis.push(args.clone());
        CliAnswer {
            text: format!("rows of {}", args.join(" ")),
            exit: 0,
        }
    }
    fn run(&mut self, lines: &[String]) -> String {
        self.runs.push(lines.to_vec());
        format!("ran {} lines", lines.len())
    }
    fn try_text(&mut self, text: &str) -> Result<String, String> {
        if text.contains("BROKEN") {
            Err("a.bench:1:1 A001 broken".into())
        } else {
            Ok(String::new())
        }
    }
    fn write(&mut self, text: &str) -> Result<String, String> {
        if let Some(why) = &self.refuse_write {
            return Err(why.clone());
        }
        self.text = text.into();
        self.writes.push(text.into());
        Ok("applied".into())
    }
}

#[test]
fn a_snippet_calls_the_verbs_and_returns_a_string() {
    let mut w = Fake::new("bench 1\n");
    let r = run_input("let s = source()\nreturn s + \"!\"", &mut w);
    assert!(!r.error, "{}", r.result);
    assert_eq!(r.result, "bench 1\n!");
}

#[test]
fn a_snippet_composes_calls_with_a_loop_and_a_variable() {
    let mut w = Fake::new("x");
    let r = run_input(
        "var out = \"\"\nfor n in 0 ..< 3 {\n  out += check() + \";\"\n}\nreturn out",
        &mut w,
    );
    assert!(!r.error, "{}", r.result);
    assert_eq!(w.clis.len(), 3);
    assert!(r.result.starts_with("rows of check;"), "{}", r.result);
}

#[test]
fn the_command_verbs_pass_their_arguments_to_the_cli() {
    let mut w = Fake::new("x");
    let r = run_input("return play(\"4\") + show() + build()", &mut w);
    assert!(!r.error, "{}", r.result);
    assert_eq!(w.clis[0], vec!["play", "--until", "4", "--last"]);
    assert_eq!(w.clis[1], vec!["show"]);
    assert_eq!(w.clis[2], vec!["bench", "build"]);
}

const DOC: &str = "bench 1\nrecord Pt { x: f64, y: f64 }\nlet K: f64 = 2.0\n/// The squared length.\nfn len2(p: Pt) -> f64 { return p.x * p.x + p.y * p.y }\nfn scaled(p: Pt) -> Pt { return Pt(x: p.x * K, y: p.y * K) }\n";

fn one_program() -> FileKind {
    FileKind::Programs(vec![ProgramInfo {
        name: "lens".into(),
        views: vec!["view crossSection".into(), "view spots".into()],
    }])
}

#[test]
fn a_snippet_calls_the_open_documents_functions_with_bench_values_directly() {
    let mut w = Fake::open(DOC, FileKind::Library(vec![]));
    let r = run_input(
        "let p = scaled(Pt(x: 3.0, y: 4.0))\nreturn \"{len2(p):.1} and {K:.1}\"",
        &mut w,
    );
    assert!(!r.error, "{}", r.result);
    assert_eq!(r.result, "100.0 and 2.0");
    assert!(w.clis.is_empty(), "no command ran: the call is the document's own");
}

#[test]
fn the_document_is_not_changed_by_a_snippet_and_a_constant_cannot_be_assigned() {
    let mut w = Fake::open(DOC, FileKind::Library(vec![]));
    let r = run_input("K = 5.0\nreturn \"x\"", &mut w);
    assert!(r.error, "{}", r.result);
    assert!(
        r.result.contains("line 1"),
        "the finding names the snippet's line: {}",
        r.result
    );
    assert_eq!(w.text, DOC);
    assert!(w.writes.is_empty());
}

#[test]
fn a_finding_in_a_snippet_names_its_own_line_beside_a_long_document() {
    let mut w = Fake::open(DOC, FileKind::Library(vec![]));
    let r = run_input("let a = 1\nlet b = 2\nreturn nonesuch(a)", &mut w);
    assert!(r.error);
    assert!(r.result.contains("line 3 of your code"), "{}", r.result);
}

#[test]
fn a_document_that_does_not_build_leaves_the_verbs_and_says_its_functions_are_out_of_scope() {
    let mut w = Fake::open("bench 1\nfn broken( {\n", FileKind::Workbench);
    let ok = run_input("return source()", &mut w);
    assert!(!ok.error, "{}", ok.result);
    let r = run_input("return \"{len2(1)}\"", &mut w);
    assert!(r.error);
    assert!(r.result.contains("does not build"), "{}", r.result);
}

#[test]
fn run_is_retired_a_function_is_called_directly() {
    let mut w = Fake::open(DOC, FileKind::Library(vec![]));
    let r = run_input("return run(\"len2\", \"[]\")", &mut w);
    assert!(r.error, "run() is no verb now: {}", r.result);
}

#[test]
fn on_a_single_program_file_check_is_the_documents_findings_and_build() {
    let mut w = Fake::open(DOC, one_program());
    let r = run_input("return check()", &mut w);
    assert!(!r.error, "{}", r.result);
    assert_eq!(w.clis, vec![vec!["bench", "check"], vec!["bench", "build"]]);
    assert!(!r.result.contains("no workbench"), "{}", r.result);
}

#[test]
fn on_a_single_program_file_play_runs_its_program_and_prints_the_last_instant() {
    let mut w = Fake::open(DOC, one_program());
    let r = run_input("return play(\"3\")", &mut w);
    assert!(!r.error, "{}", r.result);
    assert_eq!(
        w.clis,
        vec![vec!["bench", "play", "--program", "lens", "--until", "3", "--last"]]
    );
    let mut w = Fake::open(DOC, one_program());
    run_input("return play()", &mut w);
    assert_eq!(w.clis, vec![vec!["bench", "play", "--program", "lens", "--last"]]);
}

#[test]
fn on_a_file_with_no_program_play_runs_its_parameterless_functions() {
    let mut w = Fake::open(DOC, FileKind::Library(vec!["start".into(), "stop".into()]));
    let r = run_input("return play()", &mut w);
    assert!(!r.error, "{}", r.result);
    assert_eq!(
        w.clis,
        vec![vec!["bench", "run", "start"], vec!["bench", "run", "stop"]]
    );
    let mut w = Fake::open(DOC, FileKind::Library(vec![]));
    let r = run_input("return play()", &mut w);
    assert!(r.result.contains("no Program"), "{}", r.result);
    assert!(w.clis.is_empty());
}

#[test]
fn on_a_single_program_file_show_lists_its_programs_views_and_status() {
    let mut w = Fake::open(DOC, one_program());
    let r = run_input("return show()", &mut w);
    assert!(!r.error, "{}", r.result);
    assert!(r.result.contains("single-Program"), "{}", r.result);
    assert!(
        r.result.contains("lens") && r.result.contains("crossSection"),
        "{}",
        r.result
    );
    assert!(
        r.result.contains("status running"),
        "the page's status is in it: {}",
        r.result
    );
    assert!(w.clis.is_empty());
}

#[test]
fn apply_refuses_when_the_text_moved_since_it_was_read_and_edit_does_not() {
    let mut w = Fake::new("old");
    w.moved = true;
    let r = run_input("return apply(\"new\")", &mut w);
    assert!(r.result.contains("changed nothing"), "{}", r.result);
    assert!(r.result.contains("source()"), "it says to read again: {}", r.result);
    assert!(r.result.contains("edit"), "and names the safe verbs: {}", r.result);
    assert!(w.writes.is_empty());
    // edit re-reads the text itself, so it stands
    let e = run_input("return edit(\"old\", \"new\")", &mut w);
    assert!(e.result.contains("applied"), "{}", e.result);
    w.moved = false;
    let ok = run_input("return apply(\"newer\")", &mut w);
    assert!(ok.result.contains("applied"), "{}", ok.result);
}

#[test]
fn a_workbench_file_keeps_the_workbench_commands() {
    let mut w = Fake::open(DOC, FileKind::Workbench);
    run_input("return check() + show() + play()", &mut w);
    assert_eq!(w.clis, vec![vec!["check"], vec!["show"], vec!["play", "--last"]]);
}

#[test]
fn edit_replaces_one_occurrence_and_writes_once() {
    let mut w = Fake::new("let a = 1\nlet b = 2\n");
    let r = run_input("return edit(\"a = 1\", \"a = 5\")", &mut w);
    assert!(!r.error, "{}", r.result);
    assert_eq!(w.writes, vec!["let a = 5\nlet b = 2\n"]);
    assert!(r.result.contains("applied"));
}

#[test]
fn edit_refuses_a_find_that_occurs_twice_or_not_at_all() {
    let mut w = Fake::new("aa");
    let twice = run_input("return edit(\"a\", \"b\")", &mut w);
    assert!(twice.result.contains("2 times"), "{}", twice.result);
    let none = run_input("return edit(\"z\", \"b\")", &mut w);
    assert!(none.result.contains("not found"), "{}", none.result);
    assert!(w.writes.is_empty());
}

#[test]
fn edit_all_applies_the_pairs_in_order_as_one_write_all_or_none() {
    let mut w = Fake::new("one two");
    let r = run_input("return editAll([[\"one\", \"1\"], [\"1 two\", \"1 2\"]])", &mut w);
    assert!(!r.error, "{}", r.result);
    assert_eq!(w.writes, vec!["1 2"], "one write");
    let mut w = Fake::new("one two");
    let r = run_input("return editAll([[\"one\", \"1\"], [\"nope\", \"x\"]])", &mut w);
    assert!(r.result.contains("pair 2"), "{}", r.result);
    assert!(w.writes.is_empty(), "all or none");
}

#[test]
fn apply_builds_first_and_a_text_that_does_not_build_changes_nothing() {
    let mut w = Fake::new("old");
    let r = run_input("return apply(\"BROKEN\")", &mut w);
    assert!(r.result.contains("changed nothing"), "{}", r.result);
    assert!(r.result.contains("A001"));
    assert!(w.writes.is_empty());
    assert_eq!(w.text, "old");
    let ok = run_input("return apply(\"new\")", &mut w);
    assert!(ok.result.contains("applied"));
    assert_eq!(w.text, "new");
}

#[test]
fn a_refused_write_says_why() {
    let mut w = Fake::new("a");
    w.refuse_write = Some("the text moved".into());
    let r = run_input("return edit(\"a\", \"b\")", &mut w);
    assert!(r.result.contains("the text moved"), "{}", r.result);
    assert!(w.writes.is_empty());
}

#[test]
fn a_finding_in_the_snippet_names_its_line_in_the_snippet() {
    let mut w = Fake::new("a");
    let r = run_input("let x = 1\nreturn nonesuch()", &mut w);
    assert!(r.error);
    assert!(r.result.contains("line 2"), "{}", r.result);
    assert!(r.result.contains("did not run"), "{}", r.result);
}

#[test]
fn a_snippet_has_only_the_verbs_no_page_privileges() {
    let mut w = Fake::new("a");
    for code in ["return window()", "return eval(\"1\")", "return fetch(\"x\")"] {
        let r = run_input(code, &mut w);
        assert!(r.error, "{code}: {}", r.result);
    }
}

#[test]
fn a_snippet_that_never_ends_is_stopped_by_the_budget() {
    let mut w = Fake::new("a");
    let r = run_input("var n = 0\nwhile true { n += 1 }\nreturn \"x\"", &mut w);
    assert!(r.error);
    assert!(r.result.contains("steps"), "{}", r.result);
}

#[test]
fn a_snippet_that_returns_no_string_is_told_what_to_return() {
    let mut w = Fake::new("a");
    let r = run_input("let x = 1", &mut w);
    assert!(r.error);
    assert!(r.result.contains("return"), "{}", r.result);
}

#[test]
fn a_bare_command_line_is_shorthand_for_the_snippet() {
    assert_eq!(command_to_snippet("check").as_deref(), Some("return check()"));
    assert_eq!(command_to_snippet("wb show").as_deref(), Some("return show()"));
    assert_eq!(command_to_snippet("play 4").as_deref(), Some("return play(\"4\")"));
    assert_eq!(
        command_to_snippet("edit \"a = 1\" 'a = {2}'").as_deref(),
        Some("return edit(\"a = 1\", \"a = \\{2\\}\")")
    );
    assert_eq!(command_to_snippet("source()"), None, "a call is a snippet");
    assert_eq!(command_to_snippet("let x = check()\nreturn x"), None);
    assert_eq!(command_to_snippet("nonsense words"), None);
}

#[test]
fn a_bare_command_line_runs() {
    let mut w = Fake::new("x");
    let r = run_input("wb check", &mut w);
    assert!(!r.error, "{}", r.result);
    assert!(r.result.contains("rows of check"));
    let e = run_input("edit x y", &mut w);
    assert_eq!(w.text, "y");
    assert!(e.result.contains("applied"));
}
