//! Lens Bench's actions (leaf ENDVUf, items 19 and 20 of `examples/gallery/lens-bench/COMPLETE.md`): the optimizer that
//! proposes new radii and lands them as one undoable edit, and the prescription exported as a CSV and as a Zemax-style
//! `.zmx`. They are `action` entries of the `lensbench` package's `ui` block, offered as buttons by the workbench file's
//! part and run in the page's run worker (`SessionRun`), the way the page runs them.
//!
//! The `.zmx` is checked against the fields the format's real files carry: `SURF` opens each surface (0 is the object),
//! `CURV` is the curvature (1 / radius), `DISZ` the distance to the next surface (`INFINITY` from an object at
//! infinity), `GLAS` the glass (a model glass is `___BLANK 1 0 <nd> <vd> 0 0 0 0 0 0`), `DIAM` the semi-diameter, and
//! `STOP` flags the aperture stop. What those fields mean follows quartiq/rayopt's `zemax.py` reader (`CURV` sets the
//! curvature, `DISZ` the thickness to the next surface, `GLAS` a name then numeric indices, `DIAM` the semi-diameter,
//! `STOP` the stop) and the `GLAS ___BLANK 1 0 <nd> <vd> ...` model-glass line of optiland issue 1282's sample file.

use super::lens_bench_fixture::{WORKBENCH, case, close, design, num, play, run_files};
use std::sync::Mutex;
use wb_abi::schema::{event, job_kind, save_outcome};
use wb_abi::{Event, Request, RunJob};
use wb_core::Session;
use wb_core::live::Commit;
use wb_core::session_run::SessionRun;

const NAME: &str = "lens-bench.bench";

fn job(n: u32, text: &str) -> RunJob {
    RunJob {
        job: n,
        name: NAME.into(),
        text: text.into(),
        step: n,
        base_step: n.saturating_sub(1),
        kind: job_kind::TEXT,
        files: run_files(),
        ..RunJob::default()
    }
}

fn press(node: u32) -> Event {
    Event {
        node,
        target: node,
        kind: event::ACTIVATE,
        mods: 0,
        pointer: 0,
        x: 0.0,
        y: 0.0,
        box_w: 0.0,
        box_h: 0.0,
        value: String::new(),
        under: Vec::new(),
    }
}

/// The surface lines of a Program's text.
fn surfaces_of(text: &str) -> String {
    text.lines()
        .filter(|l| l.trim_start().starts_with(".surface("))
        .map(|l| format!("{l}\n"))
        .collect()
}

/// The workbench file with the triplet's surfaces and f-number in place of the double Gauss's.
fn triplet_workbench() -> String {
    let triplet = surfaces_of(case("examples/triplet.bench"));
    let mut out = String::new();
    let mut wrote = false;
    for line in WORKBENCH.lines() {
        if line.trim_start().starts_with(".surface(") {
            if !wrote {
                out.push_str(&triplet);
                wrote = true;
            }
            continue;
        }
        out.push_str(&line.replace("param(2.0, in: 0.7...22.0)", "param(3.5, in: 0.7...22.0)"));
        out.push('\n');
    }
    out
}

fn opened(text: &str) -> SessionRun {
    let mut s = SessionRun::new();
    let a = s.take(&job(1, text), None);
    assert!(a.report.diags.is_empty(), "{:?}", a.report.diags);
    s.pane_patches();
    s
}

/// The index of the action whose button says `label`.
fn button(s: &SessionRun, label: &str) -> usize {
    (0..8)
        .find(|i| s.action_node(*i, false).is_some() && s.package_markup().contains(label) && is_nth(s, *i, label))
        .unwrap_or_else(|| panic!("no button `{label}`: {}", s.package_markup()))
}

/// Whether button `i` is the one labeled `label`: the buttons are in the order the `ui` block declares them.
fn is_nth(_s: &SessionRun, i: usize, label: &str) -> bool {
    ["Export CSV", "Export Zemax", "Optimize radii"].get(i) == Some(&label)
}

