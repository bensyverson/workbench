use wb_base::Severity;
use wb_book::names::{ControlName, Names, Probe, ProbeError, ProbeKind, ValueTy};
use wb_book::{Book, Finding, check_book};

struct Fake;

const MAIN: &str = "bench 1\nlet design = 1\nlet x = 2\nlet x = 2\nlet gain = 3\n";

impl Probe for Fake {
    fn file_text(&self, path: &str) -> Option<String> {
        (path == "main.bench").then(|| MAIN.to_owned())
    }
    fn declaration_count(&self, file: &str, name: &str) -> usize {
        if file != "main.bench" {
            return 0;
        }
        MAIN.lines().filter(|l| l.starts_with(&format!("let {name} "))).count()
    }
    fn set_param(&self, name: &str, value: &wb_book::Value) -> Result<(), ProbeError> {
        match value {
            wb_book::Value::Number(n) if (0.7..=22.0).contains(n) => Ok(()),
            wb_book::Value::Number(_) => Err(ProbeError::new(ProbeKind::Value, format!("{name}: outside 0.7...22"))),
            _ => Err(ProbeError::new(ProbeKind::Value, "not a number")),
        }
    }
    fn set_path(&self, address: &str, _: &wb_book::Value) -> Result<(), ProbeError> {
        match address {
            "design.f" => Ok(()),
            "design.bad" => Err(ProbeError::new(ProbeKind::Check, "A007 after the write")),
            _ => Err(ProbeError::new(ProbeKind::Name, format!("no place {address}"))),
        }
    }
    fn check_edit(&self, _file: &str, text: &str) -> Result<(), String> {
        if text.contains("BAD") {
            Err("A002 unknown type".into())
        } else {
            Ok(())
        }
    }
    fn check_source(&self, text: &str) -> Result<(), String> {
        if text.contains("BAD") {
            Err("A002 unknown type".into())
        } else {
            Ok(())
        }
    }
}

fn names() -> Names {
    let c = |name: &str, kind: &str, buttons: &[&str], triggers: usize, value: ValueTy| ControlName {
        name: name.into(),
        kind: kind.into(),
        buttons: buttons.iter().map(|s| (*s).to_owned()).collect(),
        triggers,
        value,
    };
    Names {
        programs: vec!["main".into(), "alt".into()],
        examples: vec!["preset".into()],
        params: vec!["fnumber".into()],
        roots: vec!["design".into()],
        controls: vec![
            c("gain", "number", &[], 0, ValueTy::Number { lo: 0.0, hi: 1.0 }),
            c(
                "mode",
                "choice",
                &[],
                0,
                ValueTy::Member(vec!["sine".into(), "saw".into()]),
            ),
            c("pad", "triggers", &[], 4, ValueTy::Any),
            c("transport", "buttons", &["play", "stop"], 0, ValueTy::Any),
            c("label", "text", &[], 0, ValueTy::Text),
            c("flag", "toggle", &[], 0, ValueTy::Bool),
            c("sel", "record", &[], 0, ValueTy::Any),
        ],
        actions: vec!["optimize".into()],
        panes: vec!["spots".into(), "editor".into(), "book".into()],
        files: vec!["main.bench".into()],
        has_clock: true,
    }
}

fn book(pages: &[(&str, &str)]) -> Book {
    let files: Vec<(String, String)> = pages.iter().map(|(p, t)| ((*p).to_owned(), (*t).to_owned())).collect();
    Book::new(&files)
}

/// Findings for one Quick Start made of `body` after a title and a summary.
fn qs(body: &str) -> Vec<Finding> {
    let md = format!("# T\n\nSummary.\n\n{body}\n");
    check_book(&book(&[("book/quick-start.md", &md)]), &names(), &Fake)
}

fn codes(body: &str) -> Vec<&'static str> {
    qs(body).iter().map(|f| f.code).filter(|c| *c != "M012").collect()
}

