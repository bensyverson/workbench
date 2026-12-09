//! MODULES.md "Frames: units and spaces on ports": `frame` declarations, units, `@` tags, where a
//! tag may stand, and that a tag is erased inside module code. How two ports' tags are compared is
//! the composition's (`[frame.ports]`).

use crate::common;

use bench_check::*;
use common::*;

/// A module whose `step` takes `$ports` after the state and the Program, with `$decls` above it.
macro_rules! module {
    ($decls:literal, $ports:literal) => {
        concat!(
            $decls,
            "\nrecord St { out level: f64 = 0.0, n: int }\npub builder B { t: [int] }\npub language B {\n",
            "fn init(p: B) -> St { return St(n: 0) }\n",
            "fn step(st: inout St, p: B, ",
            $ports,
            ") { st.n += 1 }\n}\n"
        )
    };
}

// ---- [frame.decl] `frame <F>: <dims>` is a space of 1, 2 or 3 axes ----
ok!(
    frame_decl_ok,
    "frame.decl",
    module!(
        "/// meters, from the camera; x right, y up\nframe Map: 2\n/// meters, from the camera; z ahead\nframe Depth: 1\nframe Room: 3\nrecord R { a: point2 @ Map, b: point1 @ Depth, c: point3 @ Room }",
        "r: [R max 4]"
    )
);
bad!(frame_decl_bad, "frame.decl", codes::FRAME, "frame Map: 4", "1, 2 or 3");
bad!(
    frame_decl_unit_name_bad,
    "frame.decl",
    codes::FRAME,
    "use units { mm }\nframe mm: 1",
    "imports from `units`"
);
// A unit imported qualified is named by its bare spelling in a handle (`<part>.frame.mm`), so a frame of
// that name would be two frames under one spelling (leaf eELwO6).
bad!(
    frame_decl_qualified_unit_name_bad,
    "frame.decl",
    codes::FRAME,
    "use units\nframe mm: 1",
    "imports from `units`"
);
ok!(
    frame_decl_qualified_ok,
    "frame.decl",
    "use units\nframe Plate: 2\ntype Len = f64 @ units.mm"
);
ok!(
    frame_decl_import_ok,
    "frame.decl",
    "use units { mm }\nframe Plate: 2\ntype Len = f64 @ mm"
);

// ---- [frame.decl] `frame <F>: <dims> in <unit>`: all axes in one unit ----
ok!(
    frame_decl_in_unit_ok,
    "frame.decl",
    "use units { mm }\nframe u: unit\nframe Plan: 2 in mm\nframe Own: 2 in u\nframe Deep: 3 in mm\ntype P = point2 @ Plan"
);
ok!(
    frame_decl_in_qualified_unit_ok,
    "frame.decl",
    "use units\nframe Plan: 2 in units.mm\ntype P = point2 @ Plan"
);
bad!(
    frame_decl_in_unknown_unit_bad,
    "frame.decl",
    codes::FRAME,
    "use units { mm }\nframe Plan: 2 in mmm",
    "Did you mean `mm`"
);
bad!(
    frame_decl_in_space_bad,
    "frame.decl",
    codes::FRAME,
    "frame Map: 2\nframe Plan: 2 in Map",
    "`Map` is not a unit"
);
bad!(
    frame_decl_in_not_a_frame_bad,
    "frame.decl",
    codes::FRAME,
    "record R { a: int }\nframe Plan: 2 in R",
    "no unit"
);

// ---- [frame.unit] `frame <F>: unit [in <G>(scale: <n>)]` ----
ok!(
    frame_unit_ok,
    "frame.unit",
    "let TENTH: f64 = 0.1\nframe m: unit\nframe mm: unit in m(scale: 0.001)\nframe dm: unit in m(scale: TENTH)\nframe um: unit in mm(scale: 0.001)\ntype Len = f64 @ um"
);
bad!(
    frame_unit_scale_bad,
    "frame.unit",
    codes::FRAME,
    "frame m: unit\nframe mm: unit in m(scale: 0.0)",
    "positive number"
);
bad!(
    frame_unit_base_bad,
    "frame.unit",
    codes::FRAME,
    "frame mm: unit in m(scale: 0.001)",
    "no unit of this module"
);
bad!(
    frame_unit_space_base_bad,
    "frame.unit",
    codes::FRAME,
    "frame Map: 2\nframe mm: unit in Map(scale: 0.001)",
    "not a unit"
);
bad!(
    frame_unit_cycle_bad,
    "frame.unit",
    codes::FRAME,
    "frame a: unit in b(scale: 2.0)\nframe b: unit in a(scale: 2.0)",
    "itself"
);

