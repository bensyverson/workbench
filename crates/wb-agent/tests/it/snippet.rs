//! The tool's input: a Bench snippet calling the `wb` verbs as functions, checked and run by bench-eval with nothing but
//! those verbs, or a bare command line as shorthand.

use wb_agent::{CliAnswer, World, command_to_snippet, run_input};

/// A workbench stand-in: a text, canned command rows and a log of what was written.
pub struct Fake {
    pub text: String,
    pub writes: Vec<String>,
    pub clis: Vec<Vec<String>>,
    pub refuse_write: Option<String>,
}

impl Fake {
    pub fn new(text: &str) -> Fake {
        Fake {
            text: text.into(),
            writes: vec![],
            clis: vec![],
            refuse_write: None,
        }
    }
}

impl World for Fake {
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
    let r = run_input("return play(\"4\") + run(\"main\", \"[1]\") + show() + build()", &mut w);
    assert!(!r.error, "{}", r.result);
    assert_eq!(w.clis[0], vec!["play", "--until", "4", "--last"]);
    assert_eq!(w.clis[1], vec!["bench", "run", "main", "[1]"]);
    assert_eq!(w.clis[2], vec!["show"]);
    assert_eq!(w.clis[3], vec!["bench", "build"]);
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
