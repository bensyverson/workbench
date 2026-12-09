//! Review rev82b's probes of a composed part's entry key (`build_key::entry_of`, leaf `joJ8zm`): edits a part's
//! program can observe must build it again; records, replays and rewinds stay exact across a kept part.

use crate::composed::*;
use bench_check::MemorySources;
use wb_run::{Later, RunOptions, Source, Taken, WorkbenchRun};

fn sources() -> &'static MemorySources {
    Box::leak(Box::new(
        MemorySources::new()
            .with_package("lensbench", LENSBENCH)
            .with_package("scene", SCENE),
    ))
}

fn leak(text: &str) -> &'static str {
    Box::leak(text.to_string().into_boxed_str())
}

fn start(text: &str) -> Result<WorkbenchRun<'static>, wb_run::RunError> {
    let text = leak(text);
    let f = fixture(sources(), text, "camera");
    WorkbenchRun::start_source(
        &Source::new(sources(), "main.bench", text),
        &f.composed,
        RunOptions::default(),
    )
}

/// The camera with a top-level `let` no part reads.
fn base() -> String {
    CAMERA.replacen("\n// The lens.", "\nlet unused: f64 = 3.0\n\n// The lens.", 1)
}

/// An edit no part's chain reaches that makes the text fail to build (every top-level `let` is computed at every
/// part's build, `Program::new`): the live run must not take a text a fresh open refuses.
#[test]
fn an_unreached_let_that_traps_at_build_is_refused() {
    let base = base();
    let broken = base.replacen(
        "let unused: f64 = 3.0",
        "fn pick(i: int) -> f64 {\n  let xs: [f64 max 2] = [1.0]\n  return xs[i]\n}\nlet unused: f64 = pick(5)",
        1,
    );
    // it checks, so the run keys each part on what its chain reaches
    let ck = bench_check::check("main.bench", &broken, sources());
    assert!(ck.ok(), "{:?}", ck.diagnostics);
    // a fresh build of it traps
    assert!(
        bench_eval::Program::build(&ck, bench_eval::Budget::default()).is_err(),
        "the text does not build"
    );
    let mut run = start(&base).expect("starts");
    run.run_until(s(1, 1));
    // composed from the base: the composition is the same, and composing the broken text would itself trap
    let f = fixture(sources(), &base, "camera");
    let taken = run.rebuild_now(&broken, &f.composed);
    assert!(taken.is_err(), "the run takes a text that does not build: {taken:?}");
}

