//! Grotesk in Bench (examples/grotesk/), opened by the page's own core. Each test names the item of
//! `examples/gallery/grotesk/COMPLETE.md` it holds. They read what a person gets: the `.glyphs` file and what the page
//! draws. The items that need a person's eyes (whether each letter is its letter) are held by screenshots.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use bench_check::MemorySources;
use wb_core::actions::{Gives, Step};
use wb_core::live::Live;
use wb_core::package_tests::PackageTests;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/grotesk")
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The `.bench` files at the package's root: its modules.
fn modules() -> Vec<(String, String)> {
    let dir = root().join("packages/grotesk");
    let mut files = Vec::new();
    for e in std::fs::read_dir(&dir).expect("the package folder") {
        let path = e.expect("an entry").path();
        if path.extension().is_some_and(|x| x == "bench") {
            let name = path.file_name().expect("a name").to_string_lossy().into_owned();
            files.push((name, read(&path)));
        }
    }
    files
}

fn entry() -> String {
    read(&root().join("grotesk.bench"))
}

fn open(text: &str) -> Live {
    let files = modules();
    let list: Vec<(&str, &str)> = files.iter().map(|(n, t)| (n.as_str(), t.as_str())).collect();
    let sources = MemorySources::new().with_package_files("grotesk", &list);
    Live::open_in("grotesk.bench", text, sources)
        .unwrap_or_else(|e| panic!("the Program does not open: {e}"))
        .expect("a Program with views")
}

/// The entry with one step rewritten; the step must be there.
fn with(text: &str, old: &str, new: &str) -> String {
    assert!(text.contains(old), "the Program writes {old}");
    text.replacen(old, new, 1)
}

/// The `.glyphs` file the export action gives.
fn export(text: &str) -> String {
    let (step, _) = open(text).action_slice("glyphs", None).expect("the action runs");
    let Step::Finished(Gives::Text { name, text, .. }) = step else {
        panic!("a text file: {step:?}")
    };
    assert_eq!(name, "regular.glyphs");
    text
}

/// Each glyph's block of a `.glyphs` file, by name.
fn glyphs(file: &str) -> BTreeMap<String, String> {
    let body = file.split("glyphs = (\n").nth(1).expect("a glyph list");
    let body = body.split("kerning = {").next().expect("before the kerning");
    body.split("glyphname = ")
        .skip(1)
        .map(|block| {
            let (name, rest) = block.split_once(";\n").expect("a name line");
            (name.trim_matches('"').to_owned(), rest.to_owned())
        })
        .collect()
}

fn changed(a: &BTreeMap<String, String>, b: &BTreeMap<String, String>) -> Vec<String> {
    assert_eq!(a.len(), b.len());
    a.iter()
        .filter(|(name, block)| b.get(*name) != Some(*block))
        .map(|(name, _)| name.clone())
        .collect()
}

fn width_of(block: &str) -> f64 {
    let after = block.split("width = ").nth(1).expect("a width");
    after.split(';').next().and_then(|n| n.parse().ok()).expect("a number")
}

#[test]
fn it_opens_with_no_findings() {
    let live = open(&entry());
    assert!(live.findings().is_empty(), "{:?}", live.findings());
    assert!(live.stopped().is_none(), "{:?}", live.stopped());
}

#[test]
fn the_face_has_every_letter_digit_and_mark_and_exports_them() {
    // COMPLETE 1 to 4 and 23
    let file = export(&entry());
    let all = glyphs(&file);
    for c in ('a'..='z').chain('A'..='Z') {
        assert!(all.contains_key(&c.to_string()), "{c}");
    }
    for name in [
        "zero",
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "space",
        "period",
        "comma",
        "hyphen",
        "colon",
        "exclam",
        "quotesingle",
        ".notdef",
        "pipe",
        "underscore",
    ] {
        assert!(all.contains_key(name), "{name}");
    }
    assert_eq!(all.len(), 72, "70 glyphs of the face and the Program's two");
    assert!(file.contains("unicode = 0041;"));
    assert!(file.contains("unitsPerEm = 1000;"));
}

