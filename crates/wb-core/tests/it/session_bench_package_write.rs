//! A part's Control with `to:` whose target's literal lives in a package file (leaf vv4Gs1,
//! project/2026-12-07-package-file-writes-design.md): over the camera workbench with its lens held by the package (the
//! surfaces are the package file's literals), a move previews the run on the package file with the literal written, the
//! release commits one edit naming that file, the editor core applies it as one step, and the editor's next job (and an
//! undo's) is taken in place. The camera workbench is no founding example.

use wb_abi::schema::{event, job_kind};
use wb_abi::{Event, Patch, RunFile, RunJob};
use wb_core::Session;
use wb_core::live::Commit;
use wb_core::session_run::{SessionRun, Taken};
use wb_core::texts::{Doc, Open, PackageDoc};

pub(super) const CAMERA: &str = include_str!("../../../../crates/fixtures/workbench-page/camera/camera.bench");
pub(super) const LENSBENCH: &str =
    include_str!("../../../../crates/fixtures/workbench-page/camera/packages/lensbench/lensbench.bench");
pub(super) const SCENE: &str =
    include_str!("../../../../crates/fixtures/workbench-page/camera/packages/scene/scene.bench");
pub(super) const LENS_PATH: &str = "lensbench/lensbench.bench";

const RADIUS: &str = "  /// Front radius\n  control rfront = .number(to: (p) => p.surface[0].radius, step: 1.0)\n";
pub(super) const SURFACES: &str = "  .surface(radius: 60, t: 6, index: 1.5)\n  .surface(radius: -60, t: 4, index: 1)\n  .surface(radius: 0, t: 0, index: 1)\n";

/// The camera workbench's lens part as it reads there, before its surfaces.
pub(super) const DESIGN: &str =
    "let design = LensBench()\n  .sensor(sensor)\n  .fnumber(fnumber)\n  .objdist(objdist)\n";

/// The camera workbench's three lens sliders, as the entry file holds them.
pub(super) const PARAMS: &str = "let sensor = param(43.27, in: 5.0...120.0)\nlet fnumber = param(2.0, in: 0.7...22.0)\nlet objdist = param(1500.0, in: 150.0...1000000.0)\n";

/// The lens package with the Control added to its `ui` block and the camera's lens held as its own `lens`, with the
/// camera's three params beside it.
pub(super) fn lensbench() -> String {
    let at = "  /// Slide\n  /// Moves the lens along its axis.\n";
    assert!(LENSBENCH.contains(at), "the lens package's ui block moved");
    let lens = DESIGN.replace("let design", "export let lens");
    format!(
        "{}\n{PARAMS}\n/// The camera workbench's lens: its surfaces are this file's literals.\n{lens}{SURFACES}",
        LENSBENCH.replace(at, &format!("{RADIUS}{at}"))
    )
}

/// The camera workbench with the package's `lens` as its lens part, so no surface is a literal of this file.
pub(super) fn camera() -> String {
    assert!(
        CAMERA.contains(DESIGN) && CAMERA.contains(SURFACES),
        "the camera workbench moved"
    );
    let text = CAMERA
        .replace("use lensbench { LensBench }", "use lensbench { lens }")
        .replace(&format!("{DESIGN}{SURFACES}"), "")
        // The sliders moved into the package with the design: a name is a param once (A091, [param.id]).
        .replace(PARAMS, "")
        .replace("design.", "lens.")
        .replace(".part(design)", ".part(lens)");
    assert!(
        !text.contains(".surface(") && !text.contains("design.") && !text.contains("= param("),
        "{text}"
    );
    text
}

pub(super) fn files(lens: &str) -> Vec<RunFile> {
    vec![
        RunFile {
            path: LENS_PATH.into(),
            bytes: lens.into(),
            pkg: 0,
        },
        RunFile {
            path: "scene/scene.bench".into(),
            bytes: SCENE.into(),
            pkg: 0,
        },
    ]
}

