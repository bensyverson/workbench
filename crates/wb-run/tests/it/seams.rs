//! Seams: the structural compare of two port types across packages, the refusals, and frame
//! conversion (`[port.shape]`, `[settle.port-shape]`). The first table is the retired JS seam module's cases
//! (`the retired JS seam module's test/seam.test.js`, `defaults.test.js`) ported to Bench types.

use bench_check::{Checked, DeclInfo, FileId, TyId, check_source};
use bench_rt::json::json_to_val;
use bench_rt::{Val, val_eq};
use wb_run::seam::{
    Mismatch, S201, S202, S203, S204, S209, S210, S211, SEAM_CODES, Side, compare, convert, shape_hash,
};

/// The type of the first parameter of function `f`.
fn param_ty(ck: &Checked, f: &str) -> TyId {
    let file = ck.file(FileId(0));
    let index = file
        .parsed
        .file
        .decls
        .iter()
        .position(|d| matches!(d, bench_syntax::ast::Decl::Fn(x) if x.head.name == f))
        .unwrap_or_else(|| panic!("no function {f}"));
    let d = bench_check::DeclRef {
        file: FileId(0),
        index: index as u32,
    };
    match ck.decl(d) {
        Some(DeclInfo::Fn(sig)) => sig.params[0].ty,
        _ => panic!("not a function"),
    }
}

fn checked(src: &str) -> Checked {
    let text = format!("bench 1\n{src}\n");
    let ck = check_source(&text);
    assert!(ck.ok(), "does not check: {:#?}\n{text}", ck.diagnostics);
    ck
}

fn no_defaults(_: bench_check::DeclRef, _: bench_syntax::ast::ExprId) -> Result<Val, String> {
    Err("no defaults".into())
}

fn val(ck: &Checked, ty: TyId, json: &str) -> Val {
    json_to_val(ck, ty, &wb_base::parse(json).unwrap(), &mut no_defaults).unwrap()
}

fn codes(ms: &[Mismatch]) -> Vec<&'static str> {
    ms.iter().map(|m| m.code).collect()
}

// ---- the retired JS seam module's cases, ported -------------------------------------------------------------

const TYPES: &str = r#"
enum Coin { coin, key }
enum CoinFlip { key, coin }
enum Coin1 { coin }
record Pa { x: f64, y: f64 }
record Pb { y: f64, x: f64 }
record At { at: vec2 }
record Pos { pos: vec2 }
record AtKind { at: vec2, kind: String }
record AtF { at: f64 }
record AtB { at: bool }
record Inner1 { q: f64, r: bool }
record Inner2 { q: f64 }
record Outer1 { p: Inner1 }
record Outer2 { p: Inner2 }
record Mode1 { k: Coin }
record Mode2 { k: Coin1 }
record Defaulted { at: vec2, speed: f64 = 40 }
"#;