#[test]
fn a_height_is_one_number_every_glyph_reads() {
    // COMPLETE 6
    let before = glyphs(&export(&entry()));
    let after = glyphs(&export(&with(&entry(), ".xHeight(500.0)", ".xHeight(560.0)")));
    let moved = changed(&before, &after);
    for name in ["a", "e", "n", "o", "r", "s", "u"] {
        assert!(
            moved.iter().any(|m| m == name),
            "{name} follows the x-height: {moved:?}"
        );
    }
    for name in ["H", "I", "zero"] {
        assert!(!moved.iter().any(|m| m == name), "{name} does not read it");
    }
}

#[test]
fn width_narrows_the_letters_without_thickening_a_stem() {
    // COMPLETE 7 and 10
    let before = glyphs(&export(&entry()));
    let after = glyphs(&export(&with(&entry(), ".width(1.0)", ".width(1.3)")));
    assert_eq!(width_of(&before["l"]), width_of(&after["l"]), "a stem alone");
    assert!(width_of(&after["n"]) > width_of(&before["n"]) + 50.0);
    let heavy = glyphs(&export(&with(&entry(), ".stem(84.0)", ".stem(120.0)")));
    assert_eq!(width_of(&heavy["l"]) - width_of(&before["l"]), 36.0);
}

#[test]
fn the_storeys_change_a_and_g_and_nothing_else() {
    // COMPLETE 5
    let before = glyphs(&export(&entry()));
    let a = glyphs(&export(&with(&entry(), ".aStorey(.double)", ".aStorey(.single)")));
    assert_eq!(changed(&before, &a), ["a"]);
    let g = glyphs(&export(&with(&entry(), ".gStorey(.single)", ".gStorey(.double)")));
    assert_eq!(changed(&before, &g), ["g"]);
}

#[test]
fn kerning_is_at_least_twenty_pairs_and_goes_into_the_file() {
    // COMPLETE 15 and 23
    assert!(entry().matches(".kern(pair:").count() >= 20);
    let file = export(&entry());
    let kerning = file.split("kerning = {").nth(1).expect("a kerning block");
    assert!(kerning.contains("\nA = {\nV = -70;"), "{kerning}");
}

#[test]
fn a_character_the_face_lacks_is_said_on_the_page() {
    // COMPLETE 22
    let mut live = open(&with(&entry(), "\"Hamburgefonstiv\"", "\"AV?é\""));
    let drawn = format!("{:?}", live.show(0));
    assert!(drawn.contains("Not in this face, drawn as red boxes: ? é"), "{drawn}");
    assert!(live.stopped().is_none());
    let mut clean = open(&entry());
    assert!(!format!("{:?}", clean.show(0)).contains("Not in this face"));
}

#[test]
fn the_extremes_still_draw() {
    // COMPLETE 25
    let mut text = entry();
    for (old, new) in [
        (".stem(84.0)", ".stem(200.0)"),
        (".contrast(0.12)", ".contrast(0.7)"),
        (".width(1.0)", ".width(0.6)"),
        (".slant(0.0)", ".slant(20.0)"),
        (".serif(0.0)", ".serif(1.0)"),
        ("\"Hamburgefonstiv\"", "\"\""),
    ] {
        text = with(&text, old, new);
    }
    let file = export(&text);
    assert_eq!(glyphs(&file).len(), 72);
    assert!(
        !file.contains("nan") && !file.contains("inf "),
        "every coordinate is a number"
    );
    assert!(open(&text).stopped().is_none());
}

#[test]
fn every_preset_checks_and_every_mistake_is_refused_with_its_code() {
    // COMPLETE 21 and 24
    let dir = root().join("packages/grotesk");
    let mut files = vec![("wb-package.json".to_owned(), read(&dir.join("wb-package.json")))];
    files.extend(modules());
    for folder in ["examples", "refusals"] {
        for e in std::fs::read_dir(dir.join(folder)).expect("a folder") {
            let path = e.expect("an entry").path();
            let name = path.file_name().expect("a name").to_string_lossy().into_owned();
            files.push((format!("{folder}/{name}"), read(&path)));
        }
    }
    let mut tests = PackageTests::plan("grotesk", &files).expect("examples and refusals");
    let mut steps = 0;
    while tests.pending() {
        tests.step();
        steps += 1;
        assert!(steps < 100, "a case per step ends");
    }
    assert_eq!(tests.presets().len(), 10);
    assert!(tests.failures().is_empty(), "{:?}", tests.failures());
}

