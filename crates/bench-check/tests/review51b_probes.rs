//! rev51b-mod: probes of commit e55c2684 (typed-name pre-pass, out paths, A074, formatter-free checks).
//! A test named `red_probe_*` is ignored: it asserts what MODULES.md says and the checker does not do.

mod common;

fn verdict(body: &str) -> String {
    let c = common::run(body);
    eprintln!(
        "VERDICT {}",
        if c.ok() { "ok".to_string() } else { common::describe(&c) }
    );
    if c.ok() { "ok".to_string() } else { common::describe(&c) }
}

const KEYS: &str = "name Key<T in f64, String, bool> shared\ntype Bag = [Key<T>: T]\n";

// ---- [typed.declaring-field] / [typed.shared] ----

/// Two fields declare one shared name with different types: `[typed.shared]` refuses the second.
#[test]
fn shared_name_two_types_refused() {
    let r = verdict(&format!(
        "{KEYS}pub builder B {{ num: [Key<f64>: f64], text: [Key<String>: String] }}\npub language B {{}}\npub let p = B().num(a, 1.5).text(a, \"x\")"
    ));
    assert_ne!(r, "ok", "a second declaration with another type must be refused");
}

/// A read before the shared name's second (wrong-typed) declaration still gets the first type, and
/// the program is refused as a whole.
#[test]
fn shared_name_two_types_read_between_refused() {
    let r = verdict(&format!(
        "{KEYS}pub builder B {{ num: [Key<f64>: f64], text: [Key<String>: String], calc: [Key<T>: (Bag) -> T] }}\npub language B {{}}\npub let p = B().text(a, \"x\").calc(c, (b) => b[a]).num(a, 1.5)"
    ));
    assert_ne!(r, "ok", "{r}");
}

/// A lambda reads a name that a later step declares with a fixed type: the read is `f64?`.
#[test]
fn read_before_declaring_step_typed() {
    let r = verdict(&format!(
        "{KEYS}pub builder B {{ num: [Key<f64>: f64], calc: [Key<T>: (Bag) -> T] }}\npub language B {{}}\npub let p = B().calc(c, (b) => unwrap(b[a], (x) => x + 1.0, else: 0.0)).num(a, 1.5)"
    ));
    assert_eq!(r, "ok", "{r}");
}

/// A name that no step declares is refused, not typed from nowhere.
#[test]
fn read_of_undeclared_name_refused() {
    let r = verdict(&format!(
        "{KEYS}pub builder B {{ num: [Key<f64>: f64], calc: [Key<T>: (Bag) -> T] }}\npub language B {{}}\npub let p = B().calc(c, (b) => unwrap(b[zz], (x) => x + 1.0, else: 0.0))"
    ));
    assert_ne!(r, "ok", "{r}");
}

/// The same name declared by a lambda-result field and a fixed field (one shared kind), the lambda
/// giving another type: refused.
#[test]
fn lambda_result_type_conflicts_with_fixed_declaration() {
    let r = verdict(&format!(
        "{KEYS}pub builder B {{ num: [Key<f64>: f64], calc: [Key<T>: (Bag) -> T] }}\npub language B {{}}\npub let p = B().num(a, 1.5).calc(a, (b) => \"x\")"
    ));
    assert_ne!(r, "ok", "{r}");
}

/// The fixed declaration comes after the lambda one with a different type.
#[test]
fn lambda_then_fixed_conflict() {
    let r = verdict(&format!(
        "{KEYS}pub builder B {{ num: [Key<f64>: f64], calc: [Key<T>: (Bag) -> T] }}\npub language B {{}}\npub let p = B().calc(a, (b) => \"x\").num(a, 1.5)"
    ));
    assert_ne!(r, "ok", "{r}");
}

/// A name declared in a nested chain, read by the outer chain's lambda.
#[test]
fn nested_builder_name_read_outside() {
    let r = verdict(&format!(
        "{KEYS}pub builder C {{ num: [Key<f64>: f64] }}\npub language C {{}}\npub builder B {{ calc: [Key<T>: (Bag) -> T] }}\npub language B {{}}\nfn mk() -> C {{ return C().num(a, 1.5) }}\npub let p = B().calc(c, (b) => unwrap(b[a], (x) => x + 1.0, else: 0.0))"
    ));
    assert_ne!(r, "ok", "{r}");
}

