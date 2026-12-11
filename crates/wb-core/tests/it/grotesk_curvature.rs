//! Grotesk's curvature geometry (`packages/grotesk/curvature.bench`) against shapes with known answers: a circle bends
//! the same everywhere, a line not at all, and two arcs of different radius jump where they meet. A probe module beside
//! the package's own runs the cases and prints them. The last tests read what the page draws in the Close up.

use std::path::{Path, PathBuf};

use bench_check::MemorySources;
use wb_core::live::Live;

const PROBE: &str = r#"bench 1

use "geometry.bench" { Pt, Seg, path, lineTo, closed, rect }
use "curvature.bench" { Segment, segments, curvatureAt, joins, seams, teeth, band }
use view { Node, View, el, text }

export builder Probe {}

record Said { out: String }

/// An elliptic arc about (cx, cy) from angle `a0` to `a1` (radians); `h` 0.5523 is a circle.
fn arcTo(p: [Pt], cx: f64, cy: f64, rx: f64, ry: f64, a0: f64, a1: f64, h: f64) -> [Pt] {
  var out = p
  let pieces = max(1, int(ceil(abs(a1 - a0) / (pi / 2.0) - 0.000000001)))
  let step = (a1 - a0) / f64(pieces)
  let k = (4.0 / 3.0) * tan(step / 4.0) * (h / 0.5523)
  for i in 0 ..< pieces {
    let t0 = a0 + f64(i) * step
    let t1 = t0 + step
    let x1 = cx + rx * cos(t1)
    let y1 = cy + ry * sin(t1)
    out.push(Pt(x: cx + rx * cos(t0) - k * rx * sin(t0), y: cy + ry * sin(t0) + k * ry * cos(t0), s: .off))
    out.push(Pt(x: x1 + k * rx * sin(t1), y: y1 - k * ry * cos(t1), s: .off))
    out.push(Pt(x: x1, y: y1, s: .curve))
  }
  return out
}

fn circle(r: f64, a0: f64, a1: f64) -> [Pt] {
  return closed(arcTo(path(r * cos(a0), r * sin(a0)), 0.0, 0.0, r, r, a0, a1, 0.5523))
}

/// The least and greatest curvature over every segment of a contour.
fn spread(name: String, c: [Pt]) -> String {
  var lo = 1000000.0
  var hi = -1000000.0
  for s in segments(c) {
    for i in 0 ..< 21 {
      let k = curvatureAt(s, f64(i) / 20.0)
      lo = min(lo, k)
      hi = max(hi, k)
    }
  }
  return "{name}.segments={segments(c).count};{name}.lo={lo * 1000.0:.4};{name}.hi={hi * 1000.0:.4};"
}

fn joined(name: String, c: [Pt]) -> String {
  var out = ""
  for j in joins(c) {
    let before = j.before * 1000.0
    let after = j.after * 1000.0
    out += "{name}.join={j.at.x:.0},{j.at.y:.0},{j.kind},{before:.2},{after:.2};"
  }
  return out
}

/// The least and greatest distance of the comb's tips from the origin, and of its bases.
fn reach(name: String, c: [Pt], scale: f64, cap: f64) -> String {
  var lo = 1000000.0
  var hi = 0.0
  var off = 0.0
  for s in segments(c) {
    for t in teeth(s, 12, scale, cap) {
      let d = length(t.tip)
      lo = min(lo, d)
      hi = max(hi, d)
      off = max(off, length(t.tip - t.base))
    }
  }
  return "{name}.near={lo:.2};{name}.far={hi:.2};{name}.long={off:.2};"
}

/// Where two contours abut: each seam's place, whether it steps, and the curvature on each side.
fn seamed(name: String, cs: [[Pt]]) -> String {
  var out = "{name}.seams={seams(cs).count};"
  for j in seams(cs) {
    let a = abs(j.before) * 1000.0
    let b = abs(j.after) * 1000.0
    out += "{name}.seam={j.at.x:.0},{j.at.y:.0},{j.kind},{min(a, b):.2},{max(a, b):.2};"
  }
  return out
}

