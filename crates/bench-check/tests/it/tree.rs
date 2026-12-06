//! The shape of the checked tree: what the interpreter and the flow pass read without
//! re-deriving anything.

use crate::common;

use bench_check::visit::{Visitor, walk_file};
use bench_check::*;
use bench_syntax::ast::*;
use common::*;

/// All expressions of the entry file, in walk order, with their syntax and checked info.
fn exprs(c: &Checked) -> Vec<(ExprId, ExprKind, ExprInfo)> {
    struct V<'a>(&'a CheckedFile, Vec<(ExprId, ExprKind, ExprInfo)>);
    impl Visitor for V<'_> {
        fn expr(&mut self, id: ExprId) {
            self.1.push((
                id,
                self.0.parsed.ast[id].kind.clone(),
                self.0.expr(id).cloned().expect("typed"),
            ));
        }
    }
    let file = c.file(FileId(0));
    let mut v = V(file, Vec::new());
    walk_file(&file.parsed, &mut v);
    v.1
}

#[test]
fn every_expression_has_a_type_and_a_resolution() {
    let c = accepts(
        "record P { x: int, y: int = 7 }\nfn g(a: int, b: int = 2) -> int { return a + b }\nfn f(xs: [int]) -> int {\nlet p = P(x: 1)\nlet n = g(1) + xs.count\nreturn n + p.y\n}",
    );
    let all = exprs(&c);
    assert!(all.len() > 10);
    assert!(all.iter().all(|(_, _, i)| i.ty != ty::ERROR));
}