/// Presses a button and works it out, slice by slice, as the page does.
fn run_action(s: &mut SessionRun, i: usize) -> usize {
    let node = s
        .action_node(i, false)
        .unwrap_or_else(|| panic!("no button {i}: {}", s.package_markup()));
    assert!(s.pane_event(&press(node)).is_some());
    let mut slices = 0;
    while s.has_more() {
        s.continue_work();
        s.pane_patches();
        slices += 1;
        assert!(slices < 4000, "the action ends: {}", s.package_markup());
    }
    slices
}

fn download(s: &mut SessionRun) -> (String, String) {
    let got: Vec<(String, Vec<u8>)> = s
        .take_routing()
        .into_iter()
        .filter_map(|r| match r {
            Request::Download { name, bytes, .. } => Some((name, bytes)),
            _ => None,
        })
        .collect();
    assert_eq!(got.len(), 1, "one file offered: {}", s.package_markup());
    let (name, bytes) = got.into_iter().next().expect("one");
    (name, String::from_utf8(bytes).expect("UTF-8"))
}

fn applied(base: &str, c: &Commit) -> String {
    // a commit's offsets are UTF-16 units, and the workbench file has a non-ASCII letter (Merté)
    let mut units: Vec<u16> = base.encode_utf16().collect();
    let (start, del) = (c.start as usize, c.del as usize);
    units.splice(start..start + del, c.text.iter().copied());
    String::from_utf16(&units).expect("text")
}

// ---- the buttons ---------------------------------------------------------------------------------------------------

/// COMPLETE 19 and 20: the part's package offers its three actions as buttons of the Run pane.
#[test]
fn the_lens_part_offers_an_optimizer_and_two_exports_as_buttons() {
    let s = opened(WORKBENCH);
    let m = s.package_markup();
    for label in ["Export CSV", "Export Zemax", "Optimize radii"] {
        assert!(m.contains(label), "{label} in {m}");
    }
    assert!(m.contains("Actions"), "{m}");
}

/// The solve reports the number the optimizer shrinks (the RMS spot at best focus): the JS optics' value on the triplet
/// (`spotField` over `pupilGrid(3)`, `bestShift`, `statsAt`, averaged over the three field points; node printed it).
#[test]
fn the_solve_reports_the_rms_spot_the_optimizer_shrinks() {
    let (efl, rms) = efl_rms(&triplet_workbench());
    close(efl, 50.00340507754251, "efl");
    close(rms, 39.11054894838551, "the RMS spot, micrometers");
}

// ---- 20: the exports -----------------------------------------------------------------------------------------------

/// COMPLETE 20: the double Gauss as a CSV, one row per surface with its radius, thickness, glass, indices, semi-diameter
/// and the stop, the last thickness the back focal distance.
#[test]
fn the_double_gauss_exports_as_a_csv_a_spreadsheet_reads() {
    let mut s = opened(WORKBENCH);
    let i = button(&s, "Export CSV");
    run_action(&mut s, i);
    let (name, csv) = download(&mut s);
    assert_eq!(name, "design.csv");
    let rows: Vec<Vec<&str>> = csv.lines().map(|l| l.split(',').collect()).collect();
    assert_eq!(
        rows[0],
        [
            "surface",
            "radius_mm",
            "thickness_mm",
            "glass",
            "nd",
            "vd",
            "semi_diameter_mm",
            "stop"
        ]
    );
    assert_eq!(rows.len(), 12, "a header and the eleven surfaces: {csv}");
    assert!(rows.iter().all(|r| r.len() == 8), "every row has eight cells: {csv}");
    assert_eq!(rows[1], ["1", "83.6", "10.75", "642480", "1.64238", "48", "44.5", ""]);
    assert_eq!(rows[2], ["2", "321", "1.65", "air", "1", "", "41", ""]);
    assert_eq!(rows[6], ["6", "0", "9.45", "air", "1", "", "20.5", "stop"]);
    assert_eq!(rows[7][3..6], ["673322", "1.6727", "32.2"]);
    // the last surface's thickness is the back focal distance, as the readout says it (65.3287)
    assert_eq!(rows[11][..3], ["11", "-120", "65.328693"]);
    assert_eq!(rows[11][6], "33");
}

