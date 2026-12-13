//! Controls: their kinds read from Bench, the key map and the held state, the device adapters, the
//! judge (N012, never clamped), playing a Control with a target (one text edit at the commit, a rebuild
//! at a preview), a view's clicks and bound inputs, and the generated controls view. Goldens are the
//! cases of the retired JS page module's `controls.test.js` (35, 41), `devices.test.js` (43a, 43b) and
//! `control-range.test.js`, over a synth that is not a founding example.

use crate::common::page::Page;
use bench_check::{Checked, FileId, UiEntryKind, check_source};
use bench_eval::{Budget, Literal as EvalLiteral, Outcome, Program, Val};
use wb_abi::Event;
use wb_abi::schema::{VIEW_NODE_BASE, event};
use wb_run::{Input, Seconds};
use wb_ui::control_input::{Routed, route};
use wb_ui::controls::{Control, Field, Instance, Kind, Record};
use wb_ui::controls_hold::Held;
use wb_ui::controls_view::{controls_view, options_of, value_of};
use wb_ui::devices::{Pad, gamepad_records, midi_records};
use wb_ui::keys::{KeyState, Pressed, key_map, key_targets};
use wb_ui::lower::Options;
use wb_ui::play::{Literal, Phase, PlayError, Player, Seams, WriteProblem};
use wb_ui::read::Reader;
use wb_ui::view::View;