/// The retired JS seam module's rows: (from, to, the codes). Where the JS lets a pair cross (`dropped`, `filled`,
/// a narrower list, `'coin'` into `str`) Bench refuses it: see the README, "Decisions".
const TABLE: &[(&str, &str, &[&str])] = &[
    // "identical untagged seams cross unchanged"
    ("f64", "f64", &[]),
    ("At", "At", &[]),
    // a record is its shape, not its name
    ("Pa", "Pb", &[]),
    ("Coin", "CoinFlip", &[]),
    // S201: kinds
    ("f64", "bool", &[S201]),
    ("At", "f64", &[S201]),
    ("f64", "At", &[S201]),
    ("vec2", "vec3", &[S201]),
    ("vec2", "f64", &[S201]),
    ("vec2", "vec2f", &[S201]),
    ("int", "u8", &[S201]),
    ("f64", "f32", &[S201]),
    ("[f64 max 4]", "f64", &[S201]),
    ("f64?", "f64", &[S201]),
    ("(int, f64)", "(f64, int)", &[S201, S201]),
    ("(int, f64)", "(int, f64, int)", &[S201]),
    ("[String: int]", "[String: f64]", &[S201]),
    ("Set<int>", "Set<u8>", &[S201]),
    // S202: a record's fields. The retired JS seam module's rows: `pos` missing and `at` dropped.
    ("At", "Pos", &[S202, S202]),
    ("At", "AtKind", &[S202]),
    ("AtKind", "At", &[S202]),
    ("AtF", "AtB", &[S202]),
    ("Outer1", "Outer2", &[S202]),
    // defaults: a producer lacking a consumer's defaulted field is still S202 here
    ("At", "Defaulted", &[S202]),
    // S203: enums, by member names
    ("Coin", "Coin1", &[S203]),
    ("Coin1", "Coin", &[S203]),
    ("String", "Coin", &[S203]),
    ("Coin", "String", &[S203]),
    ("Mode1", "Mode2", &[S203]),
    // S204: lists, exactly
    ("[f64 max 8]", "[f64 max 4]", &[S204]),
    ("[f64 max 4]", "[f64 max 8]", &[S204]),
    ("[f64]", "[f64 max 4]", &[S204]),
    ("[String: f64 max 4]", "[String: f64 max 4]", &[]),
    ("[String: f64 max 4]", "[String: f64 max 8]", &[S204]),
    ("[String: f64]", "[String: f64 max 4]", &[S204]),
    ("[f64 max 4]", "[f64 max 4]", &[]),
    ("[Pa max 4]", "[Pb max 4]", &[]),
    // S209: ranges, exactly
    ("int in 0...9", "int in 0...9", &[]),
    ("int in 0...9", "int in 0...10", &[S209]),
    ("int in 0...9", "int", &[S209]),
    ("f64", "f64 in 0...1", &[S209]),
    // S211: a function has no seam form
    ("(int) -> int", "(int) -> int", &[S211]),
];

#[test]
fn kit_seams_cases_as_a_table() {
    let mut src = String::from(TYPES);
    for (i, (a, b, _)) in TABLE.iter().enumerate() {
        src.push_str(&format!(
            "fn a{i}(x: {a}) -> int {{ return 0 }}\nfn b{i}(x: {b}) -> int {{ return 0 }}\n"
        ));
    }
    let ck = checked(&src);
    for (i, (a, b, want)) in TABLE.iter().enumerate() {
        let ms = compare(
            Side::new(&ck, param_ty(&ck, &format!("a{i}"))),
            Side::new(&ck, param_ty(&ck, &format!("b{i}"))),
        );
        assert_eq!(&codes(&ms), want, "{a} -> {b}: {ms:#?}");
    }
}

#[test]
fn every_refusal_names_the_field_and_both_types() {
    let ck = checked(&format!(
        "{TYPES}fn a(x: Outer1) -> int {{ return 0 }}\nfn b(x: Outer2) -> int {{ return 0 }}\nfn c(x: AtF) -> int {{ return 0 }}\nfn d(x: AtB) -> int {{ return 0 }}\nfn e(x: Mode1) -> int {{ return 0 }}\nfn f(x: Mode2) -> int {{ return 0 }}\nfn g(x: [f64 max 8]) -> int {{ return 0 }}\nfn h(x: [f64 max 4]) -> int {{ return 0 }}\nfn i(x: At) -> int {{ return 0 }}\nfn j(x: Pos) -> int {{ return 0 }}"
    ));
    let side = |f: &str| Side::new(&ck, param_ty(&ck, f));
    // an extra field in the producer, nested: names the path
    let ms = compare(side("a"), side("b"));
    assert_eq!(ms.len(), 1);
    assert_eq!(ms[0].path, "p.r");
    assert!(
        ms[0].message.contains("p.r") && ms[0].message.contains("bool"),
        "{}",
        ms[0].message
    );
    // a field of another type: the field and both types
    let ms = compare(side("c"), side("d"));
    assert_eq!(ms[0].path, "at");
    assert!(
        ms[0].message.contains("at") && ms[0].message.contains("f64") && ms[0].message.contains("bool"),
        "{}",
        ms[0].message
    );
    // enum members: names which members differ
    let ms = compare(side("e"), side("f"));
    assert_eq!(ms[0].path, "k");
    assert!(
        ms[0].message.contains("key") && ms[0].message.contains("k"),
        "{}",
        ms[0].message
    );
    // list max: both maxes
    let ms = compare(side("g"), side("h"));
    assert!(
        ms[0].message.contains('8') && ms[0].message.contains('4'),
        "{}",
        ms[0].message
    );
    // missing field: which side lacks it
    let ms = compare(side("i"), side("j"));
    assert_eq!(ms.iter().map(|m| m.path.as_str()).collect::<Vec<_>>(), ["pos", "at"]);
}

