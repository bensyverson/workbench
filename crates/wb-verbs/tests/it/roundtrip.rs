use wb_verbs::{Command, Instant, Surface, VERBS, Verb, parse_line, parse_url};

/// One valid command per verb, with values that need quoting and encoding where the verb takes free text.
fn samples() -> Vec<Command> {
    let nasty = "say \"hi\" \\ a = b # c\nline two \u{e9}\u{20ac}";
    let c = |v: Verb, a: &[(&str, &str)]| Command::new(v, a).unwrap();
    vec![
        c(Verb::Open, &[("name", "My Program")]),
        c(Verb::Set, &[("param", "fnumber"), ("value", "8")]),
        c(Verb::Set, &[("value", nasty), ("path", "a.b.0.c")]),
        c(Verb::Control, &[("name", "gain"), ("value", "0.5")]),
        c(Verb::Control, &[("name", "pad"), ("press", "yes")]),
        c(Verb::Control, &[("name", "pad"), ("index", "2"), ("hold", "yes")]),
        c(Verb::Show, &[("pane", "part.view")]),
        c(Verb::Reveal, &[("file", "a b.bench"), ("find", nasty)]),
        c(Verb::Reveal, &[("file", "a.bench"), ("name", "x")]),
        c(Verb::Book, &[("page", "quick-start")]),
        c(Verb::Book, &[("page", "quick-start"), ("at", "step-1")]),
        c(
            Verb::Edit,
            &[("file", "a.bench"), ("find", "let f = 2"), ("with", nasty)],
        ),
        c(Verb::Edit, &[("file", "a.bench"), ("find", "#x"), ("with", "")]),
        c(Verb::Action, &[("name", "reset")]),
        c(Verb::Seek, &[("t", "2.5")]),
        c(Verb::Pause, &[]),
        c(Verb::Resume, &[]),
        c(Verb::Play, &[("log", "story.json")]),
        c(Verb::Ask, &[("q", nasty)]),
        c(Verb::Wait, &[("for", "0.5")]),
        c(Verb::Press, &[("el", "pads/kick/2")]),
        c(Verb::Press, &[("label", nasty), ("view", "pads")]),
        c(Verb::Hold, &[("grip", "design.surface.0.radius"), ("for", "1")]),
        c(Verb::Release, &[]),
        c(Verb::Release, &[("view", "section"), ("at", "10,-2.5")]),
        c(Verb::Drag, &[("grip", "d.s.0.r"), ("by", "0,10"), ("steps", "8")]),
        c(Verb::Drag, &[("el", "v/k"), ("path", "0,0;1,1;2,2")]),
        c(Verb::Key, &[("code", "KeyA"), ("for", "0.5")]),
        c(Verb::Print, &[]),
        c(Verb::Print, &[("pane", "readouts")]),
        c(Verb::Diagnostics, &[]),
        c(Verb::Layouts, &[("size", "390x844,720x900")]),
        c(Verb::Audio, &[]),
        c(Verb::Shot, &[("file", "out dir/a.png"), ("pane", "p")]),
        c(Verb::Expect, &[("out", "peak"), ("value", "3"), ("within", "0.1")]),
        c(Verb::Expect, &[("text", "fm"), ("has", nasty)]),
        c(Verb::Expect, &[("audio", "sound")]),
        c(Verb::Names, &[]),
        c(Verb::Record, &[("file", "r.json")]),
        c(Verb::Now, &[("at", "2026-03-01T23:59:59-05:00")]),
        c(
            Verb::Pick,
            &[
                ("input", "rom"),
                ("path", "my files/a b.txt,c.png"),
                ("media", "text/plain"),
            ],
        ),
        c(
            Verb::Drop,
            &[("el", "board/zone"), ("path", "a b.csv"), ("media", "text/csv")],
        ),
        c(Verb::Drop, &[("label", nasty), ("view", "board"), ("path", "x")]),
        c(
            Verb::Respond,
            &[("to", "a.asks"), ("outcome", "failed"), ("why", nasty)],
        ),
    ]
}

#[test]
fn the_samples_cover_every_verb() {
    let s = samples();
    for spec in VERBS {
        assert!(s.iter().any(|c| c.verb == spec.verb), "{}", spec.name);
    }
}

#[test]
fn every_command_printed_as_a_line_parses_back_to_itself() {
    for c in samples() {
        let line = c.to_line();
        assert!(!line.contains('\n'), "one line: {line:?}");
        let back = parse_line(&line, Surface::Headless).unwrap_or_else(|e| panic!("{line}: {}", e.message));
        assert_eq!(back, Some(c), "{line}");
    }
}

#[test]
fn every_command_printed_as_a_url_parses_back_to_itself() {
    for c in samples() {
        let url = c.to_url();
        assert!(url.starts_with("wb:"), "{url}");
        assert!(!url.contains(char::is_whitespace), "{url:?}");
        let back = parse_url(&url, Surface::Headless).unwrap_or_else(|e| panic!("{url}: {}", e.message));
        assert_eq!(back, c, "{url}");
    }
}

#[test]
fn a_url_read_as_a_line_is_the_same_command() {
    for c in samples() {
        let back = parse_line(&c.to_url(), Surface::Headless).unwrap().unwrap();
        assert_eq!(back, c);
    }
}

#[test]
fn the_at_prefix_round_trips_through_a_line() {
    for t in ["0", "1.5", "3/4", "12"] {
        let mut c = Command::new(Verb::Wait, &[("for", "1")]).unwrap();
        c.at = Some(Instant::parse(t).unwrap());
        let line = c.to_line();
        assert_eq!(line, format!("@{t} wait for=1"));
        assert_eq!(parse_line(&line, Surface::Headless).unwrap(), Some(c));
    }
}

#[test]
fn the_canonical_line_is_plain_where_it_can_be() {
    let c = Command::new(Verb::Control, &[("name", "gain"), ("value", "0.5")]).unwrap();
    assert_eq!(c.to_line(), "control name=gain value=0.5");
    assert_eq!(c.to_string(), c.to_line());
    let c = Command::new(
        Verb::Edit,
        &[("file", "a"), ("find", "let f = 2"), ("with", "say \"x\" \\")],
    )
    .unwrap();
    assert_eq!(c.to_line(), r#"edit file=a find="let f = 2" with="say \"x\" \\""#);
}