// ---- [frame.nominal] a frame is its module's; only an imported unit is shared ----
ok_files!(
    frame_nominal_ok,
    "frame.nominal",
    "use \"a.bench\" { A }\nuse \"b.bench\" { B }\nuse units { mm }\ntype Len = f64 @ mm\nfn f(a: A, b: B) -> int { return 0 }",
    &[
        (
            "a.bench",
            "use units { mm }\nframe F: 1\npub record A { x: f64 }\ntype L = f64 @ mm"
        ),
        (
            "b.bench",
            "use units { mm }\nframe F: 1\npub record B { x: f64 }\ntype L = f64 @ mm"
        ),
    ]
);
bad_files!(
    frame_nominal_bad,
    "frame.nominal",
    codes::CLASH,
    "use \"a.bench\" { F }\nuse \"b.bench\" { F }\ntype L = f64 @ F",
    &[("a.bench", "pub frame F: 1"), ("b.bench", "pub frame F: 1")]
);

// ---- [frame.tag] `<T> @ <F>` tags a number type; a unit never tags a point ----
ok!(
    frame_tag_ok,
    "frame.tag",
    module!(
        "use units { mm, s }\nframe Map: 2\nrecord R { a: f64 @ mm, b: point2 @ Map, c: vec2 @ Map, d: f64 @ mm/s, e: vec2 @ Map/s, f: f64 @ mm?, g: vec3 @ mm }",
        "r: [R max 4], len: f64 @ mm = 1.0, when: f64 @ s = 0.0"
    )
);
bad!(
    frame_tag_unit_point_bad,
    "frame.tag",
    codes::FRAME,
    module!("use units { mm }", "p: point2 @ mm = vec2(0.0, 0.0)"),
    "never a point"
);
bad!(
    frame_tag_dims_bad,
    "frame.tag",
    codes::FRAME,
    module!("frame Map: 2", "p: vec3 @ Map = vec3(0.0, 0.0, 0.0)"),
    "2 axes"
);
bad!(
    frame_tag_base_bad,
    "frame.tag",
    codes::FRAME,
    module!("use units { mm }", "n: int @ mm = 1"),
    "not a tagged type"
);
bad!(
    frame_tag_unknown_bad,
    "frame.tag",
    codes::FRAME,
    module!("", "n: f64 @ nowhere = 1.0"),
    "no frame or unit"
);
bad!(
    frame_tag_rate_point_bad,
    "frame.tag",
    codes::FRAME,
    module!("frame Map: 2", "p: point2 @ Map/s = vec2(0.0, 0.0)"),
    "never a point"
);
bad!(
    frame_tag_bare_point_bad,
    "frame.tag",
    codes::UNKNOWN_TYPE,
    module!("", "p: point2 = vec2(0.0, 0.0)"),
    "point2 @ <F>"
);