#[test]
fn the_codes_registry_lists_every_code_once() {
    let names: Vec<&str> = SEAM_CODES.iter().map(|c| c.code).collect();
    for c in [S201, S202, S203, S204, S209, S210, S211, wb_run::seam::S212] {
        assert_eq!(names.iter().filter(|n| **n == c).count(), 1, "{c}");
    }
    assert_eq!(names.len(), 8);
}

// ---- unions, optionals, recursion, names ---------------------------------------------------

const SHAPES: &str = r#"
enum Kind { coin, key }
enum Sort { key, coin }
record PosA { x: f64, y: f64 }
record PosB { y: f64, x: f64 }
union UA { move(dx: f64, dy: f64), stop }
union UB { stop, move(dy: f64, dx: f64) }
union UC { stop, move(dy: f64, dz: f64) }
union UD { stop }
record EvA { at: PosA, kind: Kind, n: int, tags: [String max 4], opt: String?, lvl: int in 0...9, act: UA, m: [String: int], t: (int, f64), v: vec3f }
record EvB { v: vec3f, t: (int, f64), m: [String: int], act: UB, lvl: int in 0...9, opt: String?, tags: [String max 4], n: int, kind: Sort, at: PosB }
record EvC { v: vec3f, t: (int, f64), m: [String: int], act: UC, lvl: int in 0...9, opt: String?, tags: [String max 4], n: int, kind: Sort, at: PosB }
record EvD { v: vec3f, t: (int, f64), m: [String: int], act: UD, lvl: int in 0...9, opt: String?, tags: [String max 4], n: int, kind: Sort, at: PosB }
record TreeA { v: int, kids: [TreeA max 4] }
record TreeB { kids: [TreeB max 4], v: int }
record TreeC { v: f64, kids: [TreeC max 4] }
name Tag
record Named { t: Tag }
fn ea(x: EvA) -> int { return 0 }
fn eb(x: EvB) -> int { return 0 }
fn ec(x: EvC) -> int { return 0 }
fn ed(x: EvD) -> int { return 0 }
fn ta(x: TreeA) -> int { return 0 }
fn tb(x: TreeB) -> int { return 0 }
fn tc(x: TreeC) -> int { return 0 }
fn na(x: Named) -> int { return 0 }
fn fa(x: (int) -> int) -> int { return 0 }
"#;

const EV_JSON: &str = r#"{"at": {"x": 1.5, "y": -2}, "kind": "key", "n": 7, "tags": ["a", "b"], "opt": null, "lvl": 3,
  "act": {"move": {"dx": 1, "dy": 2}}, "m": [["k", 1], ["j", 2]], "t": [4, 0.5], "v": [1, 2, 3]}"#;