#[test]
fn every_good_link_form_passes() {
    for l in [
        "wb:open?name=main",
        "wb:open?name=preset",
        "wb:set?param=fnumber&value=8",
        "wb:set?path=design.f&value=3.5",
        "wb:control?name=gain&value=0.5",
        "wb:control?name=mode&value=.saw",
        "wb:control?name=flag&value=true",
        "wb:control?name=label&value=any%20raw%20text",
        "wb:control?name=transport&press=play",
        "wb:control?name=pad&index=3&hold=0.5",
        "wb:action?name=optimize",
        "wb:show?pane=spots",
        "wb:show?pane=editor",
        "wb:reveal?file=main.bench&name=design",
        "wb:reveal?file=main.bench&find=let%20gain",
        "wb:edit?file=main.bench&find=let%20gain&with=let%20gain%20%3D%209",
        "wb:book?page=quick-start",
        "wb:seek?t=2",
        "wb:pause",
        "wb:resume",
        "wb:ask?q=why%20is%20it%20soft",
    ] {
        assert_eq!(codes(&format!("1. [x]({l})")), Vec::<&str>::new(), "{l}");
    }
}

#[test]
fn a_bad_link_has_the_one_code_of_its_kind() {
    for (l, code) in [
        ("wb:frobnicate", "M001"),
        ("wb:open", "M001"),
        ("wb:open?name=nosuch", "M002"),
        ("wb:set?param=nosuch&value=1", "M002"),
        ("wb:set?path=nosuch.f&value=1", "M002"),
        ("wb:control?name=nosuch&value=1", "M002"),
        ("wb:control?name=transport&press=nosuch", "M002"),
        ("wb:action?name=nosuch", "M002"),
        ("wb:show?pane=nosuch", "M002"),
        ("wb:reveal?file=nofile.bench&name=x", "M002"),
        ("wb:reveal?file=main.bench&name=nosuch", "M002"),
        ("wb:set?param=fnumber&value=99", "M003"),
        ("wb:set?param=fnumber&value=fast", "M003"),
        ("wb:control?name=gain&value=2", "M003"),
        ("wb:control?name=gain&value=loud", "M003"),
        ("wb:control?name=mode&value=.square", "M003"),
        ("wb:control?name=mode&value=saw", "M003"),
        ("wb:control?name=flag&value=yes", "M003"),
        ("wb:control?name=pad&index=9&hold=1", "M003"),
        ("wb:control?name=gain&press=play", "M003"),
        ("wb:control?name=transport&value=1", "M003"),
        ("wb:control?name=sel&value=1", "M003"),
        ("wb:control?name=sel&by=3&note=hi", "M003"),
        ("wb:edit?file=main.bench&find=let%20gain&with=#nofence", "M003"),
        ("wb:seek?t=-1", "M004"),
        ("wb:seek?t=soon", "M004"),
        ("wb:reveal?file=main.bench&find=nowhere", "M005"),
        ("wb:reveal?file=main.bench&find=let%20x", "M005"),
        ("wb:reveal?file=main.bench&name=x", "M005"),
        ("wb:edit?file=main.bench&find=nowhere&with=a", "M005"),
        ("wb:edit?file=main.bench&find=let%20gain&with=BAD", "M006"),
        ("wb:set?path=design.bad&value=1", "M006"),
        ("wb:play?log=book/none.json", "M007"),
        ("wb:play?log=book/bad.json", "M007"),
        ("wb:book?page=nosuch", "M010"),
        ("wb:book?page=quick-start&at=nosuch", "M010"),
    ] {
        let md = format!("# T\n\nSummary.\n\n1. [x]({l})\n");
        let b = book(&[("book/quick-start.md", &md), ("book/bad.json", "{not json")]);
        let got: Vec<&str> = check_book(&b, &names(), &Fake)
            .iter()
            .filter(|f| f.severity == Severity::Error)
            .map(|f| f.code)
            .collect();
        assert_eq!(got, [code], "{l}");
    }
}

