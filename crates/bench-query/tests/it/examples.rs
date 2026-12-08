//! The query on three workbenches that share no vocabulary: the FM synth (a single-Program file over a package), Lens
//! Bench (a workbench file with params) and the language playground (a workbench file over the kit's `workbench`).

use crate::{ENTRY, at, example, named, package_file, text_at};
use bench_query::{DeclKind, FitsKind, NodeKind, Origin};

fn fm() -> bench_check::Checked {
    example("fm-synth", "fm-synth.bench")
}

#[test]
fn a_builder_step_value_names_its_field_with_range_doc_and_the_step() {
    let c = fm();
    assert!(c.ok(), "the example checks");
    // `.op(m, ratio: 14.0, ...)`: the value 14.0
    let a = at(&c, ENTRY, "ratio: 14.0", 0, "ratio: ".len());
    assert_eq!(a.kind, NodeKind::Literal);
    assert_eq!(text_at(&c, ENTRY, a.span), "14.0");
    assert_eq!(a.ty.as_deref(), Some("f64"));
    let slot = a.slot.as_ref().expect("the value fills a field");
    assert_eq!((slot.owner.as_str(), slot.name.as_str()), ("OpSpec", "ratio"));
    assert_eq!(slot.ty, "f64 in 0...24");
    assert_eq!(slot.default.as_deref(), Some("1.0"));
    let types = package_file(&c, "fm", "types.bench");
    let (file, span) = slot.site.at.expect("declared in a file");
    assert_eq!(file, types);
    assert!(
        text_at(&c, file, span).starts_with("ratio"),
        "{}",
        text_at(&c, file, span)
    );
    assert_eq!(slot.site.origin, Origin::Package("fm".into()));
    assert_eq!(a.range, Some((0.0, 24.0)));
    // the field has no doc of its own: the record's, marked as the record's
    let doc = a.doc.as_ref().expect("a doc");
    assert_eq!(doc.of.as_deref(), Some("OpSpec"));
    assert!(doc.text.starts_with("One operator"), "{}", doc.text);
    // command-click lands on the field
    assert_eq!(a.declared.as_ref().and_then(|d| d.at), slot.site.at);
    // the step it is inside: the builder's field in the package's `builder`
    let step = a.step.as_ref().expect("inside a step");
    assert_eq!((step.owner.as_str(), step.name.as_str()), ("Fm", "op"));
    assert_eq!(step.ty, "[Op: OpSpec max 8]");
    let (sf, ss) = step.site.at.expect("declared in a file");
    assert_eq!(sf, package_file(&c, "fm", "fm.bench"));
    assert!(text_at(&c, sf, ss).starts_with("op"), "{}", text_at(&c, sf, ss));
    // the call gives every field of OpSpec but `fixed`
    let fields = a
        .fits
        .iter()
        .find(|f| f.kind == FitsKind::Fields)
        .expect("the fields not given");
    let names: Vec<&str> = fields.items.iter().map(|i| i.name.as_str()).collect();
    assert_eq!(names, ["fixed"]);
    assert!(fields.items[0].detail.contains("= none"), "{:?}", fields.items[0]);
}

#[test]
fn a_name_of_a_kind_fits_the_names_its_program_declares() {
    let c = fm();
    let a = at(&c, ENTRY, "env: tine", 0, "env: ".len());
    assert_eq!(a.ty.as_deref(), Some("Env"));
    let names = a
        .fits
        .iter()
        .find(|f| f.kind == FitsKind::Names)
        .expect("the names of the kind");
    let list: Vec<&str> = names.items.iter().map(|i| i.name.as_str()).collect();
    assert_eq!(list, ["body", "tine"], "the epiano's own envelopes only");
    // declared where the Program declares it: `.env(tine, ...)`
    let (file, span) = a.declared.as_ref().and_then(|d| d.at).expect("declared");
    assert_eq!(file, ENTRY);
    assert_eq!(span.start, crate::offset(&c, ENTRY, ".env(tine", 0, ".env(".len()));
}

#[test]
fn a_step_name_lists_the_steps_still_open() {
    let c = fm();
    let a = at(&c, ENTRY, ".op(m, ratio: 14.0", 0, 2);
    assert_eq!(a.kind, NodeKind::Step);
    assert_eq!(a.step.as_ref().map(|s| s.name.as_str()), Some("op"));
    assert_eq!(
        text_at(&c, ENTRY, a.span),
        ".op",
        "the step's name, not the chain before it"
    );
    let steps = a
        .fits
        .iter()
        .find(|f| f.kind == FitsKind::Steps)
        .expect("the open steps");
    let names: Vec<&str> = steps.items.iter().map(|i| i.name.as_str()).collect();
    assert!(names.contains(&"op") && names.contains(&"phrase"), "{names:?}");
    assert!(
        !names.contains(&"settings"),
        "a once-only step already given is not open: {names:?}"
    );
}

