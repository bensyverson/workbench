use wb_verbs::{Surface, Verb, parse_line};

fn cmd(line: &str) -> wb_verbs::Command {
    match parse_line(line, Surface::Headless) {
        Ok(Some(c)) => c,
        other => panic!("{line}: {other:?}"),
    }
}

fn err(line: &str) -> wb_verbs::VerbError {
    match parse_line(line, Surface::Headless) {
        Err(e) => e,
        other => panic!("{line} should be refused: {other:?}"),
    }
}

#[test]
fn a_line_is_a_verb_and_named_arguments_in_any_order() {
    let c = cmd("control name=gain value=0.5");
    assert_eq!(c.verb, Verb::Control);
    assert_eq!(c.get("name"), Some("gain"));
    assert_eq!(c.get("value"), Some("0.5"));
    assert!(c.at.is_none());
    assert_eq!(cmd("control value=0.5 name=gain").get("name"), Some("gain"));
    assert_eq!(cmd("  pause  ").verb, Verb::Pause);
}

#[test]
fn blank_lines_and_comments_are_skipped() {
    for l in ["", "   ", "# a comment", "   # indented", "#wait for=1"] {
        assert_eq!(parse_line(l, Surface::Headless).unwrap(), None, "{l:?}");
    }
}

#[test]
fn a_trailing_comment_ends_the_line() {
    let c = cmd("wait for=1 # let it settle");
    assert_eq!(c.get("for"), Some("1"));
    assert_eq!(cmd("pause # why").verb, Verb::Pause);
    assert_eq!(
        cmd("expect out=a has=\"# not a comment\"").get("has"),
        Some("# not a comment")
    );
}

#[test]
fn a_value_with_spaces_or_equals_is_double_quoted() {
    let c = cmd("edit file=a.bench find=\"let f = 2\" with=\"let f = 3\"");
    assert_eq!(c.get("find"), Some("let f = 2"));
    assert_eq!(c.get("with"), Some("let f = 3"));
    assert_eq!(cmd("set path=a.b value=x=y").get("value"), Some("x=y"));
}