#[test]
fn a_clockless_workbench_refuses_seek_pause_and_resume() {
    for l in ["wb:seek?t=1", "wb:pause", "wb:resume"] {
        let mut n = names();
        n.has_clock = false;
        let md = format!("# T\n\nS.\n\n1. [x]({l})\n");
        let f = check_book(&book(&[("book/quick-start.md", &md)]), &n, &Fake);
        assert!(f.iter().any(|f| f.code == "M004"), "{l}: {f:?}");
    }
}

#[test]
fn a_finding_names_its_page_line_and_a_did_you_mean() {
    let f = qs("1. [a](wb:open?name=main)\n2. [b](wb:open?name=mian)");
    let m = f.iter().find(|f| f.code == "M002").expect("M002");
    assert_eq!((m.path.as_str(), m.line), ("book/quick-start.md", 6));
    assert!(m.message.contains("mian") && m.fix.contains("main"), "{m:?}");
}

#[test]
fn a_book_link_finds_a_heading_by_its_slug_and_a_page_by_its_stem() {
    let a = "# A\n\nSummary [b](wb:book?page=02-b&at=the-second-part).\n";
    let b = "# B\n\nSummary.\n\n## The second part\n";
    let f = check_book(
        &book(&[("book/quick-start.md", a), ("book/02-b.md", b)]),
        &names(),
        &Fake,
    );
    assert!(f.iter().all(|f| f.code != "M010"), "{f:?}");
}

#[test]
fn a_fence_can_carry_a_value_that_is_too_long_to_read_in_a_link() {
    let body = "1. [x](wb:edit?file=main.bench&find=let%20gain&with=#fix)\n\n```text id=fix\nlet gain = 9\n```";
    assert_eq!(codes(body), Vec::<&str>::new());
    let bad = "1. [x](wb:edit?file=main.bench&find=let%20gain&with=#fix)\n\n```text id=fix\nBAD\n```";
    assert_eq!(codes(bad), ["M006"]);
    let twice = "1. [x](wb:pause)\n\n```text id=a\n1\n```\n\n```text id=a\n2\n```";
    assert!(codes(twice).contains(&"M016"));
}

#[test]
fn a_bench_fence_checks_as_a_whole_file_and_a_quoted_fence_must_occur_in_its_file() {
    assert_eq!(codes("```bench\nbench 1\nlet a = 1\n```"), Vec::<&str>::new());
    assert_eq!(codes("```bench\nBAD\n```"), ["M008"]);
    assert_eq!(
        codes("```bench file=main.bench\nlet design = 1\nlet gain = 3\n```"),
        Vec::<&str>::new()
    );
    assert_eq!(
        codes("```bench file=main.bench\nlet gain = 3\nlet design = 1\n```"),
        ["M009"],
        "in order"
    );
    assert_eq!(codes("```bench file=main.bench\nlet nope = 1\n```"), ["M009"]);
    assert_eq!(codes("```bench file=nofile.bench\nlet a = 1\n```"), ["M002"]);
    // shown as source for now: the reserved component fence is not checked
    assert_eq!(codes("```view name=spots\n```"), Vec::<&str>::new());
}

#[test]
fn the_quick_start_is_a_warning_when_missing_short_of_links_or_long() {
    let none = check_book(&book(&[]), &names(), &Fake);
    assert_eq!(
        none.iter().map(|f| (f.code, f.severity)).collect::<Vec<_>>(),
        [("M011", Severity::Warning)]
    );
    let few = qs("1. [x](wb:pause)");
    assert!(few.iter().any(|f| f.code == "M012" && f.severity == Severity::Warning));
    let three = qs("1. [a](wb:pause)\n2. [b](wb:resume)\n3. [c](wb:seek?t=1)");
    assert!(three.is_empty(), "{three:?}");
    let long = format!(
        "1. [a](wb:pause) [b](wb:resume) [c](wb:seek?t=1) {}",
        "word ".repeat(420)
    );
    assert!(
        qs(&long)
            .iter()
            .any(|f| f.code == "M012" && f.message.contains("words"))
    );
}