#[test]
fn unions_by_case_name_and_nested_everything_connect_whatever_the_names_and_order() {
    let ck = checked(SHAPES);
    let (a, b) = (Side::new(&ck, param_ty(&ck, "ea")), Side::new(&ck, param_ty(&ck, "eb")));
    assert_eq!(compare(a, b), vec![]);
    assert_eq!(compare(b, a), vec![]);
    let ms = compare(a, Side::new(&ck, param_ty(&ck, "ec")));
    assert_eq!(codes(&ms), [S202, S202], "{ms:#?}");
    assert_eq!(
        ms.iter().map(|m| m.path.as_str()).collect::<Vec<_>>(),
        ["act.move.dz", "act.move.dx"]
    );
    let ms = compare(a, Side::new(&ck, param_ty(&ck, "ed")));
    assert_eq!(codes(&ms), [S203], "{ms:#?}");
    assert!(ms[0].message.contains("move"), "{}", ms[0].message);
}

#[test]
fn recursive_types_compare_and_terminate() {
    let ck = checked(SHAPES);
    let side = |f: &str| Side::new(&ck, param_ty(&ck, f));
    assert_eq!(compare(side("ta"), side("tb")), vec![]);
    let ms = compare(side("ta"), side("tc"));
    assert_eq!(codes(&ms), [S202]);
    assert_eq!(ms[0].path, "v");
}

#[test]
fn a_name_kind_matches_only_itself() {
    let ck = checked(SHAPES);
    let a = Side::new(&ck, param_ty(&ck, "na"));
    assert_eq!(compare(a, a), vec![]);
    // The same source checked apart (another package) has its own `Tag`.
    let other = checked(SHAPES);
    let b = Side::new(&other, param_ty(&other, "na"));
    let ms = compare(a, b);
    assert_eq!(codes(&ms), [S210], "{ms:#?}");
    assert_eq!(ms[0].path, "t");
    assert!(
        ms[0].message.contains("Tag") && ms[0].message.contains("name kind"),
        "{}",
        ms[0].message
    );
}

#[test]
fn a_function_type_has_no_seam() {
    let ck = checked(SHAPES);
    let f = Side::new(&ck, param_ty(&ck, "fa"));
    let ms = compare(f, f);
    assert_eq!(codes(&ms), [S211]);
    assert!(ms[0].message.contains("function"), "{}", ms[0].message);
}

// ---- conversion ---------------------------------------------------------------------------

#[test]
fn a_value_converts_to_the_equal_shaped_record_and_back_and_is_the_value_made_on_the_other_side() {
    let ck = checked(SHAPES);
    let (a, b) = (Side::new(&ck, param_ty(&ck, "ea")), Side::new(&ck, param_ty(&ck, "eb")));
    let va = val(&ck, a.ty, EV_JSON);
    let vb = val(&ck, b.ty, EV_JSON);
    let converted = convert(a, b, &va).unwrap();
    assert!(val_eq(&converted, &vb), "{converted:?} against {vb:?}");
    let back = convert(b, a, &converted).unwrap();
    assert!(val_eq(&back, &va));
}

