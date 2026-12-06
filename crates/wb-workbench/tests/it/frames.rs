//! `[wb.frames]`, `[wb.edge]`, `[wb.units]`, `[wb.untagged]`, `[wb.frame-path]`: what a wire carries
//! across frames and what an edge may say. Parts are two `Plates`, `p` and `q`, each with frames `a`,
//! `b` (1-D) and `sq`, `sr` (2-D) of its own, sharing the units `mm` and `m` (tests/common).

use crate::common;
use common::*;

fn plates(steps: &str) -> wb_workbench::Composition {
    file("let p = Plates()\nlet q = Plates()\n", &["p", "q"], steps)
}

const READING_TO_METRIC: &str = "  .wire(from: p.out.reading, to: q.in.want_metric)\n";

// ---- [wb.units] and [wb.frames] ----

#[test]
fn units_ok_two_units_of_the_kit_need_no_edge() {
    clean(&plates("  .wire(from: p.out.lens, to: q.in.want_lenm)"));
}

#[test]
fn frames_ok_a_point_and_a_quantity_cross_an_edge() {
    clean(&plates(&format!(
        "{READING_TO_METRIC}  .edge(from: p.frame.a, to: q.frame.b, scale: [0.001], offset: [0.0])"
    )));
}

#[test]
fn frames_ok_an_event_record_converts_too() {
    clean(&plates(
        "  .wire(from: p.out.ping, to: q.in.heard)\n  .edge(from: p.frame.a, to: q.frame.b, scale: [0.001])",
    ));
}

#[test]
fn frames_ok_a_second_path_that_agrees() {
    clean(&plates(&format!(
        "{READING_TO_METRIC}  .edge(from: p.frame.a, to: q.frame.b, scale: [0.001])\n  .edge(from: p.frame.a, to: q.frame.b, scale: [0.001])"
    )));
}

// ---- [wb.frame-path] ----

#[test]
fn s251_tagged_on_both_sides_with_no_path_names_the_edge_that_would_join_them() {
    let c = plates(READING_TO_METRIC);
    only(&c, "S251", "p.frame.a");
    refused(&c, "S251", "q.frame.b");
    refused(&c, "S251", ".edge(");
}

#[test]
fn s253_two_paths_that_disagree() {
    let c = plates(
        "  .edge(from: p.frame.a, to: q.frame.b, scale: [2.0])\n  .edge(from: p.frame.a, to: q.frame.b, scale: [3.0])",
    );
    only(&c, "S253", "p.a");
}

#[test]
fn s254_a_quantity_across_a_scale_that_differs_per_axis() {
    let c = plates(
        "  .wire(from: p.out.grid, to: q.in.want_gridr)\n  .edge(from: p.frame.sq, to: q.frame.sr, scale: [1.0, 2.0])",
    );
    only(&c, "S254", "size");
}

#[test]
fn s254_ok_one_scale_on_every_axis_or_a_flip() {
    clean(&plates(
        "  .wire(from: p.out.grid, to: q.in.want_gridr)\n  .edge(from: p.frame.sq, to: q.frame.sr, scale: [2.0, 2.0], offset: [1.0, 1.0])",
    ));
    clean(&plates(
        "  .wire(from: p.out.grid, to: q.in.want_gridr)\n  .edge(from: p.frame.sq, to: q.frame.sr, scale: [1.0, -1.0])",
    ));
}

#[test]
fn s255_a_point_into_a_vector_or_the_reverse() {
    let c = plates(
        "  .wire(from: p.out.grid, to: q.in.want_skew)\n  .edge(from: p.frame.sq, to: q.frame.sr, scale: [1.0])",
    );
    only(&c, "S255", "push");
}

// ---- [wb.untagged] ----

#[test]
fn s252_a_tagged_port_into_an_untagged_one() {
    let c = plates("  .wire(from: p.out.reading, to: q.in.want_bare)");
    assert_eq!(codes(&c), ["S252", "S252"], "{}", describe(&c));
    refused(&c, "S252", "untagged");
    refused(&c, "S252", "edge");
}

#[test]
fn s252_an_untagged_port_into_a_tagged_one() {
    let c = plates("  .wire(from: p.out.bare, to: q.in.want_reading)");
    assert_eq!(codes(&c), ["S252", "S252"], "{}", describe(&c));
}

#[test]
fn untagged_ok_two_untagged_ports_connect() {
    clean(&plates("  .wire(from: p.out.bare, to: q.in.want_bare)"));
}

// ---- [wb.edge] ----

#[test]
fn edge_ok_between_frames_no_port_carries() {
    // A part names any frame its package declares, whether or not a port is tagged with it: the
    // survey's `d` and `m` are declared, and no wire carries a number measured in them.
    clean(&plates(
        "  .edge(from: p.frame.sq, to: q.frame.sr, scale: [2.0, 2.0], offset: [1.0, 1.0])",
    ));
}

#[test]
fn edge_ok_a_unit_to_a_frame_with_no_offset() {
    clean(&plates("  .edge(from: p.frame.mm, to: q.frame.a, scale: [0.001])"));
}