// ---- [frame.tag-where] a tag stands on a port's type, a carried record and an alias ----
ok!(
    frame_tag_where_ok,
    "frame.tag-where",
    "use units { mm }\nframe Map: 2\ntype Len = f64 @ mm\nrecord Inner { at: point2 @ Map }\nrecord Outer { inner: Inner, w: Len }\nunion Ev { hit(at: point2 @ Map), miss }\nrecord St { out depth: f64 @ mm = 0.0, n: int }\npub builder B { t: [int] }\npub language B {\nfn init(p: B) -> St { return St(n: 0) }\nfn step(st: inout St, p: B, o: [Outer max 2], ev: [Ev max 4], sent: inout [Inner max 2]) { st.n += 1 }\n}\n"
);
// A record another module declares is carried by a port the same: its fields' tags stand where the record is
// written (leaf 6pMpyq; Lens Bench's `Camera`, which lens65 had to tag through aliases).
ok_files!(
    frame_tag_where_other_module_ok,
    "frame.tag-where",
    "use \"cam.bench\" { Cam, Ping, Tap, Pose, Shot }\nrecord St { out cam: Cam, out shot: Shot, n: int }\npub builder B { t: [int] }\npub language B {\nfn init(p: B) -> St { return St(cam: Cam(focal: 1.0, ahead: 0.0), shot: Shot.miss, n: 0) }\nfn step(st: inout St, p: B, ping: [Ping max 2], tap: [Tap max 2], pose: [Pose max 2]) { st.n += 1 }\n}\n",
    &[(
        "cam.bench",
        "use units { mm }\nframe ahead: 1\npub record Cam { focal: f64 @ mm, ahead: point1 @ ahead }\npub record Ping { at: point1 @ ahead }\npub record Tap { inner: Pose }\npub record Pose { width: f64 @ mm }\npub union Shot { hit(at: point1 @ ahead), miss }"
    )]
);
// The port is in a module the entry imports, and the record in a third.
ok_files!(
    frame_tag_where_third_module_ok,
    "frame.tag-where",
    "use \"lang.bench\" { B }\npub let b = B().t(1)\n",
    &[
        (
            "lang.bench",
            "use \"cam.bench\" { Cam }\nrecord St { out cam: Cam, n: int }\npub builder B { t: [int] }\npub language B {\nfn init(p: B) -> St { return St(cam: Cam(focal: 1.0), n: 0) }\nfn step(st: inout St, p: B) { st.n += 1 }\n}\n"
        ),
        ("cam.bench", "use units { mm }\npub record Cam { focal: f64 @ mm }"),
    ]
);
// A builder field is Program data, not a port (`[port.params]`): a record only a builder holds is one no port
// carries, in any module.
bad_files!(
    frame_tag_where_builder_record_bad,
    "frame.tag-where",
    codes::FRAME,
    "use \"cam.bench\" { Surface }\nrecord St { n: int }\npub builder B { surface: [Surface max 4] }\npub language B {\nfn init(p: B) -> St { return St(n: 0) }\nfn step(st: inout St, p: B) { st.n += 1 }\n}\n",
    &[("cam.bench", "use units { mm }\npub record Surface { radius: f64 @ mm }")]
);
bad_files!(
    frame_tag_where_other_module_uncarried_bad,
    "frame.tag-where",
    codes::FRAME,
    "use \"cam.bench\" { Cam }\nrecord St { out n: int }\npub builder B { t: [int] }\npub language B {\nfn init(p: B) -> St { return St(n: 0) }\nfn step(st: inout St, p: B) { st.n += 1 }\n}\n",
    &[("cam.bench", "use units { mm }\npub record Cam { focal: f64 @ mm }")]
);
bad!(
    frame_tag_where_local_bad,
    "frame.tag-where",
    codes::FRAME,
    "use units { mm }\nfn f() -> f64 {\n  let x: f64 @ mm = 1.0\n  return x\n}",
    "port's type"
);
bad!(
    frame_tag_where_param_bad,
    "frame.tag-where",
    codes::FRAME,
    "use units { mm }\nfn f(x: f64 @ mm) -> f64 { return x }",
    "port's type"
);
bad!(
    frame_tag_where_uncarried_bad,
    "frame.tag-where",
    codes::FRAME,
    module!("use units { mm }\nrecord Lonely { x: f64 @ mm }", "n: int = 0"),
    "port's type"
);

#[test]
fn a_tag_out_of_place_is_deleted_by_its_fix() {
    let body = "use units { mm }\nfn f() -> f64 {\n  let x: f64 @ mm = 1.0\n  return x\n}";
    let fixed = fixes(body, codes::FRAME, &[]);
    assert!(fixed.contains("let x: f64 = 1.0"), "{fixed}");
}

// ---- [frame.erased] inside module code a tag is its plain type ----
ok!(
    frame_erased_ok,
    "frame.erased",
    "use units { mm }\nframe Map: 2\nrecord Pin { at: point2 @ Map, size: f64 @ mm, v: vec2 @ Map/s }\npub builder B { t: [int] }\nrecord St { out pin: Pin }\npub language B {\nfn init(p: B) -> St { return St(pin: Pin(at: vec2(1.0, 2.0), size: 3.0, v: vec2(0.0, 1.0))) }\nfn step(st: inout St, p: B, plain: f64 = 2.0, ps: [Pin max 2]) {\n  let more = st.pin.size + plain\n  let moved = st.pin.at + st.pin.v\n  let x = moved.x + more\n  st.pin = Pin(at: moved, size: x, v: st.pin.v)\n}\n}"
);
bad!(
    frame_erased_bad,
    "frame.erased",
    codes::MISMATCH,
    "use units { mm }\nrecord Pin { size: f64 @ mm }\npub builder B { t: [int] }\nrecord St { out pin: Pin }\npub language B {\nfn init(p: B) -> St { return St(pin: Pin(size: \"wide\")) }\n}"
);