/// One node of a `.glyphs` path, with the slant taken back out (x less y times the slope), so the upright drawing is
/// what is judged.
#[derive(Clone, Copy, Debug)]
struct Node {
    x: f64,
    y: f64,
    on: bool,
    curve: bool,
    smooth: bool,
}

fn paths(block: &str, slope: f64) -> Vec<Vec<Node>> {
    block
        .split("nodes = (\n")
        .skip(1)
        .map(|part| {
            let body = part.split(");").next().expect("a node list");
            body.lines()
                .filter_map(|line| {
                    let line = line.trim().trim_end_matches(',').trim_matches('"');
                    let mut words = line.split_whitespace();
                    let x: f64 = words.next()?.parse().ok()?;
                    let y: f64 = words.next()?.parse().ok()?;
                    let kind = words.next()?;
                    Some(Node {
                        x: x - y * slope,
                        y,
                        on: kind != "OFFCURVE",
                        curve: kind == "CURVE",
                        smooth: words.next() == Some("SMOOTH"),
                    })
                })
                .collect()
        })
        .collect()
}

type P = (f64, f64);

/// The segment ending on each on-curve node, in order, with the indexes of its start and end nodes: two points for
/// a line, four for a cubic.
fn segments(path: &[Node]) -> Vec<(usize, usize, Vec<P>)> {
    let n = path.len();
    let at = |k: usize| (path[k].x, path[k].y);
    let mut out = Vec::new();
    for (i, p) in path.iter().enumerate() {
        if !p.on {
            continue;
        }
        let mut j = (i + n - 1) % n;
        while !path[j].on {
            j = (j + n - 1) % n;
        }
        if p.curve {
            out.push((
                j,
                i,
                vec![at((i + n - 3) % n), at((i + n - 2) % n), at((i + n - 1) % n), at(i)],
            ));
        } else {
            out.push((j, i, vec![at(j), at(i)]));
        }
    }
    out
}

fn cubic(s: &[P], t: f64) -> P {
    let u = 1.0 - t;
    let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
    ((0..4).map(|k| w[k] * s[k].0).sum(), (0..4).map(|k| w[k] * s[k].1).sum())
}