#[test]
fn quotes_and_backslashes_escape() {
    let c = cmd(r#"edit file=a find="say \"hi\"" with="a\\b""#);
    assert_eq!(c.get("find"), Some("say \"hi\""));
    assert_eq!(c.get("with"), Some("a\\b"));
    assert_eq!(cmd(r#"ask q="two\nlines""#).get("q"), Some("two\nlines"));
    assert_eq!(cmd(r#"ask q="""#).get("q"), Some(""));
    assert_eq!(cmd("ask q=").get("q"), Some(""));
}

#[test]
fn a_quote_that_never_closes_or_a_bad_escape_says_so() {
    let e = err("ask q=\"abc");
    assert_eq!(e.code, "U010");
    assert!(e.message.contains("never closes"), "{}", e.message);
    let e = err(r#"ask q="a\qb""#);
    assert_eq!(e.code, "U010");
    assert!(e.message.contains("\\q"), "{}", e.message);
    assert!(err(r#"ask q="a"b"#).message.contains("after the closing quote"));
}

#[test]
fn at_t_prefix_is_seconds_or_a_fraction() {
    let c = cmd("@1.5 press el=pads/kick");
    assert_eq!(c.at.as_ref().unwrap().text(), "1.5");
    assert_eq!(c.at.as_ref().unwrap().seconds(), 1.5);
    assert_eq!(cmd("@3/4 pause").at.unwrap().seconds(), 0.75);
    assert_eq!(cmd("@0 pause").at.unwrap().seconds(), 0.0);
    for bad in [
        "@ pause",
        "@x pause",
        "@-1 pause",
        "@1/0 pause",
        "@1.2.3 pause",
        "@1/ pause",
        "@1.5",
    ] {
        let e = err(bad);
        assert_eq!(e.code, "U011", "{bad}: {}", e.message);
    }
}

#[test]
fn a_wb_line_is_read_as_the_url_form() {
    let c = cmd("wb:control?name=gain&value=0.5");
    assert_eq!(c, cmd("control name=gain value=0.5"));
    let c = cmd("@2 wb:edit?file=a.bench&find=radius:%2083.6&with=x");
    assert_eq!(c.get("find"), Some("radius: 83.6"));
    assert_eq!(c.at.unwrap().text(), "2");
    assert_eq!(cmd("WB:pause").verb, Verb::Pause);
    assert_eq!(cmd("wb:pause # note").verb, Verb::Pause);
    assert!(err("wb:pause now").message.contains("after a wb: URL"));
}

#[test]
fn a_fence_reference_on_a_line_is_refused_with_the_reason() {
    let e = err("edit file=a find=x with=#grammar");
    assert_eq!(e.code, "U013");
    assert!(e.message.contains("fence"), "{}", e.message);
    assert!(e.tip.contains("quote"), "{}", e.tip);
    assert_eq!(
        cmd("edit file=a find=x with=\"#grammar\"").get("with"),
        Some("#grammar")
    );
    assert_eq!(err("wb:edit?file=a&find=x&with=#grammar").code, "U013");
}

#[test]
fn errors_carry_a_code_and_a_tip_naming_the_nearest() {
    let e = err("pres el=a/b");
    assert_eq!(e.code, "U001");
    assert!(e.message.contains("unknown verb `pres`"), "{}", e.message);
    assert!(e.tip.contains("`press`"), "{}", e.tip);
    let e = err("press elx=a/b");
    assert_eq!(e.code, "U002");
    assert!(e.tip.contains("`el`"), "{}", e.tip);
    assert_eq!(err("open name=a name=b").code, "U003");
    let e = err("open name");
    assert_eq!(e.code, "U004");
    assert!(e.message.contains("not name=value"));
    assert_eq!(err("open").code, "U005");
    assert_eq!(err("set value=1").code, "U006");
    assert_eq!(err("set param=a path=b value=1").code, "U007");
    // `control` has no rule of its own: which form a line gives is judged where the Control is played,
    // because a `.record` Control's fields take the form names (a bare `control name=c` parses)
    for l in ["pres el=a/b", "open", "set value=1", "open name"] {
        assert!(!err(l).tip.is_empty(), "{l}");
    }
    assert!(
        err("frobnicate").tip.contains("names"),
        "no near verb: the tip lists a way to see them"
    );
}

#[test]
fn a_verb_the_surface_does_not_carry_is_refused_by_surface() {
    let e = parse_line("shot file=a.png", Surface::Link).unwrap_err();
    assert_eq!(e.code, "U012");
    assert!(e.message.contains("`shot` is not a link verb"), "{}", e.message);
    assert!(parse_line("ask q=hi", Surface::Agent).is_err());
    assert!(parse_line("ask q=hi", Surface::Headless).is_ok());
}

#[test]
fn a_record_controls_fields_are_any_name_the_verb_does_not_name() {
    let c = cmd("control name=pick n=7 label=\"hi\"");
    assert_eq!(c.verb, Verb::Control);
    assert_eq!(c.get("name"), Some("pick"));
    assert_eq!(c.get("n"), Some("7"));
    assert_eq!(c.get("label"), Some("hi"));
    // it prints and parses back as itself, in a line and in a URL
    assert_eq!(c.to_line(), "control name=pick n=7 label=hi");
    assert_eq!(parse_line(&c.to_line(), Surface::Headless).unwrap(), Some(c.clone()));
    assert_eq!(c.to_url(), "wb:control?name=pick&n=7&label=hi");
    // `value=` among fields is one of them
    let c = cmd("control name=pick value=1 by=2");
    assert_eq!(c.get("value"), Some("1"));
    assert_eq!(c.get("by"), Some("2"));
    // a field's text may hold spaces, quoted as any value is
    let c = cmd("control name=pick label=\"a b\"");
    assert_eq!(c.get("label"), Some("a b"));
    assert_eq!(c.to_line(), "control name=pick label=\"a b\"");
    // a form's names among the fields parse too: the run judges them there (a record takes them as fields)
    let c = cmd("control name=c press=go by=3");
    assert_eq!(c.get("press"), Some("go"));
    assert_eq!(c.get("by"), Some("3"));
    // and an unknown argument stays unknown on a verb without fields
    assert_eq!(err("names bogus=1").code, "U002");
}

#[test]
fn expect_state_is_a_subject() {
    let c = cmd("expect state=st.n value=3");
    assert_eq!(c.get("state"), Some("st.n"));
    assert_eq!(c.get("value"), Some("3"));
    let e = err("expect state=st.n");
    assert!(e.message.contains("expect state= needs a comparator"), "{}", e.message);
}