/// A name the typed pre-pass noted in one Program must not type a read in the next Program.
#[test]
fn prepass_types_do_not_leak_between_programs() {
    let r = verdict(&format!(
        "{KEYS}pub builder B {{ num: [Key<f64>: f64], text: [Key<String>: String], calc: [Key<T>: (Bag) -> T] }}\npub language B {{}}\npub let p = B().num(a, 1.5)\npub let q = B().text(a, \"x\").calc(c, (b) => unwrap(b[a], (x) => x + \"!\", else: \"\"))"
    ));
    assert_eq!(r, "ok", "{r}");
}

// ---- A074 ([decide.partial-builder]) ----

const PB: &str = "name Op\npub builder B { title: String, note: String?, gain: f64 = 0.5, op: [new Op] }\npub language B {}\npub let base = B().title(\"t\")\n";

/// The spelling-based chain-name set takes a lambda parameter named like the step's first parameter
/// for the chain so far: reading a finished builder through it is refused (A074) though the
/// spec only refuses a read of the chain so far.
#[test]
#[ignore = "red probe: 0VskFB"]
fn red_probe_a074_lambda_param_shadowing_chain_name() {
    let r = verdict(&format!(
        "{PB}fn like(p: B) -> B {{ let ts = [base].map((p) => p.title)\n return p.with(note: ts[0]) }}\npub let q = B().title(\"t\").like()"
    ));
    assert_eq!(r, "ok", "{r}");
}

/// Same through a `let` of the chain name rebound to a finished builder later.
#[test]
#[ignore = "red probe: 0VskFB"]
fn red_probe_a074_let_name_rebound() {
    let r = verdict(&format!(
        "{PB}fn like(p: B) -> B {{ let q = p\n if true {{\n let q = base\n return p.with(note: q.title)\n }}\n return q }}\npub let q = B().title(\"t\").like()"
    ));
    assert_eq!(r, "ok", "{r}");
}

/// A direct read on a derived value of the chain so far is not seen (the documented hole): it
/// reaches build as an unset trap, not a check error.
#[test]
fn a074_direct_read_baseline_refused() {
    let r = verdict(&format!(
        "{PB}fn like(p: B) -> B {{ return p.with(note: p.title) }}\npub let q = B().like().title(\"t\")"
    ));
    assert!(r.contains("A074"), "{r}");
}

#[test]
fn a074_with_then_read_not_seen() {
    let r = verdict(&format!(
        "{PB}fn like(p: B) -> B {{ return p.with(gain: 1.0).with(note: p.with(gain: 2.0).title) }}\npub let q = B().like().title(\"t\")"
    ));
    eprintln!("a074_with_then_read_not_seen: {r}");
}

/// A function defined before the Program that calls it as a step is still checked as a step.
#[test]
fn a074_order_independent() {
    let r = verdict(
        "name Op\npub builder B { title: String, gain: f64 = 0.5 }\npub language B {}\nfn like(p: B) -> B { return p.with(gain: f64(p.title.chars.count)) }\npub let q = B().like().title(\"t\")",
    );
    assert!(r.contains("A074"), "{r}");
    let r = verdict(
        "name Op\npub builder B { title: String, gain: f64 = 0.5 }\npub language B {}\npub let q = B().like().title(\"t\")\nfn like(p: B) -> B { return p.with(gain: f64(p.title.chars.count)) }",
    );
    assert!(r.contains("A074"), "{r}");
}

// ---- out paths ----

/// A module whose state has the given extra record text and `out` fields; `step_body` is the body of `step`.
fn module(records: &str, st_fields: &str, step_body: &str) -> String {
    format!(
        "{records}\nrecord St {{ {st_fields} }}\npub builder B {{ t: [int] }}\npub language B {{\n  fn init(p: B) -> St {{ return mk() }}\n  fn step(st: inout St, p: B) {{ {step_body} }}\n}}\npub let p = B().t(1)"
    )
}

const REC: &str = "record Osc { level: f64, opt: f64? }\nrecord Wrap { o: Osc?, l: [Osc], t: (int, Osc) }\nfn mk() -> St { return St(osc: Osc(level: 0.5, opt: none), n: 0) }\nfn bump(x: inout f64) { x += 1.0 }";