const SOURCE: &str = "bench 1
use view { Node, View, el, text, send, play, Gesture }
record Pads { hold: bool, latch: bool }
record Notes { index: int in 0...127, on: bool, velocity: f64 in 0...1 }
record Tempo { value: f64 in 40...240 = 120.0 }
enum Wave { sine, saw, square }
record WaveRec { value: Wave = .sine }
record Mute { value: bool = false }
record Word { value: String = \"\" }
record Gap { value: f64 in 0...5 = 1.0 }
record Count { value: int in 0...16 = 3 }
record Cutoff { value: f64 in 0.1...1.7 = 1.0 }
record Pick { node: int in 0...9 }
record Hue { value: vec3 = vec3(0.5, 0.5, 0.5) }
record St { n: int }
pub builder Synth { title: String, gap: f64 in 0...5 = 1.0, count: int in 0...16 = 3 }
pub language Synth {
  fn init(p: Synth) -> St { return St(n: 0) }
  fn step(st: inout St, p: Synth, pads: [Pads max 4], notes: [Notes max 64], tempo: [Tempo max 4], wave: [WaveRec max 4], mute: [Mute max 4], word: [Word max 4], gap: [Gap max 4], count: [Count max 4], cutoff: [Cutoff max 4], pick: [Pick max 4], hue: [Hue max 4]) {}
  fn text(st: St, p: Synth) -> String { return p.title }
}
pub ui Synth {
  /// Pads
  control pads = .buttons(keys: [[.keyH, .space], [.keyL]], gamepad: [0, 1])
  control notes = .triggers(count: 4, first: 60, keys: [.keyA, .keyS, .keyD, .keyF], midi: .(channel: 1))
  /// Tempo
  control tempo = .number(step: 50.0, keys: .(down: [.minus], up: [.equal]))
  control wave = .choice(look: .menu, keys: .(prev: [.bracketLeft], next: [.bracketRight]))
  control mute = .toggle(keys: [.keyM])
  control word = .text(max: 3)
  control gap = .number(step: 0.25)
  control count = .record
  control cutoff = .number(curve: .log, axis: 2, midi: .(cc: 74))
  control pick = .record
  control hue = .color()
  fn forms(st: St, p: Synth, v: View) -> Node {
    return el(.div, .(), [
      el(.input, .(kind: .range, on: play(tempo, 120.0)), []),
      el(.span, .(on: send(pick, Pick(node: 3))), [text(\"three\")]),
      el(.span, .(on: Gesture.send(control: \"pick\", record: \"junk\")), [text(\"junk\")]),
      el(.span, .(on: Gesture.send(control: \"nobody\", record: \"junk\")), [text(\"nobody\")]),
    ])
  }
}
pub let a = Synth().title(\"s\").gap(1.5).count(3)
";

fn checked() -> Checked {
    let c = check_source(SOURCE);
    assert!(c.ok(), "{:?}", c.diagnostics);
    c
}

fn built(c: &Checked) -> Program<'_> {
    Program::build(c, Budget::default())
        .unwrap_or_else(|e| panic!("{e:?}"))
        .program
}

/// Every declared Control, in source order.
fn controls(c: &Checked, p: &mut Program) -> Vec<Control> {
    let names: Vec<String> = p
        .ui_items()
        .iter()
        .filter(|i| i.entry.kind == UiEntryKind::Control)
        .map(|i| i.entry.name.clone())
        .collect();
    names
        .iter()
        .map(|n| {
            let d = p.control_decl(p.ui_items()[0].root, n).unwrap().unwrap();
            Control::read(c, &d).unwrap_or_else(|| panic!("{n} reads"))
        })
        .collect()
}

fn get<'a>(cs: &'a [Control], n: &str) -> &'a Control {
    cs.iter().find(|c| c.name == n).unwrap()
}

#[test]
fn every_kind_reads_from_the_declaration_with_its_range_from_the_record_type() {
    let c = checked();
    let mut p = built(&c);
    let cs = controls(&c, &mut p);
    assert_eq!(
        cs.iter().map(|c| c.kind.name()).collect::<Vec<_>>(),
        vec![
            "buttons", "triggers", "number", "choice", "toggle", "text", "number", "record", "number", "record",
            "color"
        ]
    );
    assert_eq!(get(&cs, "pads").label, "Pads");
    assert_eq!(get(&cs, "tempo").value_range(), Some((40.0, 240.0)));
    let Kind::Buttons { buttons, keys, gamepad } = &get(&cs, "pads").kind else {
        panic!()
    };
    assert_eq!(buttons, &["hold", "latch"]);
    assert_eq!(
        keys,
        &vec![vec!["KeyH".to_owned(), "Space".into()], vec!["KeyL".to_owned()]]
    );
    assert_eq!(gamepad, &[0, 1]);
    assert_eq!(
        get(&cs, "tempo").first_value(),
        Some(Field::Num(120.0)),
        "[control.record]: a first value is the record's declared default (the host's `first` over it; the range's start only with neither)"
    );
}

fn json(r: &Record) -> String {
    r.json()
}

fn keyed(cs: &[Control], over: &[(&str, &str)]) -> std::collections::BTreeMap<String, wb_ui::keys::Hit> {
    key_map(cs, over).unwrap()
}

/// The retired JS page module's test 35, in the order it plays the keys.
#[test]
fn keys_from_declarations_buttons_repeats_triggers_a_number_a_choice_a_toggle_and_an_override() {
    let c = checked();
    let mut p = built(&c);
    let mut cs = controls(&c, &mut p);
    // the host gives what each Control showed first, as the state does
    cs[2] = cs[2].clone().with_first(Field::Num(120.0));
    let map = keyed(&cs, &[]);
    let mut k = KeyState::new(&cs, map);
    assert!(k.locked());
    assert_eq!(
        k.press("KeyH", true),
        Pressed::Unmapped,
        "the page is locked until one gesture"
    );
    k.unlock();
    let mut sent: Vec<(String, String)> = Vec::new();
    let mut go = |k: &mut KeyState, code: &str, down: bool| match k.press(code, down) {
        Pressed::Record { control, record } => sent.push((cs[control].name.clone(), json(&record))),
        Pressed::Unmapped => sent.push(("unmapped".into(), code.into())),
        Pressed::Nothing => {}
    };
    go(&mut k, "KeyH", true);
    go(&mut k, "Space", true); // a second code of a held button sends nothing
    go(&mut k, "KeyH", true); // a repeat sends nothing
    go(&mut k, "KeyH", false); // still held by Space
    go(&mut k, "Space", false);
    go(&mut k, "KeyS", true);
    go(&mut k, "KeyS", false);
    for _ in 0..3 {
        go(&mut k, "Equal", true);
    }
    go(&mut k, "Minus", true);
    go(&mut k, "BracketLeft", true);
    go(&mut k, "BracketRight", true);
    go(&mut k, "KeyM", true);
    go(&mut k, "KeyM", false);
    go(&mut k, "KeyM", true);
    let want = [
        ("pads", r#"{"hold":true,"latch":false}"#),
        ("pads", r#"{"hold":false,"latch":false}"#),
        ("notes", r#"{"index":61,"on":true,"velocity":1}"#),
        ("notes", r#"{"index":61,"on":false,"velocity":1}"#),
        ("tempo", r#"{"value":170}"#),
        ("tempo", r#"{"value":220}"#),
        ("tempo", r#"{"value":240}"#),
        ("tempo", r#"{"value":190}"#),
        ("wave", r#"{"value":"sine"}"#),
        ("wave", r#"{"value":"saw"}"#),
        ("mute", r#"{"value":true}"#),
        ("mute", r#"{"value":false}"#),
    ];
    // the choice starts on its first option, so the first `prev` stays on sine
    assert_eq!(
        sent,
        want.iter()
            .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
            .collect::<Vec<_>>()
    );
    // a code no Control binds, and a focused text Control takes every key
    assert_eq!(k.press("KeyU", true), Pressed::Unmapped);
    assert_eq!(k.press("KeyZ", true), Pressed::Unmapped);
    let word = cs.iter().position(|c| c.name == "word").unwrap();
    k.focus(Some(word));
    assert_eq!(
        k.press("KeyL", true),
        Pressed::Unmapped,
        "a focused text Control takes every key"
    );
    k.focus(None);
    assert!(matches!(k.press("KeyL", true), Pressed::Record { .. }));
}

#[test]
fn a_host_override_replaces_a_targets_codes_and_one_naming_no_target_is_refused() {
    let c = checked();
    let mut p = built(&c);
    let cs = controls(&c, &mut p);
    let mut k = KeyState::new(&cs, keyed(&cs, &[("KeyQ", "pads.hold")]));
    k.unlock();
    assert_eq!(
        k.press("KeyH", true),
        Pressed::Unmapped,
        "the override replaced hold's codes"
    );
    assert!(matches!(k.press("KeyQ", true), Pressed::Record { .. }));
    let err = key_map(&cs, &[("KeyQ", "pads.push")]).unwrap_err();
    assert!(err.0.contains("pads.push"), "{}", err.0);
    let t = key_targets(&cs);
    assert!(
        t.contains(&"pads.hold".to_owned()) && t.contains(&"notes[3]".to_owned()) && t.contains(&"tempo.up".to_owned())
    );
    assert!(t.contains(&"wave.next".to_owned()) && t.contains(&"mute".to_owned()));
}

#[test]
fn a_blur_releases_held_buttons_and_turns_held_triggers_off() {
    let c = checked();
    let mut p = built(&c);
    let cs = controls(&c, &mut p);
    let mut k = KeyState::new(&cs, keyed(&cs, &[]));
    k.unlock();
    for code in ["KeyH", "KeyA", "KeyD"] {
        k.press(code, true);
    }
    let out: Vec<(String, String)> = k
        .release()
        .iter()
        .map(|(n, r)| (cs[*n].name.clone(), json(r)))
        .collect();
    assert_eq!(
        out,
        vec![
            ("pads".to_owned(), r#"{"hold":false,"latch":false}"#.to_owned()),
            ("notes".to_owned(), r#"{"index":60,"on":false,"velocity":1}"#.to_owned()),
            ("notes".to_owned(), r#"{"index":62,"on":false,"velocity":1}"#.to_owned()),
        ]
    );
    assert!(k.release().is_empty(), "nothing held, nothing sent");
}

fn pad(pressed: &[bool], axes: &[f64]) -> Pad {
    Pad {
        buttons: pressed.to_vec(),
        axes: axes.to_vec(),
    }
}

/// The retired JS page module's test 43a.
#[test]
fn a_gamepads_buttons_and_an_axis_make_records_only_when_they_change() {
    let c = checked();
    let mut p = built(&c);
    let cs = controls(&c, &mut p);
    let pads = get(&cs, "pads");
    let r = gamepad_records(pads, &pad(&[true, false], &[]), None);
    assert_eq!(
        r.iter().map(json).collect::<Vec<_>>(),
        vec![r#"{"hold":true,"latch":false}"#]
    );
    assert!(
        gamepad_records(pads, &pad(&[true, false], &[]), Some(&pad(&[true, false], &[]))).is_empty(),
        "no change, no record"
    );
    let cutoff = get(&cs, "cutoff");
    let lo = gamepad_records(cutoff, &pad(&[], &[0.0, 0.0, -1.0]), None);
    assert_eq!(lo[0].get("value"), Some(&Field::Num(0.1)));
    let hi = gamepad_records(cutoff, &pad(&[], &[0.0, 0.0, 1.0]), None);
    assert_eq!(
        hi[0].get("value"),
        Some(&Field::Num(1.7)),
        "a log knob's top is its max, not an ulp over"
    );
    cutoff.judge(&hi[0]).unwrap();
}

/// The retired JS page module's test 43b and `control-range`'s device case.
#[test]
fn midi_notes_and_a_cc_scaled_by_the_curve_with_a_channel_filter() {
    let c = checked();
    let mut p = built(&c);
    let cs = controls(&c, &mut p);
    let notes = get(&cs, "notes");
    let one = |bytes: &[u8]| midi_records(notes, bytes).iter().map(json).collect::<Vec<_>>();
    assert_eq!(
        one(&[0x90, 60, 127]),
        vec![r#"{"index":60,"on":true,"velocity":1}"#],
        "channel 1 is status 0x90"
    );
    assert_eq!(
        one(&[0x80, 60, 64]),
        vec![format!(r#"{{"index":60,"on":false,"velocity":{}}}"#, 64.0 / 127.0)]
    );
    assert_eq!(
        one(&[0x90, 60, 0]),
        vec![r#"{"index":60,"on":false,"velocity":0}"#],
        "a note on with velocity 0 is off"
    );
    assert!(one(&[0x91, 60, 100]).is_empty(), "another channel");
    assert!(one(&[0x90, 30, 100]).is_empty(), "below first");
    assert!(one(&[0x90, 64, 100]).is_empty(), "past the last trigger");
    let cutoff = get(&cs, "cutoff");
    assert_eq!(
        midi_records(cutoff, &[0xb1, 74, 127])[0].get("value"),
        Some(&Field::Num(1.7))
    );
    assert_eq!(
        midi_records(cutoff, &[0xb1, 74, 0])[0].get("value"),
        Some(&Field::Num(0.1))
    );
    assert!(midi_records(cutoff, &[0xb1, 75, 127]).is_empty(), "another CC");
    for v in 0..=127u8 {
        let r = &midi_records(cutoff, &[0xb0, 74, v])[0];
        cutoff.judge(r).unwrap_or_else(|e| panic!("cc {v}: {e:?}"));
    }
    let Some(Field::Num(mid)) = midi_records(cutoff, &[0xb0, 74, 64])[0].get("value").cloned() else {
        panic!()
    };
    assert!(
        (mid - (0.1f64 * 1.7).sqrt()).abs() < 0.01,
        "log: near the geometric mean, {mid}"
    );
}

#[test]
fn a_record_outside_its_declaration_is_refused_with_n012_never_clamped() {
    let c = checked();
    let mut p = built(&c);
    let cs = controls(&c, &mut p);
    let tempo = get(&cs, "tempo");
    let v = |x: f64| Record::new().with("value", Field::Num(x));
    assert!(
        tempo.judge(&v(240.0)).is_ok() && tempo.judge(&v(40.0)).is_ok(),
        "the ends are inside"
    );
    let hi = tempo.judge(&v(240.5)).unwrap_err();
    assert_eq!(hi.code, "N012");
    assert!(
        hi.message.contains("above the maximum 240") && hi.message.contains("not logged"),
        "{}",
        hi.message
    );
    assert!(
        tempo
            .judge(&v(39.0))
            .unwrap_err()
            .message
            .contains("below the minimum 40")
    );
    assert!(tempo.judge(&v(f64::NAN)).is_err());
    let word = get(&cs, "word");
    let w = |s: &str| Record::new().with("value", Field::Str(s.into()));
    assert!(word.judge(&w("a😀é")).is_ok(), "three code points fit max 3");
    assert!(word.judge(&w("abcd")).unwrap_err().message.contains("4 characters"));
    assert!(
        tempo
            .judge(
                &Record::new()
                    .with("value", Field::Num(50.0))
                    .with("zz", Field::Num(1.0))
            )
            .unwrap_err()
            .message
            .contains("zz")
    );
    assert!(
        tempo
            .judge(&Record::new().with("value", Field::Str("x".into())))
            .is_err(),
        "a wrong type"
    );
    assert!(
        get(&cs, "pads")
            .judge(&Record::new().with("hold", Field::Bool(true)))
            .unwrap_err()
            .message
            .contains("latch"),
        "a missing field with no default"
    );
    assert!(
        get(&cs, "wave")
            .judge(&Record::new().with("value", Field::Member("noise".into())))
            .is_err()
    );
    assert!(
        get(&cs, "hue")
            .judge(&Record::new().with("value", Field::Vec(vec![0.0, 1.5, 0.0])))
            .is_err(),
        "a color channel past 1"
    );
    assert!(
        get(&cs, "notes")
            .judge(
                &Record::new()
                    .with("index", Field::Int(200))
                    .with("on", Field::Bool(true))
                    .with("velocity", Field::Num(1.0))
            )
            .is_err()
    );
    assert!(
        get(&cs, "count")
            .judge(&Record::new().with("value", Field::Num(2.5)))
            .is_err(),
        "an int takes whole numbers"
    );
}

#[test]
fn a_keyed_controls_instance_has_its_own_range_and_an_unknown_key_is_refused() {
    let c = checked();
    let mut p = built(&c);
    let cs = controls(&c, &mut p);
    let ratio = get(&cs, "gap").clone().with_instances(vec![
        Instance {
            key: "a".into(),
            to: Some("a.gap".into()),
            ..Instance::default()
        },
        Instance {
            key: "b".into(),
            max: Some(10.0),
            ..Instance::default()
        },
    ]);
    let r = |k: &str, x: f64| {
        Record::new()
            .with("key", Field::Str(k.into()))
            .with("value", Field::Num(x))
    };
    assert!(ratio.judge(&r("a", 5.0)).is_ok());
    assert!(ratio.judge(&r("a", 6.0)).unwrap_err().message.contains("gap [a]"));
    assert!(ratio.judge(&r("b", 9.0)).is_ok(), "instance b's own wider max");
    assert!(
        ratio
            .judge(&r("c", 1.0))
            .unwrap_err()
            .message
            .contains("no instance 'c'")
    );
    assert!(
        ratio.judge(&Record::new().with("value", Field::Num(1.0))).is_err(),
        "a keyed record names its instance"
    );
}

/// The page's seams over a built Program: the log, previews as rebuilds of the whole text and commits as one edit.
struct Host<'a> {
    program: Program<'a>,
    text: String,
    delivered: Vec<(String, String, Phase)>,
    rebuilds: Vec<Input>,
    edits: Vec<String>,
}

impl<'a> Host<'a> {
    fn new(c: &'a Checked) -> Host<'a> {
        Host {
            program: built(c),
            text: SOURCE.to_owned(),
            delivered: vec![],
            rebuilds: vec![],
            edits: vec![],
        }
    }
    fn written(&mut self, to: &str, lit: Literal) -> Result<(String, String), WriteProblem> {
        let text = self.text.clone();
        let w = self
            .program
            .write_back(to, lit, &|f: FileId| (f == FileId(0)).then(|| text.clone()))
            .map_err(|e| WriteProblem {
                code: e.code().into(),
                message: format!("{e:?}"),
            })?;
        let mut out = text.clone();
        out.replace_range(w.edit.range.start..w.edit.range.end, &w.edit.text);
        Ok((out, w.edit.text))
    }
}

impl Seams for Host<'_> {
    fn deliver(&mut self, control: &str, record: &Record, phase: Phase) {
        self.delivered.push((control.to_owned(), record.json(), phase));
    }
    fn write_problem(&mut self, to: &str) -> Option<WriteProblem> {
        self.written(to, Literal::F64(0.0)).err()
    }
    fn preview(&mut self, to: &str, value: Literal) {
        let (text, _) = self.written(to, value).expect("a preview of a writable target");
        self.rebuilds.push(Input::rebuild(Seconds::ZERO, &text));
    }
    fn commit(&mut self, to: &str, value: Literal) -> Result<(), WriteProblem> {
        let (text, edit) = self.written(to, value)?;
        self.text = text;
        self.edits.push(edit);
        Ok(())
    }
}

fn player(c: &Checked) -> Player<Host<'_>> {
    let mut p = built(c);
    let mut cs = controls(c, &mut p);
    for x in &mut cs {
        match x.name.as_str() {
            "gap" => *x = x.clone().with_to("a.gap"),
            // the checker's `.number` takes only an f64 value, so an int number Control is built here, as a target gives it
            "count" => {
                x.kind = Kind::Number {
                    step: None,
                    curve: Default::default(),
                    look: Default::default(),
                    down: vec![],
                    up: vec![],
                    axis: None,
                    midi: None,
                };
                *x = x.clone().with_to("a.count");
            }
            _ => {}
        }
    }
    Player::new(cs, Host::new(c))
}

fn num(x: f64) -> Record {
    Record::new().with("value", Field::Num(x))
}

#[test]
fn a_control_with_a_target_commits_one_text_edit_and_previews_by_a_rebuild() {
    let c = checked();
    let mut pl = player(&c);
    let r = pl.play("gap", &num(2.1), Phase::Preview).unwrap();
    assert!(r.delivered && !r.written);
    pl.play("gap", &num(2.3), Phase::Preview).unwrap();
    assert!(pl.seams.rebuilds.is_empty(), "a preview waits for the frame");
    pl.flush();
    assert_eq!(pl.seams.rebuilds.len(), 1, "the latest of a target's previews, once");
    let wb_run::InputKind::Rebuild = pl.seams.rebuilds[0].kind else {
        panic!()
    };
    assert!(
        pl.seams.rebuilds[0]
            .json_value()
            .as_str()
            .unwrap()
            .contains(".gap(2.25)"),
        "rounded to its step of 0.25"
    );
    pl.play("gap", &num(2.3), Phase::Preview).unwrap();
    let r = pl.play("gap", &num(2.3), Phase::Commit).unwrap();
    assert!(r.written);
    assert_eq!(pl.seams.edits, vec!["2.25".to_owned()], "one edit");
    pl.flush();
    assert_eq!(
        pl.seams.rebuilds.len(),
        1,
        "the commit took the waiting preview with it"
    );
    assert!(pl.seams.text.contains(".gap(2.25)"));
    // every record sent is delivered, equal to the last or not, previews as commits do
    assert_eq!(pl.seams.delivered.len(), 4);
    assert_eq!(
        pl.seams.delivered[2],
        pl.seams.delivered[3].clone().tap_phase(Phase::Preview),
        "the same record again is delivered again"
    );
}

#[test]
fn a_device_on_a_control_with_a_target_previews_and_commits_once_300_ms_after_its_last_message() {
    let c = checked();
    let mut pl = player(&c);
    // a knob's messages (device time in ms): each previews; the frame between them commits nothing
    pl.device("gap", &num(1.0), 1000.0).unwrap();
    pl.device("gap", &num(2.1), 1100.0).unwrap();
    pl.device("gap", &num(2.3), 1250.0).unwrap();
    assert!(pl.settle(1400.0).is_empty(), "150 ms after the last message");
    assert!(pl.seams.edits.is_empty());
    assert!(pl.gestures_open());
    pl.flush();
    assert_eq!(pl.seams.rebuilds.len(), 1, "previews wait for the frame like any other");
    // idle for 300 ms of device time: one commit of the last value, one edit
    let done = pl.settle(1550.0);
    assert_eq!(done.len(), 1);
    assert_eq!(done[0].0, "gap");
    assert!(done[0].1.as_ref().unwrap().written);
    assert_eq!(pl.seams.edits, vec!["2.25".to_owned()], "one edit, rounded to the step");
    assert!(!pl.gestures_open());
    assert!(pl.settle(9999.0).is_empty(), "the gesture is over");
    // a Control with no target has no gesture: each message is delivered, nothing waits
    pl.device("tempo", &num(100.0), 2000.0).unwrap();
    assert!(!pl.gestures_open());
    assert!(pl.settle(9999.0).is_empty());
}

#[test]
fn a_device_gesture_logs_each_of_its_records_once_and_its_end_logs_none_again() {
    let c = checked();
    let mut pl = player(&c);
    pl.device("gap", &num(1.0), 1000.0).unwrap();
    pl.device("gap", &num(2.1), 1100.0).unwrap();
    pl.device("gap", &num(2.3), 1250.0).unwrap();
    assert_eq!(
        pl.seams.delivered.len(),
        3,
        "a record is logged as it arrives, as a preview"
    );
    let done = pl.settle(1550.0);
    assert!(done[0].1.as_ref().unwrap().written, "the end writes the last value");
    assert!(
        !done[0].1.as_ref().unwrap().delivered,
        "its record was logged when it arrived"
    );
    assert_eq!(
        pl.seams.delivered.len(),
        3,
        "the commit logs the last record again if it delivers"
    );
    assert_eq!(pl.seams.edits.len(), 1);
    // a person's own commit still logs its record
    let before = pl.seams.delivered.len();
    pl.play("gap", &num(3.0), Phase::Commit).unwrap();
    assert_eq!(pl.seams.delivered.len(), before + 1);
}

#[test]
fn a_device_gesture_is_dropped_with_the_previews_when_the_run_moves_and_a_bad_record_starts_none() {
    let c = checked();
    let mut pl = player(&c);
    assert!(pl.device("gap", &num(99.0), 1000.0).is_err(), "N012: outside 0...5");
    assert!(!pl.gestures_open());
    pl.device("gap", &num(2.0), 1000.0).unwrap();
    pl.drop_previews();
    assert!(
        pl.settle(5000.0).is_empty(),
        "the run moved under it: nothing is written"
    );
    assert!(pl.seams.edits.is_empty());
}

trait TapPhase {
    fn tap_phase(self, p: Phase) -> Self;
}
impl TapPhase for (String, String, Phase) {
    fn tap_phase(mut self, p: Phase) -> Self {
        self.2 = p;
        self
    }
}

#[test]
fn a_record_outside_the_range_is_refused_with_n012_and_nothing_is_logged_previewed_or_written() {
    let c = checked();
    let mut pl = player(&c);
    for phase in [Phase::Preview, Phase::Commit] {
        let Err(PlayError::Refused(r)) = pl.play("gap", &num(6.0), phase) else {
            panic!()
        };
        assert_eq!(r.code, "N012");
    }
    pl.flush();
    assert!(pl.seams.delivered.is_empty() && pl.seams.rebuilds.is_empty() && pl.seams.edits.is_empty());
    assert_eq!(pl.seams.text, SOURCE, "the text is unchanged");
    assert!(
        pl.play("gap", &num(5.0), Phase::Commit).unwrap().written,
        "the end still commits"
    );
    assert!(matches!(
        pl.play("nobody", &num(1.0), Phase::Commit),
        Err(PlayError::NoControl(_))
    ));
}

/// n7uMsB: write-back trusts the Literal it is given, so an int target must get an int.
#[test]
fn an_int_target_is_written_as_a_whole_number_never_8_0() {
    let c = checked();
    let mut pl = player(&c);
    let rec = Record::new().with("value", Field::Int(8));
    assert!(pl.play("count", &rec, Phase::Commit).unwrap().written);
    assert!(
        pl.seams.text.contains(".count(8)") && !pl.seams.text.contains(".count(8.0)"),
        "{}",
        pl.seams.text
    );
    // a float sent to an int Control is refused before it can be written as one
    let mut fresh = player(&c);
    assert!(
        fresh.play("count", &num(7.0), Phase::Commit).unwrap().written,
        "a whole float is the same number"
    );
    assert!(fresh.seams.text.contains(".count(7)") && !fresh.seams.text.contains(".count(7.0)"));
    assert!(pl.play("count", &num(7.5), Phase::Commit).is_err());
}

#[test]
fn a_target_that_cannot_be_written_still_plays_and_writes_nothing() {
    let c = checked();
    let mut p = built(&c);
    let cs: Vec<Control> = controls(&c, &mut p)
        .into_iter()
        .map(|x| if x.name == "gap" { x.with_to("a.nowhere") } else { x })
        .collect();
    let mut pl = Player::new(cs, Host::new(&c));
    let r = pl.play("gap", &num(1.0), Phase::Commit).unwrap();
    assert!(r.delivered && !r.written);
    assert_eq!(r.disabled.unwrap().code, "H011");
    assert!(pl.seams.edits.is_empty());
}

#[test]
fn a_tempo_with_no_target_is_delivered_each_time_equal_to_the_last_or_not() {
    let c = checked();
    let mut pl = player(&c);
    for _ in 0..3 {
        pl.play("tempo", &num(90.0), Phase::Commit).unwrap();
    }
    assert_eq!(pl.seams.delivered.len(), 3);
    assert!(pl.seams.delivered.iter().all(|d| d.1 == r#"{"value":90}"#));
}

const HOST: u32 = 7;

fn shown_view(c: &Checked) -> View {
    let mut p = built(c);
    let st = match p.call("init_state", vec![]) {
        Ok(Outcome::Value(v)) => v,
        _ => Val::Unit,
    };
    let _ = st;
    let node = {
        let Ok(Outcome::Value(s)) = p.call("make_st", vec![]) else {
            panic!("make_st")
        };
        let a = p.program_value("a").cloned().unwrap();
        let v = {
            let Ok(Outcome::Value(v)) = p.call("make_view", vec![]) else {
                panic!("make_view")
            };
            v
        };
        let Ok(Outcome::Value(n)) = p.call_ui(p.ui_items()[0].root, UiEntryKind::View, "forms", vec![s, a, v]) else {
            panic!("forms")
        };
        Reader::new(c).node(&n).unwrap()
    };
    let mut view = View::new(HOST, VIEW_NODE_BASE, 100_000);
    view.render(&node, None, &Options::default()).unwrap();
    view
}

fn target_of(view: &View, pick: impl Fn(&wb_ui::dom::DomNode) -> bool) -> u32 {
    fn walk(n: &wb_ui::dom::DomNode, pick: &dyn Fn(&wb_ui::dom::DomNode) -> bool) -> Option<u32> {
        if pick(n) {
            return Some(n.id);
        }
        n.kids.iter().find_map(|k| walk(k, pick))
    }
    walk(view.dom().unwrap(), &pick).expect("a node")
}

fn ev(node: u32, kind: u32, value: &str) -> Event {
    Event {
        node,
        target: node,
        kind,
        mods: 0,
        pointer: 0,
        x: 0.0,
        y: 0.0,
        box_w: 0.0,
        box_h: 0.0,
        value: value.into(),
        under: Vec::new(),
    }
}

#[test]
fn a_views_click_and_bound_input_become_the_controls_record_and_a_bad_payload_is_refused() {
    let src = SOURCE.replace("pub let a =", "fn make_st() -> St { return St(n: 1) }\nfn make_view() -> View { return View(time: 0.0, paused: false, live: true, extent: none) }\npub let a =");
    let c = check_source(&src);
    assert!(c.ok(), "{:?}", c.diagnostics);
    let view = shown_view(&c);
    let mut p = built(&c);
    let cs = controls(&c, &mut p);
    let text_has = |s: &'static str| {
        move |n: &wb_ui::dom::DomNode| {
            n.kids
                .iter()
                .any(|k| matches!(&k.kind, wb_ui::dom::Kind::Text(t) if t == s))
        }
    };
    // a click sends the record it was written with, once, as a commit
    let three = target_of(&view, text_has("three"));
    let r = route(&c, &view, &cs, &ev(three, event::ACTIVATE, "")).unwrap();
    assert_eq!(
        r,
        Some(Routed::Control {
            control: "pick".into(),
            record: Record::new().with("node", Field::Int(3)),
            phase: Phase::Commit
        })
    );
    // a bound range previews on input and commits at change, as a record holding its value
    let range = target_of(&view, |n| n.tag() == Some("input"));
    let r = route(&c, &view, &cs, &ev(range, event::INPUT, "75")).unwrap();
    assert_eq!(
        r,
        Some(Routed::Control {
            control: "tempo".into(),
            record: num(75.0),
            phase: Phase::Preview
        })
    );
    let r = route(&c, &view, &cs, &ev(range, event::CHANGE_VALUE, "75")).unwrap();
    assert_eq!(
        r,
        Some(Routed::Control {
            control: "tempo".into(),
            record: num(75.0),
            phase: Phase::Commit
        })
    );
    // a payload that is no record, and a Control the page lacks, are refused with N012, not trusted
    let junk = target_of(&view, text_has("junk"));
    assert_eq!(
        route(&c, &view, &cs, &ev(junk, event::ACTIVATE, "")).unwrap_err().code,
        "N012"
    );
    let nobody = target_of(&view, text_has("nobody"));
    assert_eq!(
        route(&c, &view, &cs, &ev(nobody, event::ACTIVATE, ""))
            .unwrap_err()
            .code,
        "N012"
    );
    // the value then goes through the judge, never clamped: 500 is refused where a range input would have held it
    let mut pl = Player::new(cs.clone(), Host::new(&c));
    let Some(Routed::Control { control, record, phase }) =
        route(&c, &view, &cs, &ev(range, event::CHANGE_VALUE, "500")).unwrap()
    else {
        panic!()
    };
    assert!(matches!(pl.play(&control, &record, phase), Err(PlayError::Refused(_))));
}

#[test]
fn the_generated_controls_view_draws_every_control_but_a_record_one_and_routes_its_events() {
    let c = checked();
    let mut p = built(&c);
    let cs = controls(&c, &mut p);
    let shown = |_: &str, _: Option<&str>| None;
    let node = controls_view(&cs, &shown);
    let mut view = View::new(HOST, VIEW_NODE_BASE, 100_000);
    let value = value_of(&cs, &shown);
    let options = options_of(&cs, &shown);
    let opts = Options {
        value_of: Some(&value),
        options_of: Some(&options),
        ..Options::default()
    };
    view.render(&node, None, &opts).unwrap();
    let markup = view.dom().unwrap().markup();
    assert!(
        markup.contains("<button data-hold=\"\" wb-gesture=\"\">Hold</button>")
            && markup.contains("<button data-hold=\"\" wb-gesture=\"\">Latch</button>"),
        "{markup}"
    );
    assert!(
        markup.contains("<button data-hold=\"\" wb-gesture=\"\">63</button>"),
        "the last of four triggers from 60: {markup}"
    );
    assert!(
        markup.contains("type=\"range\"") && markup.contains("type=\"checkbox\"") && markup.contains("type=\"color\""),
        "{markup}"
    );
    assert!(
        markup.contains("Sine") && markup.contains("Square"),
        "a choice lists its options: {markup}"
    );
    assert!(markup.contains("maxlength=\"3\""), "a text takes its max: {markup}");
    assert!(!markup.contains(">pick<"), "a record Control is not drawn");
    let mut page = Page::new(HOST);
    let r = View::new(HOST, VIEW_NODE_BASE, 100_000)
        .render(&node, None, &opts)
        .unwrap();
    page.apply(&r.patches);
    let ck = checked();
    let at = |tag: &str, text: &str| {
        target_of(&view, |n| {
            n.tag() == Some(tag)
                && n.kids
                    .iter()
                    .any(|k| matches!(&k.kind, wb_ui::dom::Kind::Text(t) if t == text))
        })
    };
    assert_eq!(
        view.node(at("button", "Latch")).unwrap().listens,
        vec![
            event::POINTER_DOWN,
            event::POINTER_MOVE,
            event::POINTER_UP,
            event::POINTER_CANCEL
        ],
        "a held button hears the press, the slide, the release and a lost pointer"
    );
    // a press on a button sends its record with that button true, and its release sends it false (the retired JS page module's hold)
    let go = |id: u32, kind, v: &str| route(&ck, &view, &cs, &ev(id, kind, v)).unwrap();
    let rec = |p: &Record| p.json();
    let mut held = Held::new();
    let at_pointer = |held: &mut Held, id: u32, kind, pointer: u32| {
        let mut e = ev(id, kind, "");
        e.pointer = pointer;
        let mut sent = held.route(&cs, &view, &e);
        assert!(sent.len() <= 1, "one record at most here: {sent:?}");
        sent.pop()
    };
    assert_eq!(
        go(at("button", "Latch"), event::ACTIVATE, ""),
        None,
        "a click alone sends nothing"
    );
    let Some(Routed::Control { record, phase, control }) =
        at_pointer(&mut held, at("button", "Latch"), event::POINTER_DOWN, 1)
    else {
        panic!()
    };
    assert_eq!(
        (control.as_str(), rec(&record), phase),
        ("pads", r#"{"hold":false,"latch":true}"#.to_owned(), Phase::Commit)
    );
    // a second button held at once keeps the first (a chord)
    let Some(Routed::Control { record, .. }) = at_pointer(&mut held, at("button", "Hold"), event::POINTER_DOWN, 2)
    else {
        panic!()
    };
    assert_eq!(rec(&record), r#"{"hold":true,"latch":true}"#);
    let Some(Routed::Control { record, .. }) = at_pointer(&mut held, at("button", "Latch"), event::POINTER_UP, 1)
    else {
        panic!()
    };
    assert_eq!(rec(&record), r#"{"hold":true,"latch":false}"#);
    // a lost pointer lets go too, whatever node it names, and a second let go sends nothing
    let Some(Routed::Control { record, .. }) = at_pointer(&mut held, 0, event::POINTER_CANCEL, 2) else {
        panic!()
    };
    assert_eq!(rec(&record), r#"{"hold":false,"latch":false}"#);
    assert_eq!(at_pointer(&mut held, 0, event::POINTER_UP, 2), None);
    let Some(Routed::Control { record, .. }) = at_pointer(&mut held, at("button", "62"), event::POINTER_DOWN, 1) else {
        panic!()
    };
    assert_eq!(rec(&record), r#"{"index":62,"on":true,"velocity":1}"#);
    // the same trigger pressed again after its release sends the same record again
    let Some(Routed::Control { record: off, .. }) = at_pointer(&mut held, at("button", "62"), event::POINTER_UP, 1)
    else {
        panic!()
    };
    assert_eq!(rec(&off), r#"{"index":62,"on":false,"velocity":1}"#);
    let Some(Routed::Control { record: again, .. }) = at_pointer(&mut held, at("button", "62"), event::POINTER_DOWN, 1)
    else {
        panic!()
    };
    assert_eq!(rec(&again), rec(&record));
    // a range previews at input and commits at change; a checkbox sends a bool
    let range = target_of(&view, |n| n.attrs.get("type").map(String::as_str) == Some("range"));
    let Some(Routed::Control { phase, .. }) = go(range, event::INPUT, "100") else {
        panic!()
    };
    assert_eq!(phase, Phase::Preview);
    let check = target_of(&view, |n| n.attrs.get("type").map(String::as_str) == Some("checkbox"));
    let Some(Routed::Control { record, control, .. }) = go(check, event::CHANGE_VALUE, "true") else {
        panic!()
    };
    assert_eq!(
        (control.as_str(), rec(&record)),
        ("mute", r#"{"value":true}"#.to_owned())
    );
    // a choice sends its member; the color input sends channels from its hex
    let menu = target_of(&view, |n| n.tag() == Some("select"));
    let Some(Routed::Control { record, .. }) = go(menu, event::CHANGE_VALUE, "square") else {
        panic!()
    };
    assert_eq!(rec(&record), r#"{"value":"square"}"#);
    let color = target_of(&view, |n| n.attrs.get("type").map(String::as_str) == Some("color"));
    let Some(Routed::Control { record, .. }) = go(color, event::CHANGE_VALUE, "#ff0000") else {
        panic!()
    };
    assert_eq!(rec(&record), r#"{"value":[1,0,0]}"#);
}

#[test]
fn a_keyed_controls_generated_form_is_one_for_each_instance_and_sends_its_key() {
    let c = checked();
    let mut p = built(&c);
    let cs: Vec<Control> = controls(&c, &mut p)
        .into_iter()
        .filter(|x| x.name == "gap")
        .map(|x| {
            x.with_instances(vec![
                Instance {
                    key: "a".into(),
                    ..Instance::default()
                },
                Instance {
                    key: "b".into(),
                    ..Instance::default()
                },
            ])
        })
        .collect();
    let shown = |_: &str, k: Option<&str>| (k == Some("b")).then_some(Field::Num(2.0));
    let node = controls_view(&cs, &shown);
    let value = value_of(&cs, &shown);
    let mut view = View::new(HOST, VIEW_NODE_BASE, 100_000);
    view.render(
        &node,
        None,
        &Options {
            value_of: Some(&value),
            ..Options::default()
        },
    )
    .unwrap();
    let markup = view.dom().unwrap().markup();
    assert!(markup.contains("Gap [a]") && markup.contains("Gap [b]"), "{markup}");
    let mut seen = Vec::new();
    fn walk(n: &wb_ui::dom::DomNode, out: &mut Vec<(u32, Option<String>)>) {
        if n.tag() == Some("input") && n.attrs.get("type").map(String::as_str) == Some("range") {
            out.push((n.id, n.props.get("value").cloned()));
        }
        n.kids.iter().for_each(|k| walk(k, out));
    }
    walk(view.dom().unwrap(), &mut seen);
    assert_eq!(
        seen.len(),
        2,
        "a slider for each instance (its number field sits beside it)"
    );
    assert_eq!(seen[1].1.as_deref(), Some("2"), "an instance shows its own value");
    let Some(Routed::Control { record, .. }) = route(&c, &view, &cs, &ev(seen[1].0, event::INPUT, "1.5")).unwrap()
    else {
        panic!()
    };
    assert_eq!(record.json(), r#"{"value":1.5,"key":"b"}"#);
}

/// The review of 9047bcbe (rev58b): each test is a probe that reproduces a finding.
mod review_probes {
    use super::*;

    /// A blur lets go of every key, a toggle's included: the next press flips it.
    #[test]
    fn a_toggle_key_pressed_again_after_a_blur_release_flips_it() {
        let c = checked();
        let mut p = built(&c);
        let cs = controls(&c, &mut p);
        let mut k = KeyState::new(&cs, keyed(&cs, &[]));
        k.unlock();
        assert!(
            matches!(k.press("KeyM", true), Pressed::Record { .. }),
            "a first press flips it"
        );
        k.release();
        assert!(
            matches!(k.press("KeyM", true), Pressed::Record { .. }),
            "the keyup was lost with the focus: the next press is a new press"
        );
    }

    /// A blur forgets every held key of every kind: a lone keyup afterward changes nothing.
    #[test]
    fn a_blur_forgets_every_held_key_of_every_kind() {
        let c = checked();
        let mut p = built(&c);
        let cs = controls(&c, &mut p);
        let mut k = KeyState::new(&cs, keyed(&cs, &[]));
        k.unlock();
        k.press("KeyM", true);
        k.press("KeyH", true);
        k.release();
        assert!(matches!(k.press("KeyM", true), Pressed::Record { .. }));
        assert_eq!(k.press("KeyH", false), Pressed::Nothing);
    }

    #[test]
    fn a_number_control_shows_its_records_default_first() {
        // [control.record]: a `number` Control over `{ value: f64 in <lo>...<hi> = <first> }` starts at <first>
        let c = checked();
        let mut p = built(&c);
        let cs = controls(&c, &mut p);
        assert_eq!(get(&cs, "tempo").first_value(), Some(Field::Num(120.0)));
        // the other kinds, and a Control with no default, take the same rule
        assert_eq!(get(&cs, "gap").first_value(), Some(Field::Num(1.0)));
        assert_eq!(
            get(&cs, "cutoff").first_value(),
            Some(Field::Num(1.0)),
            "inside 0.1...1.7, not its least"
        );
        assert_eq!(get(&cs, "hue").first_value(), Some(Field::Vec(vec![0.5, 0.5, 0.5])));
        assert_eq!(get(&cs, "mute").first_value(), Some(Field::Bool(false)));
    }

    #[test]
    fn a_default_that_is_not_a_zero_or_a_first_member_is_the_first_value_of_every_kind() {
        let src = SOURCE
            .replace(
                "record WaveRec { value: Wave = .sine }",
                "record WaveRec { value: Wave = .square }",
            )
            .replace(
                "record Mute { value: bool = false }",
                "record Mute { value: bool = true }",
            )
            .replace(
                "record Word { value: String = \"\" }",
                "record Word { value: String = \"hi\" }",
            )
            .replace(
                "record Tempo { value: f64 in 40...240 = 120.0 }",
                "record Tempo { value: f64 in -40...240 = -12.5 }",
            );
        let c = check_source(&src);
        assert!(c.ok(), "{:?}", c.diagnostics);
        let mut p = built(&c);
        let cs = controls(&c, &mut p);
        assert_eq!(get(&cs, "wave").first_value(), Some(Field::Member("square".into())));
        assert_eq!(get(&cs, "mute").first_value(), Some(Field::Bool(true)));
        assert_eq!(get(&cs, "word").first_value(), Some(Field::Str("hi".into())));
        assert_eq!(get(&cs, "tempo").first_value(), Some(Field::Num(-12.5)));
    }

    #[test]
    fn a_record_may_leave_out_an_optional_field() {
        let src = SOURCE.replace(
            "record Pick { node: int in 0...9 }",
            "record Pick { node: int in 0...9, note: String? }",
        );
        let c = check_source(&src);
        assert!(c.ok(), "{:?}", c.diagnostics);
        let mut p = built(&c);
        let cs = controls(&c, &mut p);
        let r = Record::new().with("node", Field::Int(3));
        assert!(get(&cs, "pick").judge(&r).is_ok(), "{:?}", get(&cs, "pick").judge(&r));
        assert!(
            get(&cs, "pick").judge(&Record::new()).is_err(),
            "a field with no default and no `?` is still required"
        );
    }

    #[test]
    fn a_keyed_instance_with_an_empty_key_can_send() {
        let c = checked();
        let mut p = built(&c);
        let cs: Vec<Control> = controls(&c, &mut p)
            .into_iter()
            .filter(|c| c.name == "gap")
            .map(|c| {
                c.with_instances(vec![Instance {
                    key: String::new(),
                    ..Instance::default()
                }])
            })
            .collect();
        let shown = |_: &str, _: Option<&str>| None;
        let node = controls_view(&cs, &shown);
        let value = value_of(&cs, &shown);
        let mut view = View::new(HOST, VIEW_NODE_BASE, 100_000);
        view.render(
            &node,
            None,
            &Options {
                value_of: Some(&value),
                ..Options::default()
            },
        )
        .unwrap();
        let mut id = None;
        fn walk(n: &wb_ui::dom::DomNode, out: &mut Option<u32>) {
            if n.tag() == Some("input") && n.attrs.get("type").map(String::as_str) == Some("range") {
                *out = Some(n.id);
            }
            n.kids.iter().for_each(|k| walk(k, out));
        }
        walk(view.dom().unwrap(), &mut id);
        let Some(Routed::Control { record, .. }) =
            route(&c, &view, &cs, &ev(id.unwrap(), event::INPUT, "1.5")).unwrap()
        else {
            panic!()
        };
        assert!(cs[0].judge(&record).is_ok(), "{:?}", cs[0].judge(&record));
    }

    #[test]
    fn a_key_let_up_while_a_text_control_has_focus_is_not_left_held() {
        let c = checked();
        let mut p = built(&c);
        let cs = controls(&c, &mut p);
        let word = cs.iter().position(|c| c.name == "word").unwrap();
        let mut k = KeyState::new(&cs, keyed(&cs, &[]));
        k.unlock();
        k.press("KeyH", true);
        k.focus(Some(word));
        // a key let up that was held is the button's release, sent though a text field has focus
        let Pressed::Record { record, .. } = k.press("KeyH", false) else {
            panic!("the keyup of a held key still releases")
        };
        assert_eq!(record.json(), r#"{"hold":false,"latch":false}"#);
        // a key typed into the field (down or up) is still the field's
        assert_eq!(k.press("KeyH", true), Pressed::Unmapped);
        assert_eq!(
            k.press("KeyH", false),
            Pressed::Unmapped,
            "never held, so nothing to let up"
        );
        k.focus(None);
        assert!(k.release().is_empty(), "the pad button went up while the person typed");
    }
}

/// Probes of rev58e's review of 945c2453, kept as the red tests of the findings they confirm.
mod review58e {
    use super::*;

    #[test]
    fn a_second_press_by_one_pointer_lets_the_first_trigger_go() {
        let c = checked();
        let mut p = built(&c);
        let cs = controls(&c, &mut p);
        let shown = |_: &str, _: Option<&str>| None;
        let node = controls_view(&cs, &shown);
        let value = value_of(&cs, &shown);
        let options = options_of(&cs, &shown);
        let mut view = View::new(HOST, VIEW_NODE_BASE, 100_000);
        view.render(
            &node,
            None,
            &Options {
                value_of: Some(&value),
                options_of: Some(&options),
                ..Options::default()
            },
        )
        .unwrap();
        let at = |text: &str| {
            target_of(&view, |n| {
                n.tag() == Some("button")
                    && n.kids
                        .iter()
                        .any(|k| matches!(&k.kind, wb_ui::dom::Kind::Text(t) if t == text))
            })
        };
        let mut held = Held::new();
        let mut send = |id: u32, kind: u32| {
            let mut e = ev(id, kind, "");
            e.pointer = 1;
            held.route(&cs, &view, &e)
        };
        let sent: Vec<String> = [
            send(at("60"), event::POINTER_DOWN),
            send(at("61"), event::POINTER_DOWN),
            send(at("61"), event::POINTER_UP),
        ]
        .into_iter()
        .flatten()
        .filter_map(|r| match r {
            Routed::Control { record, .. } => Some(record.json()),
            _ => None,
        })
        .collect();
        assert!(
            sent.iter()
                .any(|j| j.contains(r#""index":60"#) && j.contains(r#""on":false"#)),
            "note 60 went on and was never turned off: {sent:?}"
        );
    }

    #[test]
    fn a_commit_from_a_person_ends_the_device_gesture_it_overtook() {
        let c = checked();
        let mut pl = player(&c);
        pl.device("gap", &num(1.0), 1000.0).unwrap();
        pl.play("gap", &num(3.0), Phase::Commit).unwrap();
        assert!(
            pl.settle(9999.0).is_empty(),
            "the person's commit is the last word; the stale device record must not be committed over it"
        );
    }
}

/// B7rkXy: the player and the write-back share one Literal, so the host passes it through unconverted.
#[test]
fn the_players_literal_is_the_write_backs_literal() {
    let from_play: EvalLiteral = Literal::Int(3);
    let back: Literal = EvalLiteral::F64(1.5);
    assert_eq!((from_play, back), (EvalLiteral::Int(3), Literal::F64(1.5)));
}