#[test]
fn a_converted_value_hashes_as_the_equivalent_value_made_on_the_other_side() {
    let ck = checked(SHAPES);
    let (a, b) = (Side::new(&ck, param_ty(&ck, "ea")), Side::new(&ck, param_ty(&ck, "eb")));
    let va = val(&ck, a.ty, EV_JSON);
    let vb = val(&ck, b.ty, EV_JSON);
    let h = shape_hash(a, &va).unwrap();
    assert_eq!(h, shape_hash(b, &vb).unwrap(), "made on the other side");
    assert_eq!(h, shape_hash(b, &convert(a, b, &va).unwrap()).unwrap(), "converted");
    assert_ne!(h, [0; 32]);
    // Another value hashes otherwise: one field changed, and a case changed.
    let other = EV_JSON.replace("\"n\": 7", "\"n\": 8");
    assert_ne!(h, shape_hash(a, &val(&ck, a.ty, &other)).unwrap());
    let stop = EV_JSON.replace(r#"{"move": {"dx": 1, "dy": 2}}"#, r#""stop""#);
    let vs = val(&ck, a.ty, &stop);
    assert_ne!(h, shape_hash(a, &vs).unwrap());
    // A stop crosses and hashes the same on both sides too.
    let vsb = val(&ck, b.ty, &stop);
    assert!(val_eq(&convert(a, b, &vs).unwrap(), &vsb));
    assert_eq!(shape_hash(a, &vs).unwrap(), shape_hash(b, &vsb).unwrap());
}

#[test]
fn conversion_across_two_checked_programs() {
    let one = checked(SHAPES);
    let two = checked(SHAPES);
    let a = Side::new(&one, param_ty(&one, "ea"));
    let b = Side::new(&two, param_ty(&two, "eb"));
    let va = val(&one, a.ty, EV_JSON);
    let vb = val(&two, b.ty, EV_JSON);
    let c = convert(a, b, &va).unwrap();
    assert!(val_eq(&c, &vb));
    assert_eq!(shape_hash(b, &c).unwrap(), shape_hash(a, &va).unwrap());
    assert!(val_eq(&convert(b, a, &c).unwrap(), &va));
}

#[test]
fn recursive_values_convert() {
    let ck = checked(SHAPES);
    let (a, b) = (Side::new(&ck, param_ty(&ck, "ta")), Side::new(&ck, param_ty(&ck, "tb")));
    let json = r#"{"v": 1, "kids": [{"v": 2, "kids": []}, {"v": 3, "kids": [{"v": 4, "kids": []}]}]}"#;
    let (va, vb) = (val(&ck, a.ty, json), val(&ck, b.ty, json));
    let c = convert(a, b, &va).unwrap();
    assert!(val_eq(&c, &vb));
    assert_eq!(shape_hash(b, &c).unwrap(), shape_hash(a, &va).unwrap());
}

#[test]
fn a_pair_that_does_not_match_is_refused_and_nothing_is_converted() {
    let ck = checked(SHAPES);
    let (a, c) = (Side::new(&ck, param_ty(&ck, "ea")), Side::new(&ck, param_ty(&ck, "ec")));
    let va = val(&ck, a.ty, EV_JSON);
    let err = convert(a, c, &va).unwrap_err();
    assert_eq!(codes(&err), [S202, S202]);
    // The same answer as compare.
    assert_eq!(err, compare(a, c));
}

#[test]
fn a_value_that_is_not_of_its_type_is_refused_not_a_panic() {
    let ck = checked(SHAPES);
    let (a, b) = (Side::new(&ck, param_ty(&ck, "ea")), Side::new(&ck, param_ty(&ck, "eb")));
    let err = convert(a, b, &Val::Int(3)).unwrap_err();
    assert_eq!(codes(&err), [wb_run::seam::S212]);
    assert!(shape_hash(a, &Val::Int(3)).is_err());
}

#[test]
fn special_floats_and_scalars_keep_their_bits_and_hash_canonically() {
    let ck = checked(
        "record A { x: f64, c: Char, b: Bytes }\nrecord B { b: Bytes, c: Char, x: f64 }\nfn fa(x: A) -> int { return 0 }\nfn fb(x: B) -> int { return 0 }",
    );
    let (a, b) = (Side::new(&ck, param_ty(&ck, "fa")), Side::new(&ck, param_ty(&ck, "fb")));
    let va = val(&ck, a.ty, r#"{"x": "nan", "c": "z", "b": [1, 2]}"#);
    let c = convert(a, b, &va).unwrap();
    let vb = val(&ck, b.ty, r#"{"x": "nan", "c": "z", "b": [1, 2]}"#);
    assert_eq!(shape_hash(b, &c).unwrap(), shape_hash(b, &vb).unwrap());
    // -0 and 0 are two values, as in the binary form.
    let z = val(&ck, a.ty, r#"{"x": -0, "c": "z", "b": []}"#);
    let p = val(&ck, a.ty, r#"{"x": 0, "c": "z", "b": []}"#);
    assert_ne!(shape_hash(a, &z).unwrap(), shape_hash(a, &p).unwrap());
}

#[test]
fn a_union_port_converts_each_case_and_an_empty_case() {
    let ck = checked(
        SHAPES
            .replace(
                "fn ea(",
                "fn ua(x: UA) -> int { return 0 }\nfn ub(x: UB) -> int { return 0 }\nfn ea(",
            )
            .as_str(),
    );
    let (a, b) = (Side::new(&ck, param_ty(&ck, "ua")), Side::new(&ck, param_ty(&ck, "ub")));
    for j in [r#"{"move": {"dx": 1, "dy": 2}}"#, r#""stop""#] {
        let (va, vb) = (val(&ck, a.ty, j), val(&ck, b.ty, j));
        let c = convert(a, b, &va).unwrap();
        assert!(val_eq(&c, &vb), "{j}");
        assert!(val_eq(&convert(b, a, &c).unwrap(), &va), "{j}");
    }
}

#[test]
fn enum_members_hash_by_name_whatever_the_declaration_order() {
    let ck = checked(&format!(
        "{TYPES}fn a(x: Coin) -> int {{ return 0 }}\nfn b(x: CoinFlip) -> int {{ return 0 }}"
    ));
    let (a, b) = (Side::new(&ck, param_ty(&ck, "a")), Side::new(&ck, param_ty(&ck, "b")));
    let (va, vb) = (val(&ck, a.ty, r#""key""#), val(&ck, b.ty, r#""key""#));
    let c = convert(a, b, &va).unwrap();
    assert!(val_eq(&c, &vb));
    assert_ne!(
        member_index(&va),
        member_index(&c),
        "the member's index differs, so the conversion did something"
    );
    assert_eq!(shape_hash(a, &va).unwrap(), shape_hash(b, &vb).unwrap());
}

fn member_index(v: &Val) -> u32 {
    match v {
        Val::Enum(_, i) => *i,
        _ => panic!("not an enum"),
    }
}

#[test]
fn a_value_nested_past_the_limit_is_refused_not_a_stack_overflow() {
    use std::rc::Rc;
    let ck = checked(SHAPES);
    let (a, b) = (Side::new(&ck, param_ty(&ck, "ta")), Side::new(&ck, param_ty(&ck, "tb")));
    let bench_check::TyKind::Record(decl) = ck.types.kind(a.ty).clone() else {
        panic!("a record");
    };
    // A chain 1,000 records deep, built from the inside out: TreeA is { v, kids }.
    let mut v = Val::Record(Rc::new(bench_rt::Rec {
        decl,
        index: 0,
        fields: vec![Val::Int(0), Val::List(Rc::new(vec![]))],
    }));
    for i in 0..1000 {
        v = Val::Record(Rc::new(bench_rt::Rec {
            decl,
            index: 0,
            fields: vec![Val::Int(i), Val::List(Rc::new(vec![v]))],
        }));
    }
    let err = convert(a, b, &v).unwrap_err();
    assert_eq!(codes(&err), [S211]);
    assert_eq!(shape_hash(a, &v).unwrap_err().code, S211);
}

/// The retired JS seam module's cases that need frames, units or tagged leaves (`point2@cell`, `f64@px`, rates,
/// `tagged`, the frame graph, S252/S255): Bench ports have no frames yet, and whether to add them
/// is Ben's pending call. Kept as a table so they port when the call is made.
#[test]
#[ignore = "pending Ben's call on frames and units in Bench types (tags on number types)"]
fn red_probe_kit_seams_frame_cases() {
    let pending: &[(&str, &str, &str)] = &[
        ("point2@a", "point3@b", "S201"),
        ("point2@a", "f64@b", "S201"),
        ("f64", "f64@px", "S252 untagged into tagged"),
        ("vec2@a", "vec2", "S252"),
        ("point2@a", "vec2@b", "S255 a point never feeds a vector"),
        ("vec2@a/s", "vec2@b", "S201 a rate meets only a rate"),
        (
            "Event<{ at: point2@cell }>",
            "Event<{ at: point2@px }>",
            "tagged leaf listed for conversion",
        ),
    ];
    panic!("{} frame cases wait for frames in Bench types", pending.len());
}