/// The faces every glyph is walked across: the Program as written, and its numbers at their extremes.
fn faces() -> Vec<(&'static str, String, f64)> {
    let base = entry();
    let change = |pairs: &[(&str, &str)]| {
        let mut text = base.clone();
        for (old, new) in pairs {
            text = with(&text, old, new);
        }
        text
    };
    vec![
        ("regular", base.clone(), 0.0),
        ("light", change(&[(".stem(84.0)", ".stem(24.0)")]), 0.0),
        (
            "black",
            change(&[(".stem(84.0)", ".stem(190.0)"), (".contrast(0.12)", ".contrast(0.3)")]),
            0.0,
        ),
        (
            "heaviest and narrowest",
            change(&[
                (".stem(84.0)", ".stem(200.0)"),
                (".width(1.0)", ".width(0.6)"),
                (".contrast(0.12)", ".contrast(0.7)"),
            ]),
            0.0,
        ),
        ("condensed", change(&[(".width(1.0)", ".width(0.6)")]), 0.0),
        ("wide", change(&[(".width(1.0)", ".width(1.7)")]), 0.0),
        (
            "high contrast",
            change(&[(".stem(84.0)", ".stem(130.0)"), (".contrast(0.12)", ".contrast(0.7)")]),
            0.0,
        ),
        ("no contrast", change(&[(".contrast(0.12)", ".contrast(0.0)")]), 0.0),
        (
            "slab",
            change(&[(".serif(0.0)", ".serif(1.0)"), (".stem(84.0)", ".stem(150.0)")]),
            0.0,
        ),
        ("squircle", change(&[(".roundness(0.7)", ".roundness(0.0)")]), 0.0),
        ("circle", change(&[(".roundness(0.7)", ".roundness(1.0)")]), 0.0),
        ("no overshoot", change(&[(".overshoot(12.0)", ".overshoot(0.0)")]), 0.0),
        (
            "traps and joins",
            change(&[
                (".inkTrap(0.0)", ".inkTrap(0.5)"),
                (".joinContrast(0.25)", ".joinContrast(0.6)"),
            ]),
            0.0,
        ),
        (
            "whole joins",
            change(&[(".joinContrast(0.25)", ".joinContrast(0.0)")]),
            0.0,
        ),
        (
            "other storeys and legs",
            change(&[
                (".aStorey(.double)", ".aStorey(.single)"),
                (".gStorey(.single)", ".gStorey(.double)"),
                (".kLeg(.arm)", ".kLeg(.stem)"),
                (".rLeg(.diagonal)", ".rLeg(.curved)"),
            ]),
            0.0,
        ),
        ("stem R", change(&[(".rLeg(.diagonal)", ".rLeg(.stem)")]), 0.0),
        (
            "oblique",
            change(&[(".slant(0.0)", ".slant(20.0)"), (".inkTrap(0.0)", ".inkTrap(0.3)")]),
            20.0f64.to_radians().tan(),
        ),
        (
            "tall x-height, short descender",
            change(&[
                (".xHeight(500.0)", ".xHeight(640.0)"),
                (".descender(-200.0)", ".descender(-60.0)"),
            ]),
            0.0,
        ),
    ]
}

/// Every glyph of every face in `faces()`, as (face, glyph, paths with the slant taken out).
fn every_glyph() -> Vec<(&'static str, String, Vec<Vec<Node>>)> {
    let mut out = Vec::new();
    for (face, text, slope) in faces() {
        for (name, block) in glyphs(&export(&text)) {
            out.push((face, name.clone(), paths(&block, slope)));
        }
    }
    out
}

/// Glyphs whose curves may pass an extreme between their points, each with why. None needs it: the S's spine runs
/// from one bowl's upright extreme to the other's as a single cubic with no extreme of its own, and every other
/// curve is a quarter between extremes or a piece of one.
const EXTREME_EXCEPTIONS: &[(&str, &str)] = &[];

#[test]
fn every_extreme_is_a_point_with_level_or_upright_handles() {
    // COMPLETE 26: a curve's extremes are its own points, so no curve passes the box of its two ends, and a handle
    // that is nearly level or upright is exactly so. On the oblique the slant is taken out first: there an upright
    // handle must lie along the slant and a level one stay level, which is the same rule.
    let mut found = Vec::new();
    for (face, name, contours) in every_glyph() {
        if EXTREME_EXCEPTIONS.iter().any(|(g, _)| *g == name) {
            continue;
        }
        for path in &contours {
            for (start, end, s) in segments(path) {
                if s.len() != 4 {
                    continue;
                }
                let (lo_x, hi_x) = (s[0].0.min(s[3].0), s[0].0.max(s[3].0));
                let (lo_y, hi_y) = (s[0].1.min(s[3].1), s[0].1.max(s[3].1));
                let mut bulge: f64 = 0.0;
                for k in 1..64 {
                    let (x, y) = cubic(&s, f64::from(k) / 64.0);
                    bulge = bulge.max(x - hi_x).max(lo_x - x).max(y - hi_y).max(lo_y - y);
                }
                if bulge > 0.3 {
                    found.push(format!(
                        "{face} {name}: a curve passes an extreme by {bulge:.1} between {:?} and {:?}",
                        s[0], s[3]
                    ));
                }
                // A terminal or a join a hair from an extreme is a corner, and the bulge above already shows no
                // extreme is missing there; at a smooth point, a nearly level or upright tangent is a misplaced
                // extreme.
                for (node, a, b) in [(start, s[0], s[1]), (end, s[3], s[2])] {
                    if !path[node].smooth {
                        continue;
                    }
                    let (dx, dy) = ((b.0 - a.0).abs(), (b.1 - a.1).abs());
                    let near = dx.min(dy);
                    if dx.max(dy) > 2.0 && near > 0.15 && near < dx.max(dy) * 3.0f64.to_radians().tan() {
                        found.push(format!(
                            "{face} {name}: a handle {near:.2} off level or upright at {a:?}"
                        ));
                    }
                }
            }
        }
    }
    assert!(found.is_empty(), "{} found:\n{}", found.len(), found.join("\n"));
}