fn report() -> String {
  // a quarter disk whose arc leaves (100, 0) upward, and rectangles under and beside that point
  let disk = closed(lineTo(arcTo(path(100.0, 0.0), 0.0, 0.0, 100.0, 100.0, 0.0, pi / 2.0, 0.5523), 0.0, 0.0))
  let under = rect(60.0, -100.0, 100.0, 0.0)
  let over = rect(60.0, 0.0, 100.0, 100.0)
  let short = rect(60.0, -100.0, 97.0, 0.0)
  let round = circle(100.0, 0.0, 2.0 * pi)
  let hole = circle(100.0, 0.0, -2.0 * pi)
  let box = rect(0.0, 0.0, 100.0, 50.0)
  var two = arcTo(path(0.0, -100.0), 0.0, 0.0, 100.0, 100.0, -pi / 2.0, 0.0, 0.5523)
  two = closed(arcTo(two, -100.0, 0.0, 200.0, 200.0, 0.0, pi / 2.0, 0.5523))
  var stadium = lineTo(path(0.0, -100.0), 200.0, -100.0)
  stadium = arcTo(stadium, 200.0, 0.0, 100.0, 100.0, -pi / 2.0, pi / 2.0, 0.5523)
  stadium = closed(arcTo(lineTo(stadium, 0.0, 100.0), 0.0, 0.0, 100.0, 100.0, pi / 2.0, 1.5 * pi, 0.5523))
  // a straight edge split in two, and an edge that turns by ten degrees
  let flat = closed(lineTo(lineTo(lineTo(path(0.0, 0.0), 100.0, 0.0), 200.0, 0.0), 100.0, 90.0))
  let bent = closed(lineTo(lineTo(lineTo(path(0.0, 0.0), 100.0, 0.0), 200.0, 17.633), 100.0, 90.0))
  let tight = circle(5.0, 0.0, 2.0 * pi)
  return (
    spread("circle", round) + joined("circle", round) + spread("hole", hole) + spread("box", box) + joined("box", box)
      + joined("two", two) + joined("stadium", stadium) + joined("flat", flat) + joined("bent", bent)
      + reach("circle", round, 2000.0, 200.0) + reach("hole", hole, 2000.0, 200.0) + reach("box", box, 2000.0, 200.0)
      + reach("tight", tight, 2000.0, 150.0)
      + seamed("under", [disk, under]) + seamed("over", [disk, over]) + seamed("short", [disk, short])
      + seamed("alone", [disk])
      + "bands={band(0.0)},{band(0.001)},{band(-0.004)},{band(0.008)},{band(0.015)},{band(0.1)};"
  )
}

pub language Probe {
  fn init(p: Probe) -> Said {
    return Said(out: report())
  }
}

pub ui Probe {
  fn said(st: Said, p: Probe, v: View) -> Node {
    return el(.div, .(), [text(st.out)])
  }
}
"#;

fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/grotesk/packages/grotesk")
}

/// What the probe prints, one `key=value` entry per list item.
fn report() -> Vec<(String, String)> {
    let mut files: Vec<(String, String)> = ["geometry.bench", "curves.bench", "curvature.bench"]
        .iter()
        .map(|n| {
            let path = dir().join(n);
            let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            ((*n).to_owned(), text)
        })
        .collect();
    files.push(("probe.bench".to_owned(), PROBE.to_owned()));
    let list: Vec<(&str, &str)> = files.iter().map(|(n, t)| (n.as_str(), t.as_str())).collect();
    let sources = MemorySources::new().with_package_files("grotesk", &list);
    let entry = "bench 1\n\nuse grotesk { Probe }\n\npub let probe = Probe()\n";
    let mut live = Live::open_in("probe.bench", entry, sources)
        .unwrap_or_else(|e| panic!("the probe does not open: {e}"))
        .expect("a Program with views");
    assert!(live.findings().is_empty(), "{:?}", live.findings());
    let drawn = format!("{:?}", live.show(0));
    assert!(live.stopped().is_none(), "{:?}", live.stopped());
    let start = drawn.find("circle.segments=").expect("the report is drawn");
    let said = &drawn[start..];
    let said = &said[..said.find('"').expect("the end of the text")];
    said.split(';')
        .filter_map(|e| e.split_once('='))
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect()
}