/// A surface as the design writes it: radius, thickness, semi-diameter and the glass's nd and vd.
type Row = (f64, f64, f64, Option<(&'static str, &'static str)>);

/// What the `.zmx` says of one surface, by the keys a reader looks for.
#[derive(Default, Debug)]
struct Surf {
    curv: Option<f64>,
    disz: Option<String>,
    glas: Option<Vec<String>>,
    diam: Option<f64>,
    stop: bool,
}

fn zmx_surfaces(text: &str) -> Vec<Surf> {
    let mut out: Vec<Surf> = Vec::new();
    for line in text.lines() {
        let mut words = line.split_whitespace();
        let Some(key) = words.next() else { continue };
        let rest: Vec<String> = words.map(str::to_owned).collect();
        if key == "SURF" {
            assert_eq!(rest, [out.len().to_string()], "surfaces are numbered in order");
            out.push(Surf::default());
            continue;
        }
        let Some(at) = out.last_mut() else { continue };
        match key {
            "CURV" => at.curv = Some(rest[0].parse().expect("a curvature")),
            "DISZ" => at.disz = Some(rest[0].clone()),
            "GLAS" => at.glas = Some(rest),
            "DIAM" => at.diam = Some(rest[0].parse().expect("a semi-diameter")),
            "STOP" => at.stop = true,
            _ => {}
        }
    }
    out
}

/// COMPLETE 20: the double Gauss as a Zemax-style `.zmx`, checked field by field against the design.
#[test]
fn the_double_gauss_exports_as_a_zmx_with_the_formats_fields() {
    let mut s = opened(WORKBENCH);
    let i = button(&s, "Export Zemax");
    run_action(&mut s, i);
    let (name, zmx) = download(&mut s);
    assert_eq!(name, "design.zmx");
    for header in ["VERS ", "MODE SEQ", "NAME design", "UNIT MM", "ENPD ", "WAVM "] {
        assert!(zmx.lines().any(|l| l.starts_with(header)), "{header} in {zmx}");
    }
    let surf = zmx_surfaces(&zmx);
    // the object, the eleven surfaces and the image
    assert_eq!(surf.len(), 13, "{zmx}");
    assert_eq!(surf[0].disz.as_deref(), Some("INFINITY"), "an object at infinity");
    let want: [Row; 11] = [
        (83.6, 10.75, 44.5, Some(("1.64238", "48"))),
        (321.0, 1.65, 41.0, None),
        (44.8, 15.55, 40.5, Some(("1.62306", "56.9"))),
        (-1150.0, 5.05, 31.0, Some(("1.57566", "41.2"))),
        (28.3, 9.45, 20.5, None),
        (0.0, 9.45, 20.5, None),
        (-38.5, 5.05, 20.5, Some(("1.6727", "32.2"))),
        (50.5, 21.22, 26.0, Some(("1.64238", "48"))),
        (-53.2, 0.97, 33.0, None),
        (106.0, 13.9, 33.5, Some(("1.64238", "48"))),
        (-120.0, 65.328693, 33.0, None),
    ];
    for (k, (radius, t, semi, glass)) in want.iter().enumerate() {
        let at = &surf[k + 1];
        let curv = at.curv.unwrap_or_else(|| panic!("surface {} has CURV: {zmx}", k + 1));
        close(
            curv,
            if *radius == 0.0 { 0.0 } else { 1.0 / radius },
            "CURV is 1 / radius",
        );
        close(at.disz.as_deref().expect("DISZ").parse().expect("a number"), *t, "DISZ");
        close(at.diam.expect("DIAM"), *semi, "DIAM");
        assert_eq!(at.stop, k == 5, "the stop is the sixth surface only");
        match (glass, &at.glas) {
            (None, None) => {}
            (Some((nd, vd)), Some(g)) => {
                assert_eq!(g[0], "___BLANK", "a model glass: by its indices");
                assert_eq!((g[3].as_str(), g[4].as_str()), (*nd, *vd), "GLAS carries nd then vd");
            }
            other => panic!("surface {}: {other:?}", k + 1),
        }
    }
    // the image surface: flat, at the sensor's half diagonal (43.27 / 2)
    let image = &surf[12];
    assert_eq!(image.curv, Some(0.0));
    close(
        image.diam.expect("the image's DIAM"),
        21.635,
        "the sensor's half diagonal",
    );
}

