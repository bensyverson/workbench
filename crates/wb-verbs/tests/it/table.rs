use wb_verbs::{Command, Surface, VERBS, Verb};

fn refused(verb: Verb, args: &[(&str, &str)]) -> String {
    match Command::new(verb, args) {
        Err(e) => e.message,
        Ok(c) => panic!("{c} should be refused"),
    }
}

fn ok(verb: Verb, args: &[(&str, &str)]) -> Command {
    Command::new(verb, args).unwrap_or_else(|e| panic!("{verb:?} {args:?}: {}", e.message))
}

#[test]
fn the_table_holds_the_books_thirteen_then_the_run_verbs() {
    let names: Vec<&str> = VERBS.iter().map(|s| s.name).collect();
    assert_eq!(
        &names[..13],
        [
            "open", "set", "control", "show", "reveal", "book", "edit", "action", "seek", "pause", "resume", "play",
            "ask"
        ]
    );
    for run in [
        "wait",
        "press",
        "hold",
        "release",
        "drag",
        "key",
        "print",
        "diagnostics",
        "layouts",
        "audio",
        "shot",
        "expect",
        "names",
        "record",
        "now",
        "pick",
        "drop",
        "respond",
    ] {
        assert!(names.contains(&run), "{run}");
    }
    assert_eq!(names.len(), 31);
    for s in VERBS {
        assert_eq!(s.verb.name(), s.name);
        assert_eq!(Verb::from_name(s.name), Some(s.verb));
    }
}

#[test]
fn every_argument_name_is_unique_within_its_verb() {
    for s in VERBS {
        let mut all: Vec<&str> = s.arg_names().collect();
        let n = all.len();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), n, "{}", s.name);
    }
}

#[test]
fn the_books_argument_names_are_unchanged() {
    let args = |v: Verb| -> Vec<&'static str> {
        let mut a: Vec<&str> = v.spec().arg_names().collect();
        a.sort_unstable();
        a
    };
    assert_eq!(args(Verb::Open), ["name"]);
    assert_eq!(args(Verb::Set), ["param", "path", "value"]);
    assert_eq!(args(Verb::Control), ["hold", "index", "name", "press", "value"]);
    assert_eq!(args(Verb::Show), ["pane"]);
    assert_eq!(args(Verb::Reveal), ["file", "find", "name"]);
    assert_eq!(args(Verb::Book), ["at", "page"]);
    assert_eq!(args(Verb::Edit), ["file", "find", "with"]);
    assert_eq!(args(Verb::Action), ["name"]);
    assert_eq!(args(Verb::Seek), ["t"]);
    assert_eq!(args(Verb::Pause), Vec::<&str>::new());
    assert_eq!(args(Verb::Resume), Vec::<&str>::new());
    assert_eq!(args(Verb::Play), ["log"]);
    assert_eq!(args(Verb::Ask), ["q"]);
}

#[test]
fn a_link_may_not_shot_expect_or_record() {
    for v in [Verb::Shot, Verb::Expect, Verb::Record] {
        assert!(!v.spec().surfaces.allows(Surface::Link), "{v:?}");
        assert!(v.spec().surfaces.allows(Surface::Headless), "{v:?}");
    }
    for v in [Verb::Open, Verb::Set, Verb::Press, Verb::Wait, Verb::Ask] {
        assert!(v.spec().surfaces.allows(Surface::Link), "{v:?}");
    }
}

#[test]
fn the_agent_does_not_ask_itself_or_write_files() {
    assert!(!Verb::Ask.spec().surfaces.allows(Surface::Agent));
    assert!(!Verb::Shot.spec().surfaces.allows(Surface::Agent));
    assert!(!Verb::Record.spec().surfaces.allows(Surface::Agent));
    assert!(Verb::Expect.spec().surfaces.allows(Surface::Agent));
    assert!(Verb::Press.spec().surfaces.allows(Surface::Bridge));
}

#[test]
fn a_required_argument_must_be_given() {
    assert!(refused(Verb::Open, &[]).contains("open needs name="));
    assert!(refused(Verb::Wait, &[]).contains("wait needs for="));
    assert!(refused(Verb::Key, &[]).contains("key needs code="));
    assert!(refused(Verb::Shot, &[("pane", "a")]).contains("shot needs file="));
    assert!(refused(Verb::Record, &[]).contains("record needs file="));
    assert!(refused(Verb::Edit, &[("file", "a"), ("find", "b")]).contains("edit needs with="));
    ok(Verb::Pause, &[]);
}