fn all<'a>(r: &'a [(String, String)], key: &str) -> Vec<&'a str> {
    r.iter().filter(|(k, _)| k == key).map(|(_, v)| v.as_str()).collect()
}

fn number(r: &[(String, String)], key: &str) -> f64 {
    let found = all(r, key);
    assert_eq!(found.len(), 1, "{key}");
    found[0].parse().unwrap_or_else(|_| panic!("{key}={}", found[0]))
}

/// A join as printed: its place, its kind and the curvature before and after, times 1000.
fn join_at(r: &[(String, String)], name: &str, x: i32, y: i32) -> (String, f64, f64) {
    let place = format!("{x},{y},");
    let found = all(r, &format!("{name}.join"));
    let one = found
        .iter()
        .find_map(|v| v.strip_prefix(&place))
        .unwrap_or_else(|| panic!("a join of {name} at {x},{y}: {found:?}"));
    let part: Vec<&str> = one.split(',').collect();
    (
        part[0].trim_start_matches('.').to_owned(),
        part[1].parse().expect("a curvature"),
        part[2].parse().expect("a curvature"),
    )
}

fn kinds<'a>(r: &'a [(String, String)], name: &str) -> Vec<&'a str> {
    all(r, &format!("{name}.join"))
        .iter()
        .map(|v| v.split(',').nth(2).expect("a kind").trim_start_matches('.'))
        .collect()
}

#[test]
fn curvature_matches_shapes_with_known_answers() {
    let r = report();

    // a circle of radius 100 bends by 1/100 everywhere, to the 2.5% a cubic quarter is off by
    assert_eq!(number(&r, "circle.segments"), 4.0);
    assert!((number(&r, "circle.lo") - 10.0).abs() < 0.3, "{r:?}");
    assert!((number(&r, "circle.hi") - 10.0).abs() < 0.3, "{r:?}");
    assert_eq!(kinds(&r, "circle"), ["smooth"; 4]);
    // the other way round it bends the other way
    assert!((number(&r, "hole.lo") + 10.0).abs() < 0.3, "{r:?}");
    assert!((number(&r, "hole.hi") + 10.0).abs() < 0.3, "{r:?}");

    // a straight line has none
    assert_eq!(number(&r, "box.segments"), 4.0);
    assert_eq!(number(&r, "box.lo"), 0.0);
    assert_eq!(number(&r, "box.hi"), 0.0);
    assert_eq!(kinds(&r, "box"), ["corner"; 4]);
}

#[test]
fn a_join_says_where_curvature_or_tangent_jumps() {
    let r = report();

    // radius 100 into radius 200 along one tangent: the curvature halves at the join
    let (kind, before, after) = join_at(&r, "two", 100, 0);
    assert_eq!(kind, "jump");
    assert!((before - 10.0).abs() < 0.3, "{before}");
    assert!((after - 5.0).abs() < 0.2, "{after}");

    // a line into an arc is smooth to the eye and a jump to the comb
    let (kind, before, after) = join_at(&r, "stadium", 200, -100);
    assert_eq!(kind, "jump");
    assert_eq!(before, 0.0);
    assert!((after - 10.0).abs() < 0.3, "{after}");

    assert_eq!(join_at(&r, "flat", 100, 0).0, "smooth");
    assert_eq!(join_at(&r, "bent", 100, 0).0, "kink");
    assert_eq!(join_at(&r, "bent", 200, 18).0, "corner");
}