/// Two edits, each of one part, then a rewind to between them that keeps the later history: the run reaches the
/// same states and hashes as before the rewind.
#[test]
fn a_rewind_between_two_one_part_edits_reaches_the_same_run() {
    let base = base();
    let one = base.replacen("radius: 60,", "radius: 50,", 1);
    let two = one.replacen(".eye(0.5)", ".eye(0.6)", 1);
    let mut run = start(&base).expect("starts");
    run.input(wb_run::Input::event(s(1, 2), "stage.tap", json(r#"{"x": 0.2}"#)))
        .expect("logged");
    run.run_until(s(1, 1));
    let f1 = fixture(sources(), &one, "camera");
    assert_eq!(run.rebuild_now(&one, &f1.composed).expect("takes one"), Taken::InPlace);
    run.input(wb_run::Input::event(s(3, 2), "stage.tap", json(r#"{"x": 0.7}"#)))
        .expect("logged");
    run.run_until(s(2, 1));
    let f2 = fixture(sources(), &two, "camera");
    assert_eq!(run.rebuild_now(&two, &f2.composed).expect("takes two"), Taken::InPlace);
    run.input(wb_run::Input::event(s(5, 2), "stage.tap", json(r#"{"x": 0.4}"#)))
        .expect("logged");
    run.run_until(s(3, 1));
    let rev = |r: &WorkbenchRun, p: &str| r.part(p).expect("a part").revision();
    assert_eq!((rev(&run, "design"), rev(&run, "stage")), (2, 2));
    let (hashes, design, stage) = (run.hashes().to_vec(), run.state_json("design"), run.state_json("stage"));
    let record = run.record();
    run.rewind(s(3, 2), Later::Keep);
    assert_eq!(
        (rev(&run, "design"), rev(&run, "stage")),
        (2, 1),
        "between the edits: the design's edit in force, the stage's not"
    );
    run.run_until(s(3, 1));
    assert_eq!((rev(&run, "design"), rev(&run, "stage")), (2, 2));
    assert_eq!(run.hashes(), &hashes[..]);
    assert_eq!(run.state_json("design"), design);
    assert_eq!(run.state_json("stage"), stage);
    assert_eq!(run.record(), record);
}

/// A part kept across an edit runs as a fresh run of the edited text would, from the same inputs: what the kept
/// build observes is what the new text says (the stage reads none of what the design's edit changed).
#[test]
fn a_kept_part_steps_as_a_fresh_run_of_the_edited_text() {
    let base = base();
    let edited = base.replacen("radius: 60,", "radius: 50,", 1);
    let mut kept = start(&base).expect("starts");
    let f = fixture(sources(), &edited, "camera");
    assert_eq!(
        kept.rebuild_now(&edited, &f.composed).expect("takes it"),
        Taken::InPlace
    );
    let mut fresh = start(&edited).expect("starts");
    for run in [&mut kept, &mut fresh] {
        run.input(wb_run::Input::event(s(1, 1), "stage.tap", json(r#"{"x": 0.2}"#)))
            .expect("logged");
        run.run_until(s(2, 1));
    }
    assert_eq!(
        kept.part("stage").expect("a part").revision(),
        1,
        "the stage kept its build"
    );
    assert_eq!(kept.state_json("stage"), fresh.state_json("stage"));
    assert_eq!(kept.state_json("design"), fresh.state_json("design"));
}

/// The revisions of the design and the stage after `edit` of `base`, taken in place.
fn revisions_after(base: &str, edit: impl Fn(&str) -> String) -> (u32, u32) {
    let mut run = start(base).expect("starts");
    run.run_until(s(1, 1));
    let text = edit(base);
    assert_ne!(text, base, "the edit changes the text");
    let f = fixture(sources(), &text, "camera");
    assert_eq!(run.rebuild_now(&text, &f.composed).expect("takes it"), Taken::InPlace);
    let rev = |p: &str| run.part(p).expect("a part").revision();
    (rev("design"), rev("stage"))
}

/// A helper the stage reaches only by UFCS (`<x>.<f>()`), only through a record field's type, and only through a
/// default argument: each edit builds the stage again.
#[test]
fn reaches_by_ufcs_a_field_type_and_a_default_build_the_part() {
    let added = "\nfn half(x: f64) -> f64 { return x * 0.5 }\nfn twice(x: f64) -> f64 { return x * 2.0 }\n\
                 enum Side { near, far }\nrecord Inner { side: Side = .near, k: f64 = 1.0 }\n\
                 record Outer { inner: Inner = Inner() }\nfn reach(o: Outer = Outer(), d: f64 = twice(0.5)) -> f64 {\n  \
                 if o.inner.side == .near { return d * o.inner.k }\n  return d\n}\n\n// The lens.";
    let base = CAMERA
        .replacen("\n// The lens.", added, 1)
        .replacen(".eye(0.5)", ".eye((1.0).half())", 1)
        // not `depth`: the workbench's `.edge(..., to: stage.frame.depth)` names that word, so a `fn depth` is reached
        // from the workbench's `let`, which every part keys on (an extra build, never a missed one)
        .replacen("z: 1.5, size: 0.3", "z: reach(), size: 0.3", 1);
    // by UFCS
    assert_eq!(revisions_after(&base, |t| t.replacen("x * 0.5", "x * 0.4", 1)), (1, 2));
    // a default argument's helper
    assert_eq!(revisions_after(&base, |t| t.replacen("x * 2.0", "x * 2.5", 1)), (1, 2));
    // a field's type's field default, two records down, and an enum case
    assert_eq!(
        revisions_after(&base, |t| t.replacen("k: f64 = 1.0", "k: f64 = 1.5", 1)),
        (1, 2)
    );
    assert_eq!(
        revisions_after(&base, |t| t.replacen("side: Side = .near", "side: Side = .far", 1)),
        (1, 2)
    );
    assert_eq!(
        revisions_after(&base, |t| t.replacen(
            "enum Side { near, far }",
            "enum Side { far, near }",
            1
        )),
        (1, 2)
    );
}

/// A new declaration that shadows a core function a part calls: the part names the word, so it is reached.
#[test]
fn a_new_fn_that_shadows_a_core_function_the_part_calls_builds_it() {
    let base = CAMERA.replacen(".eye(0.5)", ".eye(abs(-0.5))", 1);
    assert_eq!(
        revisions_after(&base, |t| t.replacen(
            "\n// The lens.",
            "\nfn abs(x: f64) -> f64 { return 0.25 }\n// The lens.",
            1
        )),
        (1, 2)
    );
}

/// An entry-local file the stage reads through: an edit of it builds the stage (the file is keyed whole).
#[test]
fn an_edit_of_an_entry_local_file_builds_the_part_that_reads_it() {
    let helper = "bench 1\npub fn eyeOf(h: f64) -> f64 { return h }\n";
    let edited_helper = "bench 1\npub fn eyeOf(h: f64) -> f64 { return h + 0.1 }\n";
    let text = leak(
        &CAMERA
            .replacen(
                "use scene { Scene }",
                "use scene { Scene }\nuse \"helper.bench\" { eyeOf as eye }",
                1,
            )
            .replacen(".eye(0.5)", ".eye(eye(0.5))", 1),
    );
    let first: &'static MemorySources = Box::leak(Box::new(
        MemorySources::new()
            .with_package("lensbench", LENSBENCH)
            .with_package("scene", SCENE)
            .with_file("helper.bench", helper),
    ));
    let second: &'static MemorySources = Box::leak(Box::new(
        MemorySources::new()
            .with_package("lensbench", LENSBENCH)
            .with_package("scene", SCENE)
            .with_file("helper.bench", edited_helper),
    ));
    let f = fixture(first, text, "camera");
    let run = WorkbenchRun::start_source(
        &Source::new(first, "main.bench", text),
        &f.composed,
        RunOptions::default(),
    )
    .expect("starts");
    // the same text over the edited file: a fresh key for the stage
    let mut fresh = WorkbenchRun::start_source(
        &Source::new(second, "main.bench", text),
        &f.composed,
        RunOptions::default(),
    )
    .expect("starts");
    fresh.run_until(s(1, 1));
    let key = |r: &WorkbenchRun, p: &str| r.part(p).expect("a part").build_key().cloned();
    assert_ne!(
        key(&run, "stage"),
        key(&fresh, "stage"),
        "the stage's key covers the file it reads"
    );
}

/// A record the kit wrote before leaf `joJ8zm` (at 527700af: tap the stage at 1, take the design-only radius edit at 2,
/// tap at 3, run to 4): the stage was rebuilt and stepped at the edit's instant.
const OLD_RECORD: &str = r#"{"T":"4/1","format":"wb-workbench-record","init":[["design","d91426abe3c65dc181fe4f5ae9a31bdaca8f472c3e9b5397614a69184a566c12"],["stage","52a0db4e7dc3a4cb2ba7361c5cddfe216290392731658e183f8122f9504cc99c"]],"inputs":[{"T":"1/1","kind":"event","name":"stage.tap","value":{"x":0.2}},{"T":"2/1","kind":"rebuild","name":"","value":"bench 1\nuse workbench { Workbench }\nuse lensbench { LensBench }\nuse scene { Scene }\n\n// The three sliders of the lens. Each is one `let`, named by it ([wb.params]).\nlet sensor = param(43.27, in: 5.0...120.0)\nlet fnumber = param(2.0, in: 0.7...22.0)\nlet objdist = param(1500.0, in: 150.0...1000000.0)\n\n// The lens. Its package's builder is `LensBench`; a surface is called with its record's fields by label.\nlet design = LensBench()\n  .sensor(sensor)\n  .fnumber(fnumber)\n  .objdist(objdist)\n  .surface(radius: 50, t: 6, index: 1.5)\n  .surface(radius: -60, t: 4, index: 1)\n  .surface(radius: 0, t: 0, index: 1)\n\n// The scene, in meters in front of the camera.\nlet stage = Scene()\n  .eye(0.5)\n  .shape(x: -0.3, y: 0, z: 0.95, size: 0.2)\n  .shape(x: 0.0, y: 0, z: 1.5, size: 0.3)\n  .shape(x: 0.4, y: 0, z: 2.4, size: 0.5)\n\npub let camera = Workbench()\n  .part(design)\n  .part(stage)\n  // The lens as a camera feeds the scene's lens. Same four fields, same types, so the wire fits both ways.\n  // `focal` and `sensor` are mm on both sides; `focus` is mm ahead (design) into meters depth (stage):\n  // the edges below convert it.\n  .wire(from: design.out.camera, to: stage.in.lens)\n  // The scene's request goes back, delayed (the two wires form a loop, [wb.self-loop]). The lens's\n  // `last 1` input keeps the newest itself, so the wire takes no overflow policy ([wb.wire-options]).\n  .wire(from: stage.out.focusRequest, to: design.in.focusAt, delay: true)\n  // The two packages name the distance differently.\n  .rename(stage.out.focusRequest.distance, design.in.focusAt.to)\n  // `focal` and `sensor` are millimeters on both sides: the shared unit `mm`, so no edge.\n  // lens `ahead` (mm in front of the first vertex) to scene `depth` (meters in front of the camera,\n  // the first vertex at the camera, so no offset): a point p mm ahead is p * 0.001 meters deep.\n  .edge(from: design.frame.ahead, to: stage.frame.depth, scale: [0.001])\n  .clock(.none)\n  .show(.row(items: [\n    (10, design),\n    (4, .column(items: [\n      (3, stage),\n      (1, .controls),\n    ])),\n  ]))\n"},{"T":"3/1","kind":"event","name":"stage.tap","value":{"x":0.9}}],"instants":[{"T":"0/1","parts":[["design","d91426abe3c65dc181fe4f5ae9a31bdaca8f472c3e9b5397614a69184a566c12"],["stage","acd1fc2bcc611d58d88e3de0e7b46ab052826b1d0ab5038830abb0d106760894"]]},{"T":"1/1","parts":[["stage","acd1fc2bcc611d58d88e3de0e7b46ab052826b1d0ab5038830abb0d106760894"]]},{"T":"1001/1000","parts":[["design","33d233a2a4ce723015ce72ed6c6ff68341d93f33818c9d15cdaf52ca90db052a"],["stage","660b3329daacc25dbce3ecbba41d9b1e476bd1b556231634383d930b91d10f2d"]]},{"T":"2/1","parts":[["stage","660b3329daacc25dbce3ecbba41d9b1e476bd1b556231634383d930b91d10f2d"]]},{"T":"3/1","parts":[["stage","660b3329daacc25dbce3ecbba41d9b1e476bd1b556231634383d930b91d10f2d"]]},{"T":"3001/1000","parts":[["design","d8cc57f52aae0adf47557c3d5f9306f59ec537e2f48cd48c2a32b0277c100ef6"],["stage","9cdcb5ccdfdd8d461736f16e43e352ade057eb575a9e45593ea85a0c44bf8484"]]}],"pacing":"none","params":{"design":{"fnumber":2,"objdist":1500,"sensor":43.27},"stage":{"fnumber":2,"objdist":1500,"sensor":43.27}},"seed":0,"stopped":[],"workbench":"camera"}
"#;

/// A record written before leaf `joJ8zm` replays on this kit as it was made, or the change is said to break older
/// records (the README keeps older records readable key by key).
#[test]
#[ignore = "the documented break (README, BUILD_KEYS.md): a record written before joJ8zm whose in-place edit touches one part replays with N005, since the kept part no longer steps at the edit"]
fn red_probe_a_record_from_before_part_keys_replays() {
    let record = wb_run::WorkbenchRecord::from_json(&json(OLD_RECORD)).expect("reads");
    let text = leak(CAMERA);
    let f = fixture(sources(), text, "camera");
    let replay = wb_run::replay_workbench_source(
        &Source::new(sources(), "main.bench", text),
        &f.composed,
        &record,
        RunOptions::default(),
        &|_: &str, t: &str| Ok(fixture(sources(), t, "camera").composed),
    )
    .unwrap_or_else(|e| panic!("{e:?}"));
    assert!(replay.diverged.is_none(), "{:?}", replay.diverged);
}