#[test]
fn declarations_resolve_their_types() {
    let c = accepts(
        "record P { x: int, y: int = 7, z: int? }\nenum E { a, b }\nunion U { c(n: int), d }\ntype T = [P]\nlet K: T = []\nfn g<A>(xs: [A], n: int = 2) -> A? fails E { return none }",
    );
    let d = &c.file(FileId(0)).decls;
    match &d[0] {
        DeclInfo::Record { fields } => {
            assert_eq!(
                fields.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(),
                ["x", "y", "z"]
            );
            assert!(fields[1].default.is_some() && fields[0].default.is_none());
            assert_eq!(c.types.show(fields[2].ty), "int?");
        }
        other => panic!("{other:?}"),
    }
    assert!(matches!(&d[1], DeclInfo::Enum { members } if members == &["a", "b"]));
    assert!(matches!(&d[2], DeclInfo::Union { cases } if cases.len() == 2 && cases[0].fields.len() == 1));
    match &d[3] {
        DeclInfo::Alias { ty } => assert_eq!(c.types.show(*ty), "[P]"),
        other => panic!("{other:?}"),
    }
    assert!(matches!(&d[4], DeclInfo::Const { ty } if c.types.show(*ty) == "[P]"));
    match &d[5] {
        DeclInfo::Fn(sig) => {
            assert_eq!(sig.type_params.len(), 1);
            assert_eq!(sig.params.len(), 2);
            assert!(sig.params[1].has_default);
            assert_eq!(c.types.show(sig.ret), "A?");
            assert!(matches!(sig.fails, Fails::Of(_)));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn types_are_interned_and_nominal() {
    let c = accepts("record A { x: int }\nrecord B { x: int }\nfn f(a: A, b: B, xs: [int], ys: [int]) {}");
    let DeclInfo::Fn(sig) = &c.file(FileId(0)).decls[2] else {
        panic!()
    };
    assert_ne!(sig.params[0].ty, sig.params[1].ty, "records are nominal");
    assert_eq!(sig.params[2].ty, sig.params[3].ty, "equal structural types are one id");
}

#[test]
fn record_make_lists_fields_in_written_order() {
    let c = accepts("record P { x: int, y: int = 7, z: int? }\nfn f() -> P { return P(y: 1, x: 2) }");
    let all = exprs(&c);
    let make = all
        .iter()
        .find_map(|(_, _, i)| match &i.res {
            Res::Make(m) => Some(m.clone()),
            _ => None,
        })
        .expect("a make");
    assert_eq!(
        make.fields.iter().map(|(i, _)| *i).collect::<Vec<_>>(),
        [1, 0],
        "y then x, as written; z is left to its default"
    );
}

#[test]
fn locals_are_numbered_per_declaration_and_every_use_names_its_local() {
    let c = accepts("fn f(a: int) -> int {\nlet b = a + 1\nvar c = b\nc += 1\nreturn c\n}");
    let file = c.file(FileId(0));
    let names: Vec<(&str, LocalKind)> = file.bodies[0]
        .locals
        .iter()
        .map(|l| (l.name.as_str(), l.kind))
        .collect();
    assert_eq!(
        names,
        [("a", LocalKind::Param), ("b", LocalKind::Let), ("c", LocalKind::Var)]
    );
    let uses: Vec<LocalId> = exprs(&c)
        .into_iter()
        .filter_map(|(_, _, i)| match i.res {
            Res::Local(l) => Some(l),
            _ => None,
        })
        .collect();
    assert_eq!(uses, [LocalId(0), LocalId(1), LocalId(2), LocalId(2)]);
}

#[test]
fn let_and_for_statements_list_their_locals() {
    let c = accepts("fn f(m: [String: int]) {\nlet (p, q) = (1, \"a\")\nfor (k, v) in m { }\nfor i in 0 ..< 3 { }\n}");
    let file = c.file(FileId(0));
    let mut infos = Vec::new();
    struct V<'a>(&'a CheckedFile, &'a mut Vec<StmtInfo>);
    impl Visitor for V<'_> {
        fn stmt(&mut self, id: StmtId) {
            if let Some(i) = self.0.stmt(id) {
                self.1.push(i.clone());
            }
        }
    }
    walk_file(&file.parsed, &mut V(file, &mut infos));
    assert!(matches!(&infos[0], StmtInfo::Let(l) if l.len() == 2));
    assert!(matches!(&infos[1], StmtInfo::For { locals, source: ForSource::Map } if locals.len() == 2));
    assert!(matches!(&infos[2], StmtInfo::For { locals, source: ForSource::Range } if locals.len() == 1));
}

#[test]
fn patterns_resolve_cases_and_bind_by_field() {
    let c =
        accepts("union U { a(x: int, y: int), b }\nfn f(u: U) -> int {\nreturn match u {\n.a(y) => y\n.b => 0\n}\n}");
    let file = c.file(FileId(0));
    let mut pats = Vec::new();
    struct V<'a>(&'a CheckedFile, &'a mut Vec<PatInfo>);
    impl Visitor for V<'_> {
        fn pattern(&mut self, id: PatternId) {
            self.1.push(self.0.pattern(id).cloned().expect("typed"));
        }
    }
    walk_file(&file.parsed, &mut V(file, &mut pats));
    assert!(
        matches!(&pats[0], PatInfo::Case { index: 0, binders, .. } if binders.len() == 1 && binders[0].0 == 1),
        "y is field 1: {pats:?}"
    );
    assert!(matches!(&pats[1], PatInfo::Case { index: 1, binders, .. } if binders.is_empty()));
}

#[test]
fn optional_chain_links_are_marked_short() {
    let c = accepts("record R { name: String }\nfn f(r: R?) { let n = r?.name.trim() }");
    let all = exprs(&c);
    let shorts = all.iter().filter(|(_, _, i)| i.short).count();
    assert!(
        shorts >= 2,
        "`?.name` and the `.trim()` after it give none when r is none"
    );
    assert!(
        all.iter()
            .filter(|(_, _, i)| i.short)
            .all(|(_, _, i)| c.types.optional_inner(i.ty).is_some())
    );
}

#[test]
fn imports_resolve_to_the_declaring_file() {
    let m = MemorySources::new().with_file("lib.bench", "bench 1\npub fn double(x: int) -> int { return x * 2 }\n");
    let c = check(
        "main.bench",
        "bench 1\nuse \"lib.bench\" { double as twice }\nfn f() -> int { return twice(2) }\n",
        &m,
    );
    assert!(c.ok());
    let all = exprs(&c);
    let target = all.iter().find_map(|(_, _, i)| match &i.res {
        Res::Call(call) => Some(call.target.clone()),
        _ => None,
    });
    assert_eq!(
        target,
        Some(CallTarget::Fn(DeclRef {
            file: FileId(1),
            index: 0
        }))
    );
}

#[test]
fn a_parameter_default_is_on_the_function_and_the_call_lists_only_what_it_gave() {
    let c = accepts("fn g(a: int, b: int = 2) -> int { return a + b }\nfn f() -> int { return g(1) }");
    let DeclInfo::Fn(sig) = &c.file(FileId(0)).decls[0] else {
        panic!()
    };
    assert!(sig.params[1].default.is_some());
    let all = exprs(&c);
    let call = all
        .iter()
        .find_map(|(_, _, i)| match &i.res {
            Res::Call(call) => Some(call.clone()),
            _ => None,
        })
        .expect("a call");
    assert_eq!(call.args.len(), 1);
}

#[test]
fn generic_calls_record_their_type_arguments() {
    let c = accepts("fn f(xs: [int]) { let ys = xs.map((v) => f64(v)) }");
    let all = exprs(&c);
    let call = all
        .iter()
        .find_map(|(_, _, i)| match &i.res {
            Res::Call(call) if matches!(call.target, CallTarget::Core(_)) => Some(call.clone()),
            _ => None,
        })
        .expect("map");
    let shown: Vec<String> = call.type_args.iter().map(|t| c.types.show(*t)).collect();
    assert_eq!(shown, ["int", "f64"]);
}

#[test]
fn a_file_with_a_parse_error_is_not_checked() {
    let c = run("fn f( {");
    assert!(c.codes().iter().any(|x| x.starts_with('E')));
    assert!(
        !c.codes().iter().any(|x| x.starts_with('A')),
        "no checker findings on a tree that failed to parse: {:?}",
        c.codes()
    );
}

#[test]
fn diagnostics_are_sorted_and_carry_their_file() {
    let m = MemorySources::new().with_file("lib.bench", "bench 1\npub fn g() -> int { return \"x\" }\n");
    let c = check(
        "main.bench",
        "bench 1\nuse \"lib.bench\" { g }\nfn f() -> int { return \"y\" }\n",
        &m,
    );
    let files: Vec<FileId> = c.diagnostics.iter().map(|d| d.file).collect();
    assert_eq!(files, vec![FileId(0), FileId(1)]);
}

#[test]
fn the_core_is_the_last_file() {
    let c = accepts("fn f() {}");
    assert_eq!(c.core_file, FileId(1));
    assert_eq!(c.file(c.core_file).path, CORE_PATH);
    assert!(c.file(c.core_file).parsed.ok(), "the core source parses clean");
    let DeclInfo::Fn(_) = c
        .file(c.core_file)
        .decls
        .iter()
        .find(|d| matches!(d, DeclInfo::Fn(_)))
        .expect("a core fn")
    else {
        panic!()
    };
}

#[test]
fn every_core_declaration_resolves() {
    let c = accepts("fn f() {}");
    let core = c.file(c.core_file);
    assert!(
        core.decls.iter().all(|d| !matches!(d, DeclInfo::Invalid)),
        "a core signature failed to resolve"
    );
    assert!(core.decls.len() > 100, "{} core declarations", core.decls.len());
}