#[test]
fn out_path_ok_baseline() {
    let r = verdict(&module(
        REC,
        "osc: Osc, n: int, out gain = osc.level, out maybe = osc.opt",
        "st.n += 1",
    ));
    assert_eq!(r, "ok", "{r}");
}

#[test]
fn out_path_through_optional_list_tuple_refused() {
    for path in ["w.o.level", "w.l.level", "w.t.level"] {
        let r = verdict(
            &module(REC, &format!("w: Wrap, n: int, out x = {path}"), "st.n += 1").replace(
                "St(osc: Osc(level: 0.5, opt: none), n: 0)",
                "St(w: Wrap(o: none, l: [], t: (1, Osc(level: 0.5, opt: none))), n: 0)",
            ),
        );
        assert_ne!(r, "ok", "{path}: {r}");
    }
}

#[test]
fn out_path_through_out_field_and_self_refused() {
    for f in [
        "osc: Osc, n: int, out a = osc.level, out b = a",
        "osc: Osc, n: int, out a = a",
        "osc: Osc, n: int, out a = n.x",
    ] {
        let r = verdict(&module(REC, f, "st.n += 1"));
        assert_ne!(r, "ok", "{f}: {r}");
    }
}

#[test]
fn derived_writes_refused() {
    for body in [
        "st.gain = 1.0",
        "st.gain += 1.0",
        "bump(&st.gain)",
        "st = st.with(gain: 1.0)",
        "st.osc.level += 1.0\n st.gain -= 2.0",
    ] {
        let r = verdict(&module(REC, "osc: Osc, n: int, out gain = osc.level", body));
        assert!(r.contains("A072"), "{body}: {r}");
    }
}

/// A write through the path's own record (not the derived field) stays legal.
#[test]
fn write_to_path_target_ok() {
    let r = verdict(&module(
        REC,
        "osc: Osc, n: int, out gain = osc.level",
        "bump(&st.osc.level)\n st.osc.level = 2.0",
    ));
    assert_eq!(r, "ok", "{r}");
}

/// A derived field read through an `inout` of the *state* passed on, then written by a callee that
/// takes the field: still refused.
#[test]
fn derived_write_via_helper_on_state_refused() {
    let r = verdict(&format!(
        "{}\nfn helper(s: inout St) {{ s.gain = 3.0 }}",
        module(REC, "osc: Osc, n: int, out gain = osc.level", "helper(&st)")
    ));
    assert!(r.contains("A072"), "{r}");
}

/// A destructuring or swap of a derived field: `swapAt` cannot reach it, but a tuple assignment might.
#[test]
fn derived_write_via_loop_var_or_for_refused() {
    let r = verdict(&format!(
        "{}\nfn helper(l: inout [St]) {{ for i in 0..<l.count {{ l[i].gain = 3.0 }} }}",
        module(REC, "osc: Osc, n: int, out gain = osc.level", "st.n += 1")
    ));
    assert!(r.contains("A072"), "{r}");
}

/// `out` in a record that is no state, and `out` twice with one name.
#[test]
fn out_outside_state_and_duplicates_refused() {
    let r = verdict(&format!(
        "{}\nrecord Other {{ osc: Osc, out g = osc.level }}",
        module(REC, "osc: Osc, n: int, out gain = osc.level", "st.n += 1")
    ));
    assert_ne!(r, "ok", "{r}");
    let r = verdict(&module(
        REC,
        "osc: Osc, n: int, out gain = osc.level, out gain = osc.level",
        "st.n += 1",
    ));
    assert_ne!(r, "ok", "{r}");
}

/// Mutually recursive records: a path into a record that holds the state back.
#[test]
fn out_path_through_recursive_record_does_not_hang() {
    let recs = "record Inner { back: St?, v: int }\nfn mk() -> St { return St(inner: Inner(back: none, v: 1), n: 0) }";
    let r = verdict(&module(recs, "inner: Inner, n: int, out v = inner.v", "st.n += 1"));
    assert_eq!(r, "ok", "{r}");
    let r = verdict(&module(recs, "inner: Inner, n: int, out v = inner.back.v", "st.n += 1"));
    assert_ne!(r, "ok", "{r}");
}