// ---- 19: the optimizer ---------------------------------------------------------------------------------------------

/// The numbers of a Program's state: EFL (mm) and the RMS spot (micrometers, at best focus over the field).
fn efl_rms(workbench_text: &str) -> (f64, f64) {
    let single = design("t", &surfaces_of(workbench_text)).replace("param(4.0,", "param(3.5,");
    let st = play(&single, "t", "[]", "[]").init;
    (
        num(&st, &["solved", "readouts", "efl"]),
        num(&st, &["solved", "readouts", "rms"]),
    )
}

/// One whole optimizer run on the triplet under `priority` (the default, `spotFocalCompact`, picks nothing): the number of
/// slices and the commit. A run is seconds of a debug build's work, so each priority is run once for the tests that read it.
fn triplet_run(priority: &'static str, fresh: bool) -> (usize, Commit) {
    static RUNS: Mutex<Vec<(&'static str, usize, Commit)>> = Mutex::new(Vec::new());
    let mut runs = RUNS.lock().unwrap_or_else(|e| e.into_inner());
    if !fresh && let Some((_, n, c)) = runs.iter().find(|r| r.0 == priority) {
        return (*n, c.clone());
    }
    let mut s = opened(&triplet_workbench());
    if priority != "spotFocalCompact" {
        pick(&mut s, "Priorities", priority);
    }
    let i = button(&s, "Optimize radii");
    let slices = run_action(&mut s, i);
    let c = s.take_action_commits().pop().expect("one commit");
    assert!(s.take_action_commits().pop().is_none(), "one edit");
    runs.push((priority, slices, c.clone()));
    (slices, c)
}

/// COMPLETE 19: on the triplet the optimizer shrinks the RMS spot while the focal length stays within 0.2 percent, and
/// what it proposes is one edit of the text.
#[test]
fn the_optimizer_improves_the_triplets_spot_and_holds_its_focal_length_as_one_edit() {
    let text = triplet_workbench();
    let (efl0, rms0) = efl_rms(&text);
    let (slices, c) = triplet_run("spotFocalCompact", false);
    assert!(slices > 3, "it works in slices, with progress between them: {slices}");
    let after = applied(&text, &c);
    assert_ne!(after, text);
    // only radii moved: the text differs from the original in numbers of `radius:` alone
    let (a, b) = (surfaces_of(&text), surfaces_of(&after));
    for (x, y) in a.lines().zip(b.lines()) {
        assert_eq!(
            x.split("radius:").nth(1).map(|r| r.split_once(',').map(|p| p.1)),
            y.split("radius:").nth(1).map(|r| r.split_once(',').map(|p| p.1)),
            "only a radius changes: {x} -> {y}"
        );
    }
    let (efl1, rms1) = efl_rms(&after);
    assert!(rms1 < 0.9 * rms0, "the spot shrinks: {rms0} -> {rms1} um");
    assert!(
        (efl1 / efl0 - 1.0).abs() < 0.002,
        "the focal length holds: {efl0} -> {efl1} mm"
    );
}

/// COMPLETE 19: the edit is one undo step of the editor core that takes the text back exactly.
#[test]
fn one_undo_takes_the_optimizers_edit_back() {
    let text = triplet_workbench();
    let (_, a) = triplet_run("spotFocalCompact", false);
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut editor = Session::new();
    editor.init();
    editor.load(NAME, &units, 0.0);
    let f = editor.commit(std::slice::from_ref(&a), 0, 1.0).expect("applied");
    assert!(f.edit.is_some(), "the editor takes it");
    assert_eq!(f.undo_depth, 1, "one step");
    assert_ne!(editor.text_units(), units);
    editor.undo(2.0).expect("one undo");
    assert_eq!(editor.text_units(), units, "the text is back, exactly");
}

/// COMPLETE 19: the same input gives the same radii (the optimizer is deterministic). A second whole run is seconds of
/// a debug build's work, so this is a prerelease test.
#[test]
#[ignore = "prerelease"]
fn the_optimizer_is_deterministic() {
    let (_, a) = triplet_run("spotFocalCompact", false);
    let (_, b) = triplet_run("spotFocalCompact", true);
    assert_eq!(a, b, "a second run from the same text proposes the same edit");
}

/// COMPLETE 19: the ranking decides. With compactness first the optimizer gives a shorter lens than with the spot first.
/// A run under each priority is seconds of a debug build's work, so this is a prerelease test.
#[test]
#[ignore = "prerelease"]
fn the_ranked_priorities_decide_what_the_optimizer_trades() {
    let text = triplet_workbench();
    let track = |priority: &'static str| {
        let (_, c) = triplet_run(priority, false);
        let single = design("t", &surfaces_of(&applied(&text, &c))).replace("param(4.0,", "param(3.5,");
        let st = play(&single, "t", "[]", "[]").init;
        num(&st, &["solved", "readouts", "imgZ"])
    };
    let compact = track("compactFocalSpot");
    let spot = track("spotFocalCompact");
    assert!(
        compact < spot,
        "compactness first gives the shorter lens: {compact} against {spot} mm"
    );
}