/// The directions a segment leaves its start and arrives at its end, from its first and last distinct points.
fn ends(s: &[P]) -> Option<(P, P)> {
    let last = s[s.len() - 1];
    let next = s.iter().skip(1).find(|p| (p.0 - s[0].0).hypot(p.1 - s[0].1) > 0.5)?;
    let before = s[..s.len() - 1]
        .iter()
        .rev()
        .find(|p| (p.0 - last.0).hypot(p.1 - last.1) > 0.5)?;
    let unit = |a: P, b: P| {
        let l = (b.0 - a.0).hypot(b.1 - a.1);
        ((b.0 - a.0) / l, (b.1 - a.1) / l)
    };
    Some((unit(s[0], *next), unit(*before, last)))
}

/// The ink trap's depth in each face of `faces()`, from its numbers: a notch's walls are no longer than this and
/// half again.
fn trap_depth(text: &str) -> f64 {
    let number = |name: &str| -> f64 {
        let after = text.split(&format!(".{name}(")).nth(1).expect("the number");
        after.split(')').next().and_then(|n| n.parse().ok()).expect("a number")
    };
    number("inkTrap") * number("stem")
}

#[test]
fn where_two_segments_meet_they_are_smooth_or_a_clear_corner() {
    // COMPLETE 27: where a curve meets another segment, the point is smooth (the two share a tangent, and the file
    // says SMOOTH) or a corner of at least 20 degrees: a break of a few degrees is a kink a person sees as a lump and
    // an interpolation amplifies. Where two straight lines meet, any corner is drawn on purpose, but one of under 3
    // degrees is a point that does nothing.
    //
    // The one exception, by design: the walls of an ink trap. A trap cut into a crotch of angle a deepens the crotch
    // past its point, so each wall leaves the stroke's edge at under a/2, which in a sharp crotch is under 20
    // degrees. Those corners are deliberate; they are known by their wall, a line no longer than 1.6 trap depths
    // running to the notch's sharp tip.
    let mut found = Vec::new();
    for (face, text, slope) in faces() {
        let depth = trap_depth(&text);
        for (name, block) in glyphs(&export(&text)) {
            let contours = paths(&block, slope);
            check_joins(face, &name, &contours, depth, &mut found);
        }
    }
    assert!(found.is_empty(), "{} found:\n{}", found.len(), found.join("\n"));
}

fn turn_at(arrive: P, leave: P) -> f64 {
    (arrive.0 * leave.1 - arrive.1 * leave.0)
        .atan2(arrive.0 * leave.0 + arrive.1 * leave.1)
        .abs()
        .to_degrees()
}

/// Whether a segment is an ink trap's wall: a short line whose far end is a sharp tip.
fn trap_wall(s: &[P], tip: P, depth: f64, sharp: bool) -> bool {
    s.len() == 2
        && depth > 0.0
        && (s[1].0 - s[0].0).hypot(s[1].1 - s[0].1) < depth * 1.6
        && sharp
        && (tip == s[0] || tip == s[1])
}

