use wb_book::link::{Target, Verb, classify, decode};

fn wb(t: &str) -> wb_book::link::WbLink {
    match classify(t) {
        Target::Wb(Ok(l)) => l,
        other => panic!("{t}: {other:?}"),
    }
}

#[test]
fn each_scheme_has_its_one_treatment() {
    assert!(matches!(classify("wb:pause"), Target::Wb(Ok(_))));
    assert!(matches!(classify("WB:pause"), Target::Wb(Ok(_))));
    assert!(matches!(classify("https://example.org/a?b=c"), Target::Https(_)));
    for dead in [
        "http://example.org",
        "javascript:alert(1)",
        "JavaScript:alert(1)",
        " javascript:alert(1)",
        "java\tscript:alert(1)",
        "data:text/html,<b>",
        "vbscript:x",
        "file:///etc/passwd",
        "mailto:a@b.c",
        "//example.org",
        "relative/path.md",
        "#heading",
        "",
    ] {
        assert!(matches!(classify(dead), Target::Text), "{dead:?} is shown as text");
    }
}

#[test]
fn a_wb_link_parses_its_verb_and_decoded_arguments() {
    let l = wb("wb:set?param=fnumber&value=8");
    assert_eq!(l.verb, Verb::Set);
    assert_eq!(l.get("param"), Some("fnumber"));
    assert_eq!(l.get("value"), Some("8"));
    let l = wb("wb:edit?file=a.bench&find=radius:%2083.6,&with=%22q%22%20%26%20%C3%A9");
    assert_eq!(l.get("find"), Some("radius: 83.6,"));
    assert_eq!(l.get("with"), Some("\"q\" & \u{e9}"));
}

#[test]
fn a_value_that_starts_with_a_hash_names_a_fence_and_an_encoded_hash_is_text() {
    let l = wb("wb:edit?file=a.bench&find=x&with=#grammar");
    assert_eq!(l.fence("with"), Some("grammar"));
    assert_eq!(l.get("with"), None);
    let l = wb("wb:edit?file=a.bench&find=x&with=%23grammar");
    assert_eq!(l.fence("with"), None);
    assert_eq!(l.get("with"), Some("#grammar"));
}

#[test]
fn a_malformed_link_says_why() {
    for (t, why) in [
        ("wb:frobnicate", "unknown verb"),
        ("wb:set?param=a&path=b&value=1", "not both"),
        ("wb:set?value=1", "needs param= or path="),
        ("wb:open", "needs name="),
        ("wb:open?name=a&colour=b", "unknown argument"),
        ("wb:open?name=a&name=b", "twice"),
        // `wb:control?name=c` parses: a `.record` Control's fields take the form names, so which form
        // a link gives is judged where the Control is played, not by the grammar
        ("wb:open?name=%zz", "percent"),
        ("wb:open?name", "name=value"),
        ("wb:pause?x=1", "unknown argument"),
    ] {
        let Target::Wb(Err(e)) = classify(t) else {
            panic!("{t} should not parse")
        };
        assert!(e.contains(why), "{t}: {e}");
    }
}

#[test]
fn decoding_is_decode_uri_component() {
    assert_eq!(decode("a%20b+c%2Bd").unwrap(), "a b+c+d");
    assert_eq!(decode("%E2%82%AC").unwrap(), "\u{20ac}");
    assert!(decode("%E2%82").is_err(), "a cut sequence is malformed");
    assert!(decode("100%").is_err());
}

#[test]
fn a_run_verb_is_in_the_shared_table_but_not_yet_a_book_link() {
    for t in [
        "wb:press?el=a/b",
        "wb:wait?for=1",
        "wb:shot?file=a",
        "wb:expect?out=a&value=1",
    ] {
        let Target::Wb(Err(e)) = classify(t) else {
            panic!("{t} should not parse as a book link")
        };
        assert!(e.contains("not a verb a book link can name yet"), "{t}: {e}");
    }
}

#[test]
fn a_link_becomes_the_command_it_names_with_a_fence_reference_made_the_fences_text() {
    let page = wb_book::Page::read(
        "book/a.md",
        "# A\n\n[go](wb:edit?file=x.bench&find=a&with=#new)\n\n```text id=new\nline one\nline two\n```\n",
    );
    let (target, _) = page.links()[0];
    let cmd = page.command(target).expect("parses").expect("a wb link");
    assert_eq!(cmd.verb, Verb::Edit);
    assert_eq!(
        cmd.get("with"),
        Some("line one\nline two"),
        "the fence's body, without its last newline"
    );
    assert_eq!(cmd.get("find"), Some("a"));
    assert!(page.command("https://example.org").expect("fine").is_none());
    assert!(page.command("relative.md").expect("fine").is_none());
    let err = page.command("wb:edit?file=x&find=a&with=#gone").unwrap_err();
    assert!(err.contains("gone"), "{err}");
    assert!(page.command("wb:nosuch").is_err());
}