#[test]
fn s257_a_scale_of_zero() {
    only(
        &plates("  .edge(from: p.frame.a, to: q.frame.b, scale: [0.0])"),
        "S257",
        "scale of 0",
    );
}

#[test]
fn s257_the_wrong_number_of_numbers() {
    only(
        &plates("  .edge(from: p.frame.a, to: q.frame.b, scale: [1.0, 2.0])"),
        "S257",
        "numbers",
    );
}

#[test]
fn s257_frames_of_different_dims() {
    only(
        &plates("  .edge(from: p.frame.a, to: q.frame.sr, scale: [1.0])"),
        "S257",
        "dims",
    );
}

#[test]
fn s257_two_frames_of_one_part() {
    only(
        &plates("  .edge(from: p.frame.a, to: p.frame.b, scale: [1.0])"),
        "S257",
        "one part",
    );
}

#[test]
fn s257_an_offset_on_an_edge_out_of_a_unit() {
    only(
        &plates("  .edge(from: p.frame.mm, to: q.frame.a, scale: [1.0], offset: [5.0])"),
        "S257",
        "unit",
    );
}

#[test]
fn s257_an_edge_between_two_units_of_one_module() {
    only(
        &plates("  .edge(from: p.frame.mm, to: q.frame.m, scale: [1000.0])"),
        "S257",
        "units",
    );
}

// ---- the record's part frames (issue `TnmUmg`) ----

/// A package that imports `units` qualified and tags a field `units.mm`.
const QUAL: &str = "bench 1\nuse \"units\"\n/// Cells, from the left; x right.\nframe a: 1\nrecord R { len: f64 @ units.mm, at: point1 @ a }\nexport builder Q { n: int = 0 }\nrecord State { out r: R }\npub language Q {\n  fn clock(p: Q) -> Clock { return .demand }\n  fn init(p: Q) -> State { return State(r: R(len: 0.0, at: 0.0)) }\n  fn step(st: inout State, p: Q) { }\n  fn text(st: State, p: Q) -> String { return \"q\" }\n}\n";

#[test]
fn a_unit_imported_qualified_is_among_the_part_frames() {
    let m = packages().with_package("qual", QUAL);
    let entry = "bench 1\nuse \"workbench\" { Workbench }\nuse \"qual\" { Q }\nlet p = Q()\npub let w = Workbench()\n  .part(p)\n  .show(p)\n";
    let c = compose_in(&m, entry, "w");
    clean(&c);
    let r = c.record.expect("a record");
    let frames = &r.parts[0].frames;
    assert!(frames.contains(&"a".to_string()), "{frames:?}");
    // `<part>.frame.mm` names the unit, so the printed record lists it with the frames a part names.
    assert!(frames.contains(&"mm".to_string()), "{frames:?}");
}

// ---- one list of a part's frames (issue `EoygN9`) ----

/// The record's frames of every part are the checker's own list (`Checked::part_frames`), over every
/// package of the fixtures and a qualified `units` import: the composition holds no second rule.
#[test]
fn the_records_part_frames_are_the_checkers() {
    let m = packages().with_package("qual", QUAL);
    let entry = "bench 1\nuse \"workbench\" { Workbench }\nuse \"hub\" { Hub }\nuse \"plates\" { Plates }\nuse \"qual\" { Q }\nlet h = Hub()\nlet p = Plates()\nlet q = Q()\n\
                 pub let w = Workbench()\n  .part(h)\n  .part(p)\n  .part(q)\n  .show(p)\n";
    let ck = bench_check::check("main.bench", entry, &m);
    assert!(
        ck.ok(),
        "{:?}",
        ck.diagnostics.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>()
    );
    let mut built = bench_eval::Program::build(&ck, bench_eval::Budget::default()).unwrap_or_else(|e| panic!("{e:?}"));
    let c = wb_workbench::compose(&ck, &mut built.program, "w");
    let found = describe(&c);
    let r = c.record.unwrap_or_else(|| panic!("no record:\n{found}"));
    assert_eq!(r.parts.len(), 3);
    for part in &r.parts {
        let decl = built.program.program_decl(&part.name).expect("a part's let");
        let Some(bench_check::DeclInfo::Const { ty }) = ck.decl(decl) else {
            panic!("`{}` is no constant", part.name)
        };
        let bench_check::TyKind::Record(root) = ck.types.kind(*ty) else {
            panic!("`{}` is no builder", part.name)
        };
        let lang = ck.languages.iter().find(|l| l.root == *root).expect("its language");
        assert_eq!(part.frames, ck.part_frames(lang.decl), "part `{}`", part.name);
    }
    // The list is not empty by accident: `plates` declares frames, `qual` imports a unit qualified.
    let frames_of = |n: &str| r.parts.iter().find(|p| p.name == n).expect("a part").frames.clone();
    assert!(frames_of("p").contains(&"a".to_string()), "{:?}", frames_of("p"));
    assert!(frames_of("q").contains(&"mm".to_string()), "{:?}", frames_of("q"));
}