fn check_joins(face: &str, name: &str, contours: &[Vec<Node>], depth: f64, found: &mut Vec<String>) {
    {
        for path in contours {
            let segs = segments(path);
            let count = segs.len();
            let turns: Vec<f64> = (0..count)
                .map(|k| {
                    let into = &segs[k].2;
                    let out = &segs[(k + 1) % count].2;
                    match (ends(into), ends(out)) {
                        (Some((_, a)), Some((l, _))) => turn_at(a, l),
                        _ => 0.0,
                    }
                })
                .collect();
            for k in 0..count {
                let (_, at, into) = &segs[k];
                let (_, _, out) = &segs[(k + 1) % count];
                if ends(into).is_none() || ends(out).is_none() {
                    continue;
                }
                let turn = turns[k];
                let node = path[*at];
                let before = &segs[(k + count - 1) % count];
                let after = &segs[(k + 1) % count];
                let wall_in =
                    trap_wall(into, into[0], depth, turns[(k + count - 1) % count] > 90.0) && before.1 == segs[k].0;
                let wall_out =
                    trap_wall(out, out[out.len() - 1], depth, turns[(k + 1) % count] > 90.0) && after.0 == *at;
                let lines = into.len() == 2 && out.len() == 2;
                // The file holds tenths, so a short segment's direction is only good to about 0.1 over its length.
                let shortest = [into, out]
                    .iter()
                    .map(|s| (s[1].0 - s[0].0).hypot(s[1].1 - s[0].1))
                    .fold(f64::MAX, f64::min);
                if node.smooth && turn > 0.5 + (0.15 / shortest.max(0.15)).atan().to_degrees() {
                    found.push(format!(
                        "{face} {name}: a SMOOTH point turns {turn:.2} degrees at ({:.1}, {:.1})",
                        node.x, node.y
                    ));
                }
                let limit = if lines { 3.0 } else { 20.0 };
                if !node.smooth && turn > 0.5 && turn < limit && !wall_in && !wall_out {
                    found.push(format!(
                        "{face} {name}: a kink of {turn:.2} degrees at ({:.1}, {:.1})",
                        node.x, node.y
                    ));
                }
            }
        }
    }
}

#[test]
fn an_ink_trap_notches_sharp_inside_corners_and_nothing_else() {
    // COMPLETE 28
    let before = glyphs(&export(&entry()));
    let after = glyphs(&export(&with(&entry(), ".inkTrap(0.0)", ".inkTrap(0.3)")));
    let moved = changed(&before, &after);
    for name in ["v", "k", "n", "b", "A", "V", "K", "M", "N", "Z", "four"] {
        assert!(
            moved.iter().any(|m| m == name),
            "{name} has a sharp inside corner: {moved:?}"
        );
    }
    for name in ["o", "l", "i", "O", "H", "I", "L", "zero", "period"] {
        assert!(!moved.iter().any(|m| m == name), "{name} has none");
    }
    let lines = |file: &BTreeMap<String, String>| file["v"].matches("LINE").count();
    assert_eq!(
        lines(&after),
        lines(&before) + 2,
        "v's one crotch becomes a notch of three points"
    );
}

#[test]
fn join_contrast_thins_the_strokes_that_join_a_stem() {
    // COMPLETE 29
    let before = glyphs(&export(&entry()));
    let after = glyphs(&export(&with(&entry(), ".joinContrast(0.25)", ".joinContrast(0.55)")));
    let moved = changed(&before, &after);
    for name in ["b", "d", "p", "q", "n", "h", "m", "u", "r", "a", "g"] {
        assert!(moved.iter().any(|m| m == name), "{name} joins a stem: {moved:?}");
    }
    for name in ["o", "l", "v", "O", "H", "D", "A", "zero"] {
        assert!(!moved.iter().any(|m| m == name), "{name} has no curved join");
    }
}

#[test]
fn the_leg_choices_change_k_and_r_and_nothing_else() {
    // COMPLETE 30
    let before = glyphs(&export(&entry()));
    let k = glyphs(&export(&with(&entry(), ".kLeg(.arm)", ".kLeg(.stem)")));
    assert_eq!(changed(&before, &k), ["K", "k"]);
    let curved = glyphs(&export(&with(&entry(), ".rLeg(.diagonal)", ".rLeg(.curved)")));
    let stem = glyphs(&export(&with(&entry(), ".rLeg(.diagonal)", ".rLeg(.stem)")));
    assert_eq!(changed(&before, &curved), ["R"]);
    assert_eq!(changed(&before, &stem), ["R"]);
    assert_ne!(curved["R"], stem["R"], "three legs, three Rs");
}