#[test]
fn an_unknown_or_repeated_argument_is_refused_naming_the_nearest() {
    let m = refused(Verb::Open, &[("nme", "a")]);
    assert!(m.contains("unknown argument `nme` for open"), "{m}");
    let e = Command::new(Verb::Open, &[("nme", "a")]).unwrap_err();
    assert!(e.tip.contains("`name`"), "{}", e.tip);
    assert!(refused(Verb::Open, &[("name", "a"), ("name", "b")]).contains("twice"));
}

#[test]
fn set_takes_param_or_path() {
    ok(Verb::Set, &[("param", "a"), ("value", "1")]);
    ok(Verb::Set, &[("path", "a.b"), ("value", "1")]);
    assert!(refused(Verb::Set, &[("value", "1")]).contains("needs param= or path="));
    assert!(refused(Verb::Set, &[("param", "a"), ("path", "b"), ("value", "1")]).contains("not both"));
}

#[test]
fn control_index_without_hold_says_hold_is_seconds() {
    let e = Command::new(Verb::Control, &[("name", "c"), ("index", "1")]).expect_err("refused");
    assert!(e.tip.contains("hold=<seconds>"), "{}", e.tip);
}

#[test]
fn control_takes_one_of_three_forms() {
    ok(Verb::Control, &[("name", "c"), ("value", "1")]);
    ok(Verb::Control, &[("name", "c"), ("press", "yes")]);
    ok(Verb::Control, &[("name", "c"), ("index", "1"), ("hold", "yes")]);
    assert!(refused(Verb::Control, &[("name", "c")]).contains("one of value="));
    assert!(refused(Verb::Control, &[("name", "c"), ("index", "1")]).contains("go together"));
    assert!(refused(Verb::Control, &[("name", "c"), ("value", "1"), ("press", "y")]).contains("one of value="));
}

#[test]
fn control_takes_a_record_controls_fields_as_bare_name_value_arguments() {
    // a `.record` Control is played by its record's fields: any argument the verb does not name
    ok(Verb::Control, &[("name", "c"), ("by", "3")]);
    ok(Verb::Control, &[("name", "c"), ("n", "7"), ("label", "hi")]);
    // `value=` among fields is a field named `value`, not the slider form
    ok(Verb::Control, &[("name", "c"), ("value", "1"), ("by", "2")]);
    // the field form is one of the forms: it does not go with press= or index=
    assert!(refused(Verb::Control, &[("name", "c"), ("press", "y"), ("by", "3")]).contains("one of value="));
    assert!(
        refused(
            Verb::Control,
            &[("name", "c"), ("index", "1"), ("hold", "1"), ("by", "3")]
        )
        .contains("one of")
    );
    // the field form stays a form of control alone: another verb still refuses an unknown argument
    assert!(refused(Verb::Press, &[("el", "a/b"), ("bogus", "1")]).contains("unknown argument"));
}

#[test]
fn an_element_is_one_of_el_label_grip_or_a_place() {
    for verb in [Verb::Press, Verb::Hold] {
        ok(verb, &[("el", "pads/kick")]);
        ok(verb, &[("label", "Kick")]);
        ok(verb, &[("label", "Kick"), ("view", "pads")]);
        ok(verb, &[("grip", "design.surface.0.radius")]);
        ok(verb, &[("view", "section"), ("at", "10,20")]);
        assert!(refused(verb, &[]).contains("needs el= or label= or grip= or at="));
        assert!(refused(verb, &[("el", "a"), ("label", "b")]).contains("not both"));
        assert!(refused(verb, &[("at", "1,2")]).contains("at= needs view="));
        assert!(refused(verb, &[("el", "a/b"), ("view", "a")]).contains("view= goes with label= or at="));
    }
    ok(Verb::Hold, &[("el", "a/b"), ("for", "0.5")]);
}

#[test]
fn release_with_no_element_releases_every_held_one() {
    ok(Verb::Release, &[]);
    ok(Verb::Release, &[("el", "pads/kick")]);
    assert!(refused(Verb::Release, &[("el", "a"), ("grip", "b")]).contains("not both"));
}

#[test]
fn drag_takes_an_element_and_one_destination() {
    ok(Verb::Drag, &[("grip", "a.b"), ("by", "0,10")]);
    ok(Verb::Drag, &[("el", "v/k"), ("to", "5,5"), ("steps", "8")]);
    ok(Verb::Drag, &[("el", "v/k"), ("path", "0,0;1,1;2,2")]);
    assert!(refused(Verb::Drag, &[("el", "v/k")]).contains("needs to= or by= or path="));
    assert!(refused(Verb::Drag, &[("el", "v/k"), ("to", "1,1"), ("by", "1,1")]).contains("not both"));
    assert!(refused(Verb::Drag, &[("to", "1,1")]).contains("needs el= or label= or grip= or at="));
}

