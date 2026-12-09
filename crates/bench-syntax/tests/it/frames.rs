//! Frames and tags as syntax (MODULES.md `[frame.decl]`, `[frame.unit]`, `[frame.tag]`): the
//! declarations, the `@` tag and its `/s` rate. The checker's rules are tested in bench-check.

use bench_syntax::ast::*;
use bench_syntax::format::format;
use bench_syntax::parse;

fn ok(body: &str) -> bench_syntax::Parsed {
    let src = format!("bench 1\n{body}\n");
    let p = parse(&src);
    assert!(p.ok(), "{body:?}: {:?}", p.diagnostics);
    p
}

fn refused(body: &str) -> bool {
    !parse(&format!("bench 1\n{body}\n")).ok()
}

#[test]
fn frame_declarations() {
    let p = ok("/// meters\nframe Map: 2\npub frame Depth: 1\nexport frame m: unit\nframe mm: unit in m(scale: 0.001)");
    let Decl::Frame { head, kind } = &p.file.decls[0] else {
        panic!()
    };
    assert_eq!(head.name, "Map");
    assert!(matches!(kind, FrameDecl::Space { dims, .. } if *dims == 2.0));
    let Decl::Frame { head, .. } = &p.file.decls[1] else {
        panic!()
    };
    assert!(head.public && !head.export);
    let Decl::Frame { head, kind } = &p.file.decls[2] else {
        panic!()
    };
    assert!(head.export && matches!(kind, FrameDecl::Unit { of: None }));
    let Decl::Frame { kind, .. } = &p.file.decls[3] else {
        panic!()
    };
    let FrameDecl::Unit { of: Some(u) } = kind else {
        panic!()
    };
    assert_eq!(u.base, "m");
}

#[test]
fn frame_declarations_that_do_not_parse() {
    assert!(refused("frame Map"));
    assert!(refused("frame Map: wide"));
    assert!(refused("frame mm: unit in m(0.001)"));
    assert!(refused("frame mm: unit in m(size: 0.001)"));
}

#[test]
fn frame_is_still_a_name_elsewhere() {
    ok("fn f(frame: int) -> int { return frame }");
}

#[test]
fn tagged_types() {
    let p = ok("record R { a: f64 @ mm, b: vec2 @ Map/s, c: point2 @ q.Map, d: f64 @ mm? }");
    let Decl::Record { fields, .. } = &p.file.decls[0] else {
        panic!()
    };
    let TypeKind::Tagged {
        frame,
        per_second,
        qualifier,
        ..
    } = &p.ast[fields[0].field_type].kind
    else {
        panic!()
    };
    assert_eq!((frame.as_str(), *per_second, qualifier.is_none()), ("mm", false, true));
    assert!(matches!(
        &p.ast[fields[1].field_type].kind,
        TypeKind::Tagged { per_second: true, .. }
    ));
    assert!(matches!(
        &p.ast[fields[2].field_type].kind,
        TypeKind::Tagged { qualifier: Some(q), .. } if q == "q"
    ));
}

#[test]
fn a_tag_needs_a_frame_and_a_rate_is_per_second() {
    assert!(refused("record R { a: f64 @ }"));
    assert!(refused("record R { a: f64 @ mm/h }"));
}

#[test]
fn frames_and_tags_format_and_roundtrip() {
    let src = "bench 1\n/// doc\nframe Map: 2\nexport frame m: unit\nframe mm: unit in m(scale: 0.001)\nrecord R { a: f64 @ mm, b: vec2 @ Map/s, c: point2 @ Map }\n";
    let once = format(src).unwrap();
    assert!(once.contains("frame mm: unit in m(scale: 0.001)"), "{once}");
    assert!(once.contains("b: vec2 @ Map/s"), "{once}");
    assert_eq!(format(&once).unwrap(), once);
}

#[test]
fn frame_in_a_unit() {
    let p = ok("use units { mm }\nframe Plan: 2 in mm\nframe Q: 3 in units.m");
    let Decl::Frame { kind, .. } = &p.file.decls[0] else {
        panic!()
    };
    let FrameDecl::Space { dims, unit, .. } = kind else {
        panic!()
    };
    let u = unit.as_ref().unwrap();
    assert_eq!((*dims, u.name.as_str(), u.qualifier.is_none()), (2.0, "mm", true));
    let Decl::Frame { kind, .. } = &p.file.decls[1] else {
        panic!()
    };
    let FrameDecl::Space { unit, .. } = kind else { panic!() };
    assert_eq!(unit.as_ref().unwrap().qualifier.as_deref(), Some("units"));
    let p = ok("frame Map: 2");
    let Decl::Frame { kind, .. } = &p.file.decls[0] else {
        panic!()
    };
    assert!(matches!(kind, FrameDecl::Space { unit: None, .. }));
}

#[test]
fn frame_in_that_does_not_parse() {
    assert!(refused("frame Map: 2 in"));
    assert!(refused("frame Map: 2 in 3"));
    assert!(refused("frame Map: 2 in mm(scale: 2.0)"));
}

#[test]
fn frame_in_a_unit_formats_and_roundtrips() {
    let once = format("bench 1\nframe Plan: 2   in mm\nframe Q: 3 in units.m\n").unwrap();
    assert!(once.contains("frame Plan: 2 in mm\n"), "{once}");
    assert!(once.contains("frame Q: 3 in units.m\n"), "{once}");
    assert_eq!(format(&once).unwrap(), once);
}
