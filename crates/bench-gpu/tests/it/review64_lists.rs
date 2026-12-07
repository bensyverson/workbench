//! Review 64 probes of the trap proof's list index (`<xs>[<i>]` in `for <i> in <a> ..< <xs>.count`): each program
//! either must stay refused (a way the index could trap) or must still lower (a valid use).

use bench_check::check_source;
use bench_gpu::*;
use bench_ir::lower as lower_ir;

#[derive(Debug, PartialEq)]
enum Out {
    Rejected(String),
    Refused(Vec<Code>),
    Lowered,
}

fn verdict(helpers: &str, body: &str) -> Out {
    let text = format!(
        "bench 1\nrecord D {{ r: f32 }}\n{helpers}\nfn p(uv: vec2f) -> vec4f {{\n{body}\n  return vec4f(s, 0.0, 0.0, 1.0)\n}}\n"
    );
    let c = check_source(&text);
    if !c.ok() {
        return Out::Rejected(format!("{:?}", c.diagnostics));
    }
    let prog = lower_ir(&c, &["p"]).expect("lowers");
    let b = crate::common::Built { text, prog };
    match lower(&b.prog, b.entry("p", 0)) {
        Ok(_) => Out::Lowered,
        Err(Failure::Refused(r)) => Out::Refused(r.iter().map(|n| n.code).collect()),
        Err(e) => panic!("{e:?}"),
    }
}

const MK: &str = "fn mk() -> [D max 4] { return [D(r: 1.0), D(r: 2.0)] }\n";

fn refused_r007(helpers: &str, body: &str) {
    let o = verdict(&format!("{MK}{helpers}"), body);
    match &o {
        Out::Refused(c) if c.contains(&Code::R007) => {}
        _ => panic!("expected R007, got {o:?}\n{body}"),
    }
}

fn lowers(helpers: &str, body: &str) {
    let o = verdict(&format!("{MK}{helpers}"), body);
    assert_eq!(o, Out::Lowered, "{body}");
}

#[test]
fn list_index_refused_when_the_list_is_changed_through_inout() {
    refused_r007(
        "fn clear(xs: inout [D max 4]) { xs = [] }\n",
        "  var ds = mk()\n  var s: f32 = 0.0\n  for i in 0 ..< ds.count {\n    clear(&ds)\n    s += ds[i].r\n  }",
    );
}

#[test]
fn list_index_refused_when_the_list_is_pushed_or_truncated() {
    refused_r007(
        "",
        "  var ds = mk()\n  var s: f32 = 0.0\n  for i in 0 ..< ds.count {\n    ds.truncate(0)\n    s += ds[i].r\n  }",
    );
    refused_r007(
        "",
        "  var ds = mk()\n  var s: f32 = 0.0\n  for i in 0 ..< ds.count {\n    ds.removeLast()\n    s += ds[i].r\n  }",
    );
}

#[test]
fn list_index_refused_when_a_field_path_of_the_list_is_set() {
    refused_r007(
        "",
        "  var ds = mk()\n  var s: f32 = 0.0\n  for i in 0 ..< ds.count {\n    ds[0].r = 3.0\n    s += ds[i].r\n  }",
    );
}

#[test]
fn list_index_refused_through_shadowing() {
    refused_r007(
        "",
        "  let ds = mk()\n  var s: f32 = 0.0\n  for i in 0 ..< ds.count {\n    let ds = [D(r: 1.0)]\n    s += ds[i].r\n  }",
    );
    refused_r007(
        "",
        "  let ds = mk()\n  var s: f32 = 0.0\n  if true {\n    let ds: [D max 4] = []\n    for i in 0 ..< ds.count { s += ds[i].r }\n  }\n  for j in 0 ..< ds.count { s += ds[j].r }\n  for k in 0 ..< 2 { s += ds[k].r }",
    );
}

#[test]
fn list_index_refused_for_a_match_binder_that_rebinds() {
    refused_r007(
        "union U { a(xs: [D max 4]), b }\n",
        "  let ds = mk()\n  let u = U.a(xs: [])\n  var s: f32 = 0.0\n  for i in 0 ..< ds.count {\n    match u {\n      .a(ds) => { s += ds[i].r }\n      .b => { s += 1.0 }\n    }\n  }",
    );
}

#[test]
fn list_index_refused_for_counter_plus_something() {
    refused_r007(
        "",
        "  let ds = mk()\n  var s: f32 = 0.0\n  for i in 0 ..< ds.count { s += ds[i + 1].r }",
    );
    refused_r007(
        "",
        "  let ds = mk()\n  var s: f32 = 0.0\n  for i in 0 ..< ds.count { s += ds[i * 2].r }",
    );
    refused_r007(
        "",
        "  let ds = mk()\n  var s: f32 = 0.0\n  for i in 0 ..< ds.count - 1 + 1 { s += ds[i].r }",
    );
}

#[test]
fn list_index_refused_for_a_start_that_may_be_negative() {
    refused_r007(
        "fn f(n: int) -> f32 { let ds = mk()\n var s: f32 = 0.0\n for i in n ..< ds.count { s += ds[i].r }\n return s }\n",
        "  let s = f(2)",
    );
}

#[test]
fn list_index_refused_when_the_end_is_another_list() {
    refused_r007(
        "",
        "  let ds = mk()\n  let es: [D max 4] = [D(r: 1.0)]\n  var s: f32 = 0.0\n  for i in 0 ..< es.count { s += ds[i].r }",
    );
}

#[test]
fn list_index_refused_with_a_closure_over_the_list() {
    refused_r007(
        "",
        "  var ds = mk()\n  let f = () -> int => ds.count\n  var s: f32 = 0.0\n  for i in 0 ..< f() { s += ds[i].r }",
    );
}

#[test]
fn list_index_refused_when_the_counter_is_set_or_changed() {
    refused_r007(
        "",
        "  let ds = mk()\n  var s: f32 = 0.0\n  for i in 0 ..< ds.count {\n    var j = i\n    j += 5\n    s += ds[j].r\n  }",
    );
}

#[test]
fn list_index_lowers_for_valid_forms() {
    lowers(
        "",
        "  let ds = mk()\n  var s: f32 = 0.0\n  for i in 0 ..< ds.count { for j in 0 ..< ds.count { s += ds[i].r * ds[j].r } }",
    );
    lowers(
        "fn sum(xs: [D max 4]) -> f32 { var s: f32 = 0.0\n for i in 0 ..< xs.count { s += xs[i].r }\n return s }\n",
        "  var s = sum(mk())",
    );
    lowers(
        "",
        "  let ds = mk()\n  var s: f32 = 0.0\n  for i in 1 ..< ds.count { s += ds[i].r }",
    );
}