/// Picks `member` in the menu of the Control labeled `label` of the `.controls` form.
fn pick(s: &mut SessionRun, label: &str, member: &str) {
    let shown: Vec<wb_abi::Patch> = (0..6).flat_map(|pane| s.show(pane)).collect();
    let at = shown
        .iter()
        .position(|p| matches!(p, wb_abi::Patch::TextNode { text, .. } if text == label))
        .unwrap_or_else(|| panic!("no Control labeled `{label}`"));
    let node = shown[at..]
        .iter()
        .find_map(|p| match p {
            wb_abi::Patch::Create { id, tag, .. } if tag == "select" => Some(*id),
            _ => None,
        })
        .expect("the label has a menu");
    for kind in [event::INPUT, event::CHANGE_VALUE] {
        let ev = Event {
            kind,
            value: member.into(),
            ..press(node)
        };
        s.bench_event(&ev);
    }
}

/// A lens that forms no real image has no focus to hold: the optimizer says so and writes nothing.
#[test]
fn a_diverging_lens_says_it_has_no_focus_and_writes_nothing() {
    let text = WORKBENCH.lines().fold(String::new(), |mut out, l| {
        if l.trim_start().starts_with(".surface(") {
            return out;
        }
        out.push_str(l);
        out.push('\n');
        if l.trim_start().starts_with(".objdist(") {
            out.push_str(
                "  .surface(radius: -40.0, t: 4.0, semi: 8.0, glass: \"BK7\")\n  .surface(radius: 40.0, t: 5.0, semi: 8.0)\n  \
                 .surface(radius: 0, t: 5.0, semi: 7.0, stop: true)\n  .surface(radius: 0, semi: 8.0)\n",
            );
        }
        out
    });
    let mut s = opened(&text);
    let i = button(&s, "Optimize radii");
    run_action(&mut s, i);
    s.pane_patches();
    assert!(s.take_action_commits().pop().is_none(), "nothing written");
    assert!(
        s.package_markup().contains("no focus to hold"),
        "{}",
        s.package_markup()
    );
}

/// The exports are saved (a `.csv` and a `.zmx` the page may refuse are offered again zipped).
#[test]
fn an_export_is_saved_through_the_pages_downloads() {
    let mut s = opened(WORKBENCH);
    let i = button(&s, "Export CSV");
    run_action(&mut s, i);
    let tag = s
        .take_routing()
        .into_iter()
        .find_map(|r| match r {
            Request::Download { tag, .. } => Some(tag),
            _ => None,
        })
        .expect("a download");
    assert!(s.saved(tag, save_outcome::SAVED, ""));
    s.pane_patches();
    assert!(
        s.package_markup().contains("saved design.csv"),
        "{}",
        s.package_markup()
    );
}