#[test]
fn a_chapter_wants_a_live_link_and_a_summary_and_an_outside_link_is_shown_as_text() {
    let qs_md = "# Q\n\nS.\n\n1. [a](wb:pause) [b](wb:resume) [c](wb:seek?t=1)\n";
    let chapter = "# C\n\n## Part\n\n[o](http://example.org) and [g](https://example.org).\n";
    let f = check_book(
        &book(&[("book/quick-start.md", qs_md), ("book/01-c.md", chapter)]),
        &names(),
        &Fake,
    );
    let cs: Vec<&str> = f.iter().map(|f| f.code).collect();
    assert!(
        cs.contains(&"M013") && cs.contains(&"M014") && cs.contains(&"M015"),
        "{cs:?}"
    );
    assert!(f.iter().all(|f| f.severity == Severity::Warning), "{f:?}");
    assert_eq!(f.iter().filter(|f| f.code == "M015").count(), 1, "https is fine");
}

#[test]
fn pages_read_in_order_with_a_title_and_a_summary() {
    let b = book(&[
        ("book/02-b.md", "# Bee\n\nAbout bees.\n\n## Sting\n"),
        ("book/quick-start.md", "# Q\n\nFirst.\n"),
        ("book/contents.md", "# Contents\n\nThe list.\n"),
        ("book/01-a.md", "# Ay\n\nAbout a.\n"),
        ("book/story.json", "[]"),
    ]);
    let stems: Vec<&str> = b.pages().iter().map(|p| p.stem.as_str()).collect();
    assert_eq!(stems, ["quick-start", "contents", "01-a", "02-b"]);
    let p = &b.pages()[3];
    assert_eq!((p.title.as_str(), p.summary.as_deref()), ("Bee", Some("About bees.")));
    assert_eq!(p.headings, ["bee", "sting"]);
}

// ---- review probes (rev71-book) ----

#[test]
fn probe_a_fence_ref_on_an_argument_that_takes_none_is_not_silent() {
    // `#` names a fence only for value=, find= and with= (BOOK.md [book.fence-ref]); anywhere else it must be a finding.
    for l in [
        "wb:set?param=#x&value=8",
        "wb:set?path=#x&value=8",
        "wb:open?name=#x",
        "wb:show?pane=#x",
        "wb:book?page=#x",
        "wb:action?name=#x",
    ] {
        let c = codes(&format!("[a]({l})\n\n```text id=x\nmain\n```"));
        assert!(!c.is_empty(), "{l} passed silently");
        assert!(c.iter().all(|c| *c == "M001"), "{l}: {c:?}");
    }
}

#[test]
fn probe_a_control_value_may_name_a_fence() {
    // [book.fence-ref]: value=#<id> takes the fence body; a `.text` Control is the long-text case.
    let c = codes("[a](wb:control?name=label&value=#long)\n\n```text id=long\nsome long raw text\n```");
    assert!(c.is_empty(), "{c:?}");
    let c = codes("[a](wb:control?name=gain&value=#v)\n\n```text id=v\n9\n```");
    assert_eq!(
        c,
        vec!["M003"],
        "the fence body is checked as the value (9 is out of range)"
    );
}

#[test]
fn probe_hostile_text_never_panics() {
    let alphabet: Vec<char> = "[]()*`#>|-\n \\%wb:?=&.\u{e9}\u{20ac}\u{1f600}1~_h".chars().collect();
    let mut s: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut next = move || {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        s
    };
    for _ in 0..30_000 {
        let n = (next() % 70) as usize;
        let text: String = (0..n)
            .map(|_| alphabet[(next() % alphabet.len() as u64) as usize])
            .collect();
        let md = format!("# T\n\nS.\n\n{text}\n");
        let b = book(&[("book/quick-start.md", &md)]);
        let _ = check_book(&b, &names(), &Fake);
        for (t, _) in b.pages()[0].links() {
            let _ = wb_book::link::classify(t);
        }
    }
    for t in [
        "wb:open?name=%",
        "wb:open?name=%\u{e9}",
        "wb:open?name=%C",
        "wb:open?name=%C3%",
        "wb:open?name=%\u{20ac}\u{20ac}",
        "wb:?",
        "wb:?&&&",
        "wb:set?=1",
        "wb:set?%41=1",
        "WB:",
        "wb",
        "wb:\u{e9}",
        "https:",
        "w\u{e9}:",
    ] {
        let _ = wb_book::link::classify(t);
    }
}