pub(super) fn job(n: u32, text: &str, lens: &str) -> RunJob {
    RunJob {
        job: n,
        name: "camera.bench".into(),
        text: text.into(),
        step: n,
        kind: job_kind::TEXT,
        files: files(lens),
        ..RunJob::default()
    }
}

pub(super) fn at(kind: u32, node: u32, value: &str) -> Event {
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

/// The input of the Control labeled `label` in whichever pane draws the `.controls` form.
fn range_of(s: &mut SessionRun, label: &str) -> u32 {
    let shown: Vec<Patch> = (0..6).flat_map(|pane| s.show(pane)).collect();
    let at = shown
        .iter()
        .position(|p| matches!(p, Patch::TextNode { text, .. } if text == label))
        .unwrap_or_else(|| panic!("no Control labeled `{label}`: {shown:?}"));
    shown[at..]
        .iter()
        .find_map(|p| match p {
            Patch::Create { id, tag, .. } if tag == "input" => Some(*id),
            _ => None,
        })
        .expect("the label has an input")
}

/// The value the input `node` shows, in the panes drawn now.
fn shown_value(s: &mut SessionRun, node: u32) -> String {
    (0..6)
        .flat_map(|pane| s.show(pane))
        .find_map(|p| match p {
            Patch::Prop { id, name, value } if id == node && name == "value" => Some(value),
            _ => None,
        })
        .expect("the input shows a value")
}

pub(super) fn applied(base: &str, c: &Commit) -> String {
    let units: Vec<u16> = base.encode_utf16().collect();
    let mut out = units[..c.start as usize].to_vec();
    out.extend_from_slice(&c.text);
    out.extend_from_slice(&units[(c.start + c.del) as usize..]);
    String::from_utf16(&out).expect("text")
}

pub(super) fn opened() -> (SessionRun, u32) {
    let mut s = SessionRun::new();
    let a = s.take(&job(1, &camera(), &lensbench()), None);
    assert!(a.report.diags.is_empty(), "{:?}", a.report.diags);
    let node = range_of(&mut s, "Front radius");
    (s, node)
}

#[test]
fn a_controls_target_in_a_package_file_shows_its_literal() {
    let mut s = SessionRun::new();
    s.take(&job(1, &camera(), &lensbench()), None);
    let patches: Vec<Patch> = (0..6).flat_map(|pane| s.show(pane)).collect();
    let at = patches
        .iter()
        .position(|p| matches!(p, Patch::TextNode { text, .. } if text == "Front radius"))
        .expect("the label");
    let shown = patches[at..].iter().find_map(|p| match p {
        Patch::Prop { name, value, .. } if name == "value" => Some(value.as_str()),
        _ => None,
    });
    assert_eq!(shown, Some("60"), "the package's `radius: 60`");
}

#[test]
fn a_move_previews_the_package_file_with_the_literal_written_and_commits_nothing() {
    let (mut s, node) = opened();
    s.bench_event(&at(event::INPUT, node, "55"));
    let b = s.bench().expect("bench");
    assert_eq!(b.slider_refusal("lens.surface[0].radius"), None, "written, not refused");
    assert_eq!(b.in_force(), camera(), "the workbench file is not what moved");
    let lens = b.package_file(LENS_PATH).expect("the package file in force");
    assert!(lens.contains(".surface(radius: 55.0, t: 6, index: 1.5)"), "{lens}");
    assert!(s.take_action_commits().is_empty(), "a preview is not a commit");
}

#[test]
fn the_release_commits_one_edit_naming_the_package_file() {
    let (mut s, node) = opened();
    s.bench_event(&at(event::INPUT, node, "50"));
    s.bench_event(&at(event::INPUT, node, "55"));
    s.bench_event(&at(event::CHANGE_VALUE, node, "55"));
    let c = s.take_action_commits();
    assert_eq!(c.len(), 1, "one file, one edit: {c:?}");
    assert_eq!(c[0].file.as_deref(), Some(LENS_PATH));
    assert_eq!(c[0].base_hash, wb_abi::text_hash(lensbench().encode_utf16()));
    let written = applied(&lensbench(), &c[0]);
    assert_eq!(
        written,
        lensbench().replace(".surface(radius: 60, t: 6,", ".surface(radius: 55.0, t: 6,")
    );
    assert!(s.take_action_commits().is_empty(), "taken once");
}

#[test]
fn the_editors_job_after_the_commit_and_after_its_undo_is_taken_in_place() {
    let (mut s, node) = opened();
    s.bench_event(&at(event::CHANGE_VALUE, node, "55"));
    let c = s.take_action_commits();
    let written = applied(&lensbench(), &c[0]);
    let a = s.take(&job(2, &camera(), &written), None);
    assert_eq!(a.taken, Taken::InPlace, "{:?}", a.report.diags);
    assert_eq!(
        s.bench().expect("bench").package_file(LENS_PATH).as_deref(),
        Some(written.as_str())
    );
    let back = s.take(&job(3, &camera(), &lensbench()), None);
    assert_eq!(back.taken, Taken::InPlace, "{:?}", back.report.diags);
    assert_eq!(shown_value(&mut s, node), "60", "the undo's files put the literal back");
    assert_eq!(
        s.bench().expect("bench").package_file(LENS_PATH).as_deref(),
        Some(lensbench().as_str())
    );
}

/// End to end through the editor core: the run worker's commit applied by `Session::commit` writes the package file as
/// one undo step, and the job the editor then sends carries it.
#[test]
fn the_editor_core_takes_the_commit_as_one_step_and_its_job_carries_the_file() {
    let (mut s, node) = opened();
    s.bench_event(&at(event::CHANGE_VALUE, node, "55"));
    let commits = s.take_action_commits();
    let lens = lensbench();
    let mut editor = editor_on(&camera(), &lens);
    editor.commit(&commits, 0, 1.0).expect("a frame");
    let sent = editor.texts().run_files();
    let lens_now = &sent
        .iter()
        .find(|f| f.path == LENS_PATH)
        .expect("sent")
        .text()
        .expect("text");
    assert!(lens_now.contains(".surface(radius: 55.0, t: 6,"), "{lens_now}");
    let a = s.take(&job(2, &camera(), lens_now), None);
    assert_eq!(a.taken, Taken::InPlace, "{:?}", a.report.diags);
    editor.undo(2.0).expect("one undo");
    let sent = editor.texts().run_files();
    assert_eq!(
        sent.iter().find(|f| f.path == LENS_PATH).expect("sent").text(),
        Some(lens.as_str())
    );
}

/// The editor core with the camera workbench `text` and its two packages loaded, the lens package's file `lens`.
pub(super) fn editor_on(text: &str, lens: &str) -> Session {
    let manifest = |name: &str, path: &str, text: &str| {
        format!(
            "{{\"name\": \"{name}\", \"version\": \"0.1.0\", \"modules\": [\"{path}\"], \"files\": {{\"{path}\": \"{}\"}}}}",
            wb_package::hash_bytes(text.as_bytes())
        )
    };
    let doc = |path: &str, text: &str| Doc {
        path: path.into(),
        bytes: text.as_bytes().to_vec(),
    };
    let mut editor = Session::new().with_remote_runs();
    editor.init();
    editor.load_texts(
        Open {
            book: Vec::new(),
            program: Some(("camera.bench".into(), text.to_owned())),
            packages: vec![
                PackageDoc {
                    label: "lensbench".into(),
                    files: vec![
                        doc("wb-package.json", &manifest("lensbench", "lensbench.bench", lens)),
                        doc("lensbench.bench", lens),
                    ],
                },
                PackageDoc {
                    label: "scene".into(),
                    files: vec![
                        doc("wb-package.json", &manifest("scene", "scene.bench", SCENE)),
                        doc("scene.bench", SCENE),
                    ],
                },
            ],
        },
        0.0,
    );
    editor
}