#[test]
fn a_field_by_name_and_a_let_by_name() {
    let c = fm();
    let f = named(&c, "OpSpec.ratio").expect("the field");
    assert_eq!(f.kind, NodeKind::Field);
    assert_eq!(f.ty.as_deref(), Some("f64 in 0...24"));
    assert_eq!(f.range, Some((0.0, 24.0)));
    assert_eq!(
        f.declared.as_ref().map(|d| d.origin.clone()),
        Some(Origin::Package("fm".into()))
    );
    let l = named(&c, "epiano").expect("the let");
    assert_eq!(l.kind, NodeKind::Declaration(DeclKind::Let));
    assert_eq!(l.ty.as_deref(), Some("Fm"));
    assert_eq!(l.declared.as_ref().and_then(|d| d.at).map(|(f, _)| f), Some(ENTRY));
    let b = named(&c, "Fm.op").expect("the builder's field");
    assert_eq!(b.ty.as_deref(), Some("[Op: OpSpec max 8]"));
}

#[test]
fn a_param_let_has_its_unit_range_and_doc_by_name_and_where_it_is_used() {
    let c = example("lens-bench", "lens-bench.bench");
    assert!(c.ok(), "the example checks");
    let a = named(&c, "objdist").expect("the let");
    assert_eq!(a.kind, NodeKind::Declaration(DeclKind::Let));
    assert_eq!(a.unit.as_deref(), Some("mm"));
    assert_eq!(a.range, Some((150.0, 1000000.0)));
    let doc = a.doc.as_ref().expect("its doc");
    assert!(doc.text.starts_with("Object distance\n"), "{}", doc.text);
    assert_eq!(doc.of, None);
    // `.objdist(objdist)`: the argument
    let u = at(&c, ENTRY, ".objdist(objdist)", 0, ".objdist(".len());
    assert_eq!(u.kind, NodeKind::Name);
    assert_eq!(u.unit.as_deref(), Some("mm"));
    assert_eq!(u.declared.as_ref().and_then(|d| d.at).map(|(f, _)| f), Some(ENTRY));
    assert_eq!(u.step.as_ref().map(|s| s.name.as_str()), Some("objdist"));
    assert_eq!(u.slot.as_ref().map(|s| s.owner.as_str()), Some("LensBench"));
}

#[test]
fn a_surface_value_fills_a_field_of_the_packages_record() {
    let c = example("lens-bench", "lens-bench.bench");
    let a = at(&c, ENTRY, "radius: 83.6", 0, "radius: ".len());
    let slot = a.slot.as_ref().expect("a field");
    assert_eq!(slot.name, "radius");
    assert_eq!(slot.site.origin, Origin::Package("lensbench".into()));
    let step = a.step.as_ref().expect("a step");
    assert_eq!((step.owner.as_str(), step.name.as_str()), ("LensBench", "surface"));
}

#[test]
fn an_enum_case_lists_the_members_and_lands_in_the_kit() {
    let c = example("playground", "playground.bench");
    assert!(c.ok(), "the example checks");
    let a = at(&c, ENTRY, ".clock(.none)", 0, ".clock(.".len());
    assert_eq!(a.kind, NodeKind::Case);
    let members = a
        .fits
        .iter()
        .find(|f| f.kind == FitsKind::Members)
        .expect("the members");
    let names: Vec<&str> = members.items.iter().map(|i| i.name.as_str()).collect();
    assert!(names.contains(&"none") && names.contains(&"display"), "{names:?}");
    let site = a.declared.as_ref().expect("declared");
    assert_eq!(site.origin, Origin::Kit("workbench".into()));
    let (file, span) = site.at.expect("in the kit's Bench source");
    assert_eq!(text_at(&c, file, span), "none");
}

#[test]
fn a_name_from_a_data_file_lists_the_files_names_and_lands_on_its_kind() {
    let c = example("playground", "playground.bench");
    // `.language(calc)`: `Lang` is `name Lang from catalog.languages[].id`, its names a data file's
    let a = at(&c, ENTRY, ".language(calc)", 0, ".language(".len());
    let doc = a.doc.as_ref().expect("the step field's doc");
    assert_eq!(doc.text, "The starter language the run begins with.");
    let names = a
        .fits
        .iter()
        .find(|f| f.kind == FitsKind::Names)
        .expect("the kind's names");
    let list: Vec<&str> = names.items.iter().map(|i| i.name.as_str()).collect();
    assert!(
        list.contains(&"calc") && list.contains(&"lisp") && list.len() > 2,
        "{list:?}"
    );
    let site = a.declared.as_ref().expect("declared");
    assert_eq!(
        (site.name.as_str(), &site.origin),
        ("Lang", &Origin::Package("langplay".into()))
    );
}