#[test]
fn probe_deep_quote_nesting_does_not_overflow_the_stack() {
    let md = format!("# T\n\nS.\n\n{}x\n", "> ".repeat(200_000));
    let h = std::thread::Builder::new()
        .stack_size(1 << 20)
        .spawn(move || {
            let b = book(&[("book/quick-start.md", &md)]);
            check_book(&b, &names(), &Fake).len()
        })
        .unwrap();
    h.join().expect("a hostile page must not overflow the stack");
}

#[test]
fn probe_a_four_backtick_fence_can_quote_a_three_backtick_fence() {
    let md = "# T\n\nS.\n\n````text\n```text id=x\nhello\n```\n````\n\nafter\n";
    let b = book(&[("book/quick-start.md", md)]);
    let fences = b.pages()[0].fences();
    assert_eq!(fences.len(), 1, "the inner fence is body, not a second fence");
    assert!(fences[0].body.contains("hello"));
}

#[test]
fn timed_probe_repeated_open_brackets_are_not_quadratic() {
    // scaling, not wall time, so a loaded machine does not fail it: four times the input must not cost 16 times
    let best = |n: usize| {
        let md = format!("# T\n\nS.\n\n{}]\n", "[".repeat(n));
        (0..3)
            .map(|_| {
                let t = std::time::Instant::now();
                let b = book(&[("book/quick-start.md", &md)]);
                let _ = check_book(&b, &names(), &Fake);
                t.elapsed().as_secs_f64()
            })
            .fold(f64::MAX, f64::min)
    };
    let (small, large) = (best(25_000), best(100_000));
    assert!(large < small * 10.0, "4x the input took {:.1}x as long", large / small);
}

#[test]
fn two_headings_of_one_text_have_distinct_anchors() {
    let md = "# T\n\nS.\n\n## Try it\n\na\n\n## Try it\n\nb\n";
    let b = book(&[("book/quick-start.md", md)]);
    let h = &b.pages()[0].headings;
    let mut u = h.clone();
    u.sort();
    u.dedup();
    assert_eq!(u.len(), h.len(), "{h:?}");
    assert_eq!(h, &["t", "try-it", "try-it-1"]);
}

#[test]
fn a_repeat_suffix_that_is_already_a_heading_is_skipped() {
    let md = "# T\n\n## A\n\n## A-1\n\n## A\n";
    let b = book(&[("book/quick-start.md", md)]);
    assert_eq!(b.pages()[0].headings, ["t", "a", "a-1", "a-2"]);
}

#[test]
fn probe_a_heading_in_a_quote_is_not_an_anchor_but_the_page_draws_one() {
    // wb-core's renderer sets data-wb-anchor on every heading block, quoted ones included.
    let md = "# T\n\nS.\n\n> ## Quoted\n";
    let b = book(&[("book/quick-start.md", md)]);
    assert!(
        b.pages()[0].headings.iter().any(|h| h == "quoted"),
        "{:?}",
        b.pages()[0].headings
    );
}