#[test]
fn the_comb_stands_off_the_outside_of_each_curve() {
    let r = report();

    // teeth of length 2000/100 = 20 reach from radius 100 to 120, whichever way the circle runs
    for name in ["circle", "hole"] {
        assert!(
            (number(&r, &format!("{name}.near")) - 120.0).abs() < 1.0,
            "{name} {r:?}"
        );
        assert!((number(&r, &format!("{name}.far")) - 120.0).abs() < 1.0, "{name} {r:?}");
    }
    // a straight edge has teeth of no length
    assert_eq!(number(&r, "box.long"), 0.0);
    // a very tight curve is held to the longest tooth
    assert_eq!(number(&r, "tight.long"), 150.0);
    assert_eq!(all(&r, "bands"), ["0,0,1,2,3,4"]);
}

#[test]
fn a_curve_that_runs_straight_into_another_contour_is_a_seam() {
    let r = report();

    // the arc leaves the top of a straight edge going the same way: the outline passes from none to 1/100 there
    assert_eq!(number(&r, "under.seams"), 1.0);
    let seam = all(&r, "under.seam")[0];
    assert!(seam.replace(".jump", "jump").starts_with("100,0,jump,0.00,"), "{seam}");
    // an edge that overlaps the curve's way, one that stops short and a contour alone are no seam
    assert_eq!(number(&r, "over.seams"), 0.0);
    assert_eq!(number(&r, "short.seams"), 0.0);
    assert_eq!(number(&r, "alone.seams"), 0.0);
}

/// The comb's outer edge, which nothing else on the page is painted with.
const EDGE: &str = "rgba(64,51,89,0.8)";

/// What the page draws for the Regular with its `.look(…)` step rewritten.
fn page(look: &str) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/grotesk");
    let mut files = Vec::new();
    for e in std::fs::read_dir(dir()).expect("the package folder") {
        let path = e.expect("an entry").path();
        if path.extension().is_some_and(|x| x == "bench") {
            let name = path.file_name().expect("a name").to_string_lossy().into_owned();
            files.push((name, std::fs::read_to_string(&path).expect("a module")));
        }
    }
    let list: Vec<(&str, &str)> = files.iter().map(|(n, t)| (n.as_str(), t.as_str())).collect();
    let sources = MemorySources::new().with_package_files("grotesk", &list);
    let entry = std::fs::read_to_string(root.join("grotesk.bench")).expect("the Program");
    assert!(entry.contains(".look(chars: \"Rag\")"), "the Program writes a look");
    let entry = entry.replace(".look(chars: \"Rag\")", look);
    let mut live = Live::open_in("grotesk.bench", &entry, sources)
        .unwrap_or_else(|e| panic!("the Program does not open: {e}"))
        .expect("a Program with views");
    assert!(live.findings().is_empty(), "{:?}", live.findings());
    let drawn = format!("{:?}", live.show(0));
    assert!(live.stopped().is_none(), "{look}: {:?}", live.stopped());
    drawn
}

#[test]
fn the_comb_is_drawn_only_when_it_is_on() {
    // COMPLETE 32
    let off = page(".look(chars: \"nu\")");
    assert!(
        !off.contains(EDGE) && !off.contains("curvature jumps"),
        "no comb and no ring"
    );
    let on = page(".look(chars: \"nu\", comb: true)");
    assert!(on.contains(EDGE), "a comb");
}

#[test]
fn an_arch_that_runs_into_its_stem_is_ringed_and_a_straight_letter_is_not() {
    // COMPLETE 33
    let arch = page(".look(chars: \"n\", comb: true)");
    assert!(arch.contains("curvature jumps: radius ") || arch.contains("curvature jumps: straight to radius "));
    let straight = page(".look(chars: \"l\", comb: true)");
    assert!(!straight.contains("curvature jumps"), "a stem has nothing to jump");
}

#[test]
fn zoom_says_how_far_in_it_is() {
    // COMPLETE 31
    assert!(page(".look(chars: \"a\")").contains("x1.0"));
    assert!(page(".look(chars: \"a\", zoom: 4.0, x: 300.0)").contains("x4.0"));
}

#[test]
fn every_glyph_of_the_face_takes_a_comb() {
    let all: Vec<char> = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789.,-:!'?"
        .chars()
        .collect();
    for some in all.chunks(8) {
        let chars: String = some.iter().collect();
        page(&format!(".look(chars: \"{chars}\", comb: true, points: true)"));
    }
}