#[test]
fn expect_names_one_subject_and_one_comparator() {
    ok(Verb::Expect, &[("out", "peak"), ("value", "3")]);
    ok(Verb::Expect, &[("out", "peak"), ("value", "3"), ("within", "0.1")]);
    ok(Verb::Expect, &[("text", "fm"), ("has", "note 60")]);
    ok(Verb::Expect, &[("pane", "readouts"), ("lacks", "error")]);
    ok(Verb::Expect, &[("path", "design.k"), ("above", "1")]);
    ok(Verb::Expect, &[("out", "peak"), ("below", "9")]);
    ok(Verb::Expect, &[("out", "peak"), ("above", "1"), ("below", "9")]);
    assert!(refused(Verb::Expect, &[("out", "a"), ("above", "1"), ("value", "1")]).contains("not both"));
    ok(Verb::Expect, &[("out", "peak"), ("changed", "yes")]);
    ok(Verb::Expect, &[("audio", "pitch"), ("value", "440"), ("within", "10")]);
    ok(Verb::Expect, &[("audio", "sound")]);
    ok(Verb::Expect, &[("diag", "none")]);
    ok(Verb::Expect, &[("state", "st.n"), ("value", "3")]);
    ok(Verb::Expect, &[("state", "seen[0]"), ("above", "1")]);
    assert!(
        refused(Verb::Expect, &[("value", "1")]).contains(
            "needs out= or text= or pane= or path= or state= or store= or effect= or saved= or audio= or diag="
        )
    );
    assert!(refused(Verb::Expect, &[("out", "a"), ("text", "b"), ("value", "1")]).contains("not both"));
    assert!(refused(Verb::Expect, &[("out", "a"), ("value", "1"), ("has", "x")]).contains("not both"));
    assert!(refused(Verb::Expect, &[("out", "a")]).contains("expect out= needs a comparator"));
    assert!(refused(Verb::Expect, &[("out", "a"), ("has", "x"), ("within", "1")]).contains("within= goes with value="));
    assert!(refused(Verb::Expect, &[("out", "a"), ("changed", "maybe")]).contains("changed= is yes or no"));
}

#[test]
fn the_other_run_verbs_take_what_the_design_says() {
    ok(Verb::Wait, &[("for", "1")]);
    ok(Verb::Key, &[("code", "KeyA")]);
    ok(Verb::Key, &[("code", "KeyA"), ("for", "0.5")]);
    ok(Verb::Print, &[]);
    ok(Verb::Print, &[("pane", "readouts")]);
    ok(Verb::Diagnostics, &[]);
    ok(Verb::Layouts, &[]);
    ok(Verb::Layouts, &[("size", "390x844,720x900")]);
    ok(Verb::Audio, &[]);
    ok(Verb::Shot, &[("file", "a.png")]);
    ok(Verb::Shot, &[("file", "a"), ("pane", "p")]);
    ok(Verb::Names, &[]);
    ok(Verb::Record, &[("file", "r.json")]);
    assert!(refused(Verb::Diagnostics, &[("pane", "a")]).contains("unknown argument"));
}

#[test]
fn respond_names_a_port_an_outcome_and_the_reason_the_outcome_takes() {
    ok(Verb::Respond, &[("to", "asks"), ("outcome", "done")]);
    for why in ["notOffered", "declined", "tooLarge"] {
        ok(Verb::Respond, &[("to", "asks"), ("outcome", "refused"), ("why", why)]);
    }
    ok(
        Verb::Respond,
        &[("to", "a.asks"), ("outcome", "failed"), ("why", "disk full")],
    );
    assert!(refused(Verb::Respond, &[("to", "asks")]).contains("needs outcome="));
    assert!(refused(Verb::Respond, &[("outcome", "done")]).contains("needs to="));
    assert!(refused(Verb::Respond, &[("to", "asks"), ("outcome", "maybe")]).contains("done, refused or failed"));
    assert!(refused(Verb::Respond, &[("to", "asks"), ("outcome", "done"), ("why", "x")]).contains("takes no why="));
    assert!(refused(Verb::Respond, &[("to", "asks"), ("outcome", "refused")]).contains("needs why="));
    assert!(
        refused(
            Verb::Respond,
            &[("to", "asks"), ("outcome", "refused"), ("why", "busy")]
        )
        .contains("notOffered")
    );
    assert!(refused(Verb::Respond, &[("to", "asks"), ("outcome", "failed")]).contains("needs why="));
    ok(Verb::Expect, &[("effect", "asks"), ("value", "1")]);
    ok(Verb::Expect, &[("saved", "report.csv"), ("has", "a,b")]);
}