/// A probe whose `main.bench` holds `text`; every other answer is `Fake`'s.
struct Text(&'static str);

impl Probe for Text {
    fn file_text(&self, path: &str) -> Option<String> {
        (path == "main.bench").then(|| self.0.to_owned())
    }
    fn declaration_count(&self, file: &str, name: &str) -> usize {
        Fake.declaration_count(file, name)
    }
    fn set_param(&self, name: &str, value: &wb_book::Value) -> Result<(), ProbeError> {
        Fake.set_param(name, value)
    }
    fn set_path(&self, address: &str, value: &wb_book::Value) -> Result<(), ProbeError> {
        Fake.set_path(address, value)
    }
    fn check_edit(&self, file: &str, text: &str) -> Result<(), String> {
        Fake.check_edit(file, text)
    }
    fn check_source(&self, text: &str) -> Result<(), String> {
        Fake.check_source(text)
    }
}

fn found(file: &'static str, body: &str) -> Vec<&'static str> {
    let md = format!("# T\n\nSummary.\n\n{body}\n");
    check_book(&book(&[("book/quick-start.md", &md)]), &names(), &Text(file))
        .iter()
        .map(|f| f.code)
        .filter(|c| *c != "M012")
        .collect()
}

#[test]
fn a_find_text_is_counted_without_overlap_as_the_agents_edit_verb_counts_it() {
    // `aa` in `aaa` is one occurrence to `str::matches`, which is what the agent's `edit` verb (wb-agent snippet.rs) and
    // `replacen` use: the resolver and the run agree, so the one occurrence is accepted.
    assert!(found("aaa", "1. [r](wb:reveal?file=main.bench&find=aa)").is_empty());
    assert_eq!(
        found("aa aa", "1. [r](wb:reveal?file=main.bench&find=aa)"),
        ["M005"],
        "two separate ones are two"
    );
}

#[test]
fn a_bench_fence_with_an_id_and_no_file_is_a_whole_file_even_as_a_value_source() {
    let md = "1. [e](wb:edit?file=main.bench&find=let%20gain&with=#frag)\n\n```bench id=frag\nBAD\n```\n";
    assert!(
        found(MAIN, md).contains(&"M008"),
        "a bench fence is checked as a file whatever its id"
    );
    let ok = "1. [e](wb:edit?file=main.bench&find=let%20gain&with=#frag)\n\n```text id=frag\nlet gain = 9\n```\n";
    assert!(found(MAIN, ok).is_empty());
}

#[test]
fn a_link_that_does_not_parse_is_not_a_live_link() {
    // the page draws it as struck text (`wb-link-dead`), so it must not hold a chapter or a Quick Start up
    let md = "# T\n\nSummary.\n\n[a](wb:nosuchverb)\n";
    let got: Vec<&str> = check_book(&book(&[("book/chapter.md", md)]), &names(), &Fake)
        .iter()
        .map(|f| f.code)
        .collect();
    assert!(got.contains(&"M001") && got.contains(&"M013"), "{got:?}");
    let q = qs("1. [a](wb:nosuchverb)\n2. [b](wb:nosuchverb)\n3. [c](wb:nosuchverb)");
    assert!(q.iter().any(|f| f.code == "M012"), "{q:?}");
}

#[test]
fn a_number_is_written_as_bench_writes_one() {
    use wb_book::names::parse_number;
    for good in [
        "8",
        "-8",
        "0.25",
        "-0.25",
        "1e5",
        "1.5E-3",
        "007",
        // hex: the lexer accepts 0x/0X followed by hex digits
        "0x10",
        "0X10",
        "0xff",
        "0xFF",
        "0xdeadbeef",
        "0x0",
        "-0x10",
    ] {
        assert!(parse_number(good).is_some(), "{good}");
    }
    // Bench has no trailing dot, no digit separators and no padding in a number
    for bad in [
        " 8 ", "5.", "1_000", "8 ", "-", "+5", ".5", "1e", "1e+", "--1", "1.2.3", "1-2", "NaN", "inf", "", "0x", "0X",
        "0xg", "0b101", "0o7", "0x1.5",
    ] {
        assert_eq!(parse_number(bad), None, "{bad:?}");
    }
}

#[test]
fn hex_numbers_parse_to_the_right_value() {
    use wb_book::names::parse_number;
    assert_eq!(parse_number("0x10"), Some(16.0));
    assert_eq!(parse_number("0X10"), Some(16.0));
    assert_eq!(parse_number("0xff"), Some(255.0));
    assert_eq!(parse_number("0x0"), Some(0.0));
    assert_eq!(parse_number("-0x10"), Some(-16.0));
    assert_eq!(parse_number("0xdeadbeef"), Some(3735928559.0));
}
