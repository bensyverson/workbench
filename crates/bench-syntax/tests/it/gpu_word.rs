//! `gpu` before a function type (`[settle.mod-words]`, `[decide.gpu]`): a word only there, wherever
//! a function type is written. The checker's side is in bench-check's `gpu_type.rs`.

use bench_syntax::ast::*;
use bench_syntax::format::format;
use bench_syntax::parse;

fn parsed(body: &str) -> bench_syntax::Parsed {
    let src = format!("bench 1\n{body}\n");
    let p = parse(&src);
    assert!(p.ok(), "{body:?}: {:?}", p.diagnostics);
    p
}

fn codes(body: &str) -> Vec<String> {
    let src = format!("bench 1\n{body}\n");
    parse(&src).diagnostics.iter().map(|d| d.code.clone()).collect()
}

fn roundtrips(body: &str) -> String {
    let src = format!("bench 1\n{body}\n");
    let once = format(&src).unwrap_or_else(|e| panic!("{body:?} did not format: {e:?}"));
    assert_eq!(once, format(&once).unwrap(), "not idempotent on {body:?}");
    assert!(parse(&once).ok(), "{once:?}");
    once
}

/// Every function type of the file, with its `gpu` flag.
fn gpu_flags(p: &bench_syntax::Parsed) -> Vec<bool> {
    p.ast
        .types
        .iter()
        .filter_map(|t| match &t.kind {
            TypeKind::Func { gpu, .. } => Some(*gpu),
            _ => None,
        })
        .collect()
}

#[test]
fn gpu_marks_a_function_type_in_a_builder_field() {
    let p = parsed("builder B { pixel: gpu (vec2f) -> vec4f, plain: (int) -> int }");
    assert_eq!(gpu_flags(&p), [true, false]);
}

#[test]
fn gpu_marks_a_function_type_in_a_union_case_field() {
    let p = parsed("union Node { surface(shade: gpu (vec2f) -> vec4f), empty }");
    assert_eq!(gpu_flags(&p), [true]);
}

#[test]
fn gpu_marks_a_function_type_in_a_parameter() {
    let p = parsed("fn show(f: gpu (vec2f) -> vec4f, g: (int) -> int) -> int { return 0 }");
    assert_eq!(gpu_flags(&p), [true, false]);
}

#[test]
fn gpu_marks_a_function_type_inside_other_types() {
    let p = parsed("builder B { a: [gpu (vec2f) -> vec4f max 4], b: gpu (int) -> int fails }");
    assert_eq!(gpu_flags(&p), [true, true]);
}

#[test]
fn gpu_is_a_word_only_before_a_function_type() {
    parsed("let gpu = 1\nfn f(gpu: int) -> int { return gpu + 1 }\nrecord R { gpu: int }");
    parsed("record Gpu { gpu: int }\nfn g(x: Gpu) -> int { return x.gpu }");
    assert!(codes("fn f(x: gpu int) -> int { return 0 }").contains(&"E001".to_string()));
    assert!(codes("fn f(x: gpu (int, int)) -> int { return 0 }").contains(&"E001".to_string()));
    assert!(codes("fn f(x: gpu (int)) -> int { return 0 }").contains(&"E001".to_string()));
}

#[test]
fn the_formatter_keeps_the_word() {
    let out = roundtrips("builder B { pixel: gpu (vec2f) -> vec4f }");
    assert!(out.contains("gpu (vec2f) -> vec4f"), "{out}");
}
