//! The `wb` binary run on real files: stdout, stderr and the house exit codes.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const WB: &str = env!("CARGO_BIN_EXE_wb");

fn legs() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/bench-lang-trial/legs")
}

fn wb(args: &[&str]) -> Output {
    Command::new(WB).args(args).output().expect("run wb")
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}
fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}
fn code(o: &Output) -> i32 {
    o.status.code().expect("exit code")
}

/// A scratch file in the target directory.
fn temp(name: &str, text: &str) -> String {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-cli-tests");
    std::fs::create_dir_all(&dir).expect("mkdir");
    let p = dir.join(name);
    std::fs::write(&p, text).expect("write");
    p.to_string_lossy().into_owned()
}

fn leg(rel: &str) -> String {
    legs().join(rel).to_string_lossy().into_owned()
}

// ---- primers and usage ----

#[test]
fn a_bare_invocation_is_a_primer_not_an_error() {
    let o = wb(&[]);
    assert_eq!(code(&o), 0);
    assert!(out(&o).contains("wb bench"), "{}", out(&o));
    let o = wb(&["bench"]);
    assert_eq!(code(&o), 0);
    assert!(out(&o).contains("wb bench check") && out(&o).contains("wb bench run"));
}

#[test]
fn help_has_no_preconditions_and_shows_an_example() {
    for args in [&["bench", "check", "--help"][..], &["bench", "run", "--help"][..]] {
        let o = wb(args);
        assert_eq!(code(&o), 0);
        assert!(out(&o).contains("example"), "{}", out(&o));
    }
}

#[test]
fn an_unknown_verb_is_a_usage_error_that_names_the_next_command() {
    let o = wb(&["bench", "chek", "x.bench"]);
    assert_eq!(code(&o), 2);
    assert!(err(&o).contains("check"), "{}", err(&o));
    assert!(err(&o).contains("wb bench"), "{}", err(&o));
    let o = wb(&["frobnicate"]);
    assert_eq!(code(&o), 2);
}

#[test]
fn a_missing_argument_is_a_usage_error() {
    assert_eq!(code(&wb(&["bench", "check"])), 2);
    assert_eq!(code(&wb(&["bench", "run", "x.bench"])), 2);
}

// ---- check ----

#[test]
fn check_passes_the_corpus_files_that_check_clean() {
    for rel in [
        "round6/optics-haiku/optics.bench",
        "round6/optics-sonnet/optics.bench",
        "round7/optics-haiku/optics.bench",
        "round7/optics-sonnet/optics.bench",
        "round4/bench-sonnet/calc.bench",
    ] {
        let o = wb(&["bench", "check", &leg(rel)]);
        assert_eq!(code(&o), 0, "{rel}: {}{}", out(&o), err(&o));
        // A leg is a record, never edited: it may carry advice (a warning row ahead of the `ok`).
        assert!(
            out(&o).lines().last().is_some_and(|l| l.starts_with("ok ")),
            "{}",
            out(&o)
        );
    }
}

#[test]
fn check_refuses_peg_with_its_codes_lines_and_a_tip() {
    let o = wb(&["bench", "check", &leg("round5/bench-haiku/peg.bench")]);
    assert_eq!(code(&o), 1);
    let s = out(&o);
    // A037 left this leg when `[case.one-field-binder]` accepted its `.ref(name)` arms.
    assert!(s.contains("A007"), "{s}");
    assert!(s.contains("peg.bench:7:"), "{s}");
    assert!(s.contains("tip:") || s.contains("finding"), "{s}");
}

#[test]
fn check_json_is_the_machine_shape() {
    let o = wb(&["bench", "check", "--json", &leg("round5/bench-haiku/peg.bench")]);
    assert_eq!(code(&o), 1);
    let v = wb_base_parse(&out(&o));
    assert!(v.contains("\"diagnostics\":[{"), "{v}");
    assert!(v.contains("\"code\":\"A007\""), "{v}");
    assert!(v.contains("\"ok\":false"), "{v}");
    let ok = wb(&["bench", "check", "--json", &leg("round4/bench-sonnet/calc.bench")]);
    assert_eq!(code(&ok), 0);
    assert_eq!(out(&ok).trim(), "{\"diagnostics\":[],\"ok\":true}");
}

/// The text of a JSON answer, trimmed (the shape is checked by substring, so no parser here).
fn wb_base_parse(s: &str) -> String {
    s.trim().to_string()
}

#[test]
fn check_of_a_missing_file_is_a_target_failure_with_a_remedy() {
    let o = wb(&["bench", "check", "nope/missing.bench"]);
    assert_eq!(code(&o), 4);
    assert!(err(&o).contains("nope/missing.bench"), "{}", err(&o));
    assert!(err(&o).contains("wb bench"), "{}", err(&o));
}

#[test]
fn check_follows_imports_on_disk() {
    let lib = temp("lib.bench", "bench 1\npub fn inc(x: int) -> int { return x + 1 }\n");
    assert!(Path::new(&lib).exists());
    let main = temp(
        "usesLib.bench",
        "bench 1\nuse \"lib.bench\" { inc }\nfn main() -> int { return inc(1) }\n",
    );
    let o = wb(&["bench", "check", &main]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    let bad = temp(
        "usesMissing.bench",
        "bench 1\nuse \"absent.bench\" { inc }\nfn main() -> int { return inc(1) }\n",
    );
    let o = wb(&["bench", "check", &bad]);
    assert_eq!(code(&o), 1);
    assert!(out(&o).contains("A005"), "{}", out(&o));
}

// ---- run ----

#[test]
fn run_calls_an_optics_function_with_json_arguments() {
    let o = wb(&[
        "bench",
        "run",
        &leg("round7/optics-sonnet/optics.bench"),
        "sag",
        "[50.0, 10.0]",
    ]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    // r - sign(r) * sqrt(max(0, r * r - y * y)), with the same operations.
    let want = 50.0f64 - 1.0 * (0.0f64.max(50.0 * 50.0 - 10.0 * 10.0)).sqrt();
    assert_eq!(out(&o).trim(), format!("{want}"));
}

#[test]
fn run_gives_f64_results_bit_for_bit() {
    let o = wb(&[
        "bench",
        "run",
        &leg("round7/optics-sonnet/optics.bench"),
        "indices",
        "[1.5168, 64.17]",
    ]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    let (nd, vd) = (1.5168f64, 64.17f64);
    let delta = (nd - 1.0) / vd;
    let want = [nd + 0.69 * delta, nd, nd - (1.0 - 0.69) * delta];
    let text = format!("[{},{},{}]", want[0], want[1], want[2]);
    assert_eq!(out(&o).trim(), text);
}

#[test]
fn run_returns_a_record_as_an_object() {
    let o = wb(&[
        "bench",
        "run",
        &leg("round7/optics-sonnet/optics.bench"),
        "codeIndex",
        "[\"517642\"]",
    ]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    assert_eq!(out(&o).trim(), "{\"nd\":1.517,\"vd\":64.2}");
}

#[test]
fn run_with_no_arguments_calls_a_function_that_takes_none() {
    let f = temp("noargs.bench", "bench 1\nfn main() -> int { return 6 * 7 }\n");
    let o = wb(&["bench", "run", &f, "main"]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    assert_eq!(out(&o).trim(), "42");
}

#[test]
fn run_shows_a_failure_value_on_stdout_with_exit_1() {
    let f = temp(
        "fails.bench",
        "bench 1\nfn half(x: int) -> int fails { if x % 2 != 0 { fail(\"odd\") }\nreturn x / 2 }\n",
    );
    let o = wb(&["bench", "run", &f, "half", "[3]"]);
    assert_eq!(code(&o), 1);
    assert_eq!(out(&o).trim(), "{\"failed\":\"odd\"}");
    let ok = wb(&["bench", "run", &f, "half", "[4]"]);
    assert_eq!(code(&ok), 0);
    assert_eq!(out(&ok).trim(), "2");
}

#[test]
fn run_reports_a_trap_with_its_code_and_place() {
    let f = temp("traps.bench", "bench 1\nfn bad(z: int) -> int { return 10 / z }\n");
    let o = wb(&["bench", "run", &f, "bad", "[0]"]);
    assert_eq!(code(&o), 1);
    assert_eq!(out(&o), "");
    let e = err(&o);
    assert!(e.contains("division-by-zero") && e.contains("traps.bench:2:"), "{e}");
}

// ---- --engine ----

/// The same run on the tree walker and on the IR interpreter: stdout, stderr and the exit code.
fn both_engines(f: &str, func: &str, args: &[&str]) -> (Output, Output) {
    let mut tree = vec!["bench", "run", f, func];
    tree.extend_from_slice(args);
    let mut ir = tree.clone();
    ir.extend_from_slice(&["--engine", "ir"]);
    tree.extend_from_slice(&["--engine", "tree"]);
    (wb(&tree), wb(&ir))
}

#[test]
#[ignore = "prerelease"]
fn run_engine_ir_gives_the_tree_engines_answers() {
    let f = temp(
        "engines.bench",
        "bench 1\nfn half(x: int) -> int fails { if x % 2 != 0 { fail(\"odd\") }\nreturn x / 2 }\nfn bad(z: int) -> int { return 10 / z }\nfn spin() { while true { } }\nrecord P { x: int, tag: String }\nfn mk(n: int) -> P { return P(x: n * 2, tag: \"t{n}\") }\n",
    );
    for (func, args) in [
        ("half", &["[4]"][..]),
        ("half", &["[3]"][..]),
        ("bad", &["[0]"][..]),
        ("bad", &["[5]"][..]),
        ("spin", &[][..]),
        ("mk", &["[21]"][..]),
    ] {
        let (t, i) = both_engines(&f, func, args);
        assert_eq!(out(&t), out(&i), "{func} {args:?}");
        assert_eq!(err(&t), err(&i), "{func} {args:?}");
        assert_eq!(code(&t), code(&i), "{func} {args:?}");
    }
    let (t, i) = both_engines(&f, "mk", &["[21]"]);
    assert_eq!(out(&i).trim(), "{\"tag\":\"t21\",\"x\":42}");
    assert_eq!(code(&t), 0);
}

#[test]
fn the_default_engine_is_the_tree_walker_and_a_bad_engine_is_a_usage_error() {
    let f = temp("engine_default.bench", "bench 1\nfn main() -> int { return 6 * 7 }\n");
    let o = wb(&["bench", "run", &f, "main", "--engine", "tree"]);
    assert_eq!((code(&o), out(&o).trim()), (0, "42"));
    let o = wb(&["bench", "run", &f, "main", "--engine", "bogus"]);
    assert_eq!(code(&o), 2);
    assert!(err(&o).contains("--engine"), "{}", err(&o));
    let o = wb(&["bench", "run", &f, "main", "--engine"]);
    assert_eq!(code(&o), 2);
    let o = wb(&["bench", "check", &f, "--engine", "ir"]);
    assert_eq!(code(&o), 2);
}

/// `--engine lir` answers as the tree walker does (rows, failures, traps and their places).
#[test]
fn run_engine_lir_gives_the_tree_engines_answers() {
    let f = temp(
        "engines_lir.bench",
        "bench 1\nfn half(x: int) -> int fails { if x % 2 != 0 { fail(\"odd\") }\nreturn x / 2 }\nfn bad(z: int) -> int { return 10 / z }\nfn spin() { while true { } }\nrecord P { x: int, tag: String }\nfn mk(n: int) -> P { return P(x: n * 2, tag: \"t{n}\") }\nfn xs() -> [String] { return [\"a\", \"bc\"] }\n",
    );
    for (func, args) in [
        ("half", &["[4]"][..]),
        ("half", &["[3]"][..]),
        ("bad", &["[0]"][..]),
        ("bad", &["[5]"][..]),
        ("spin", &[][..]),
        ("xs", &[][..]),
    ] {
        let mut tree = vec!["bench", "run", f.as_str(), func];
        tree.extend_from_slice(args);
        let mut lir = tree.clone();
        tree.extend_from_slice(&["--engine", "tree"]);
        lir.extend_from_slice(&["--engine", "lir"]);
        let (t, l) = (wb(&tree), wb(&lir));
        assert_eq!(out(&t), out(&l), "{func} {args:?}");
        assert_eq!(err(&t), err(&l), "{func} {args:?}");
        assert_eq!(code(&t), code(&l), "{func} {args:?}");
    }
}

/// The native `wb` runs compiled code (wasmi, `bench-wasmi`): `--engine wasm` gives the tree walker's row, exit code and
/// stderr, with no fallback note, and a program with no `--engine` still runs on the tree walker.
#[test]
fn run_engine_wasm_natively_runs_compiled_and_agrees_with_the_tree_walker() {
    let f = temp(
        "engine_wasm_native.bench",
        "bench 1\nfn main() -> int { return 6 * 7 }\nfn near(x: f64, y: f64) -> f64 { return hypot(x, y) + sin(x) }\nfn bad(z: int) -> int { return 10 / z }\n",
    );
    for (func, args) in [
        ("main", None),
        ("near", Some("[3.0, 4.0]")),
        ("bad", Some("[0]")),
        ("bad", Some("[5]")),
    ] {
        let run = |engine: Option<&str>| {
            let mut argv = vec!["bench", "run", f.as_str(), func];
            argv.extend(args);
            argv.extend(engine.iter().flat_map(|e| ["--engine", *e]));
            wb(&argv)
        };
        let (tree, wasm, default) = (run(Some("tree")), run(Some("wasm")), run(None));
        assert_eq!(out(&wasm), out(&tree), "{func} {args:?}");
        assert_eq!(code(&wasm), code(&tree), "{func} {args:?}");
        assert_eq!(
            err(&wasm),
            err(&tree),
            "{func} {args:?}: a compiled run says nothing on stderr"
        );
        assert_eq!(
            (out(&default), err(&default)),
            (out(&tree), err(&tree)),
            "no default change: {func}"
        );
    }
    let o = wb(&["bench", "run", &f, "main", "--engine", "wasm"]);
    assert_eq!((code(&o), out(&o).trim()), (0, "42"), "{}", err(&o));
}

/// `wb bench play --engine wasm` plays a Program's hooks as a resident session in wasmi: the record is the tree walker's.
#[test]
fn bench_play_engine_wasm_natively_gives_the_tree_walkers_record() {
    let f = temp(
        "engine_wasm_play.bench",
        "bench 1\npub builder B { x: int = 0 }\nrecord State { n: int = 0, xs: [int] = [int]() }\npub language B {\n  fn clock(p: B) -> Clock { return .tick(seconds: 0.25) }\n  fn init(p: B) -> State { return State() }\n  fn step(st: inout State, p: B, t: Time) {\n    st.n += 1\n    st.xs.push(st.n * st.n)\n  }\n  fn text(st: State, p: B) -> String { return \"n {st.n} of {st.xs.count}\" }\n}\npub let b = B()\n",
    );
    let play = |engine: &str| {
        wb(&[
            "bench",
            "play",
            &f,
            "--program",
            "b",
            "--until",
            "5",
            "--json",
            "--engine",
            engine,
        ])
    };
    let (tree, wasm) = (play("tree"), play("wasm"));
    assert_eq!(code(&wasm), 0, "{}", err(&wasm));
    let strip = |o: &Output| {
        let v = wb_base::parse(&out(o)).expect("JSON");
        let wb_base::Value::Object(mut m) = v else {
            panic!("an object")
        };
        let engine = m.remove("engine").expect("an engine report");
        (
            wb_base::canonical(&wb_base::Value::Object(m)),
            engine.get("used").and_then(wb_base::Value::as_str).map(String::from),
        )
    };
    let (t, w) = (strip(&tree), strip(&wasm));
    assert_eq!(w.0, t.0);
    assert_eq!(w.1.as_deref(), Some("wasm"), "the hooks ran compiled: {}", out(&wasm));
}

#[test]
fn run_engine_ir_fills_a_defaulted_argument_as_the_tree_walker_does() {
    let f = temp(
        "engine_default_arg.bench",
        "bench 1\nfn add(a: int, b: int = 10) -> int { return a + b }\n",
    );
    for engine in ["tree", "ir"] {
        let o = wb(&["bench", "run", &f, "add", "[5]", "--engine", engine]);
        assert_eq!((code(&o), out(&o).trim()), (0, "15"), "{engine}: {}", err(&o));
        let o = wb(&["bench", "run", &f, "add", "[5, 1]", "--engine", engine]);
        assert_eq!((code(&o), out(&o).trim()), (0, "6"), "{engine}: {}", err(&o));
    }
}

#[test]
fn run_engine_ir_says_so_for_a_form_it_does_not_lower_yet() {
    let f = temp(
        "engine_fnlet.bench",
        // A number range lowers as its base type (tht9BZ), `.clamped()` is an IR node (the GPU proof
        // leaf), and an alias's range conversion lowers too (`ExprKind::RangeConvert`), so the form
        // used here is `fail(...)` as a unary operand.
        "bench 1\nfn main() -> f64 fails {\n  let x = 1.0\n  if x > 5.0 { return -fail(\"no\") }\n  return x * 2\n}\n",
    );
    let o = wb(&["bench", "run", &f, "main", "--engine", "ir"]);
    assert_eq!(code(&o), 5, "{}", err(&o));
    assert!(err(&o).contains("--engine tree"), "{}", err(&o));
    // The tree walker still runs it.
    assert_eq!(out(&wb(&["bench", "run", &f, "main"])).trim(), "2");
    // A lambda lowers (leaf Z2u2WW): the IR engine runs it.
    let g = temp(
        "engine_map.bench",
        "bench 1\nfn main() -> [int] { return [1, 2].map((x) => x + 1) }\n",
    );
    assert_eq!(
        out(&wb(&["bench", "run", &g, "main", "--engine", "ir"])).trim(),
        "[2,3]"
    );
}

#[test]
fn run_stops_at_the_step_budget_with_exit_3() {
    let f = temp("spins.bench", "bench 1\nfn spin() { while true { } }\n");
    let o = wb(&["bench", "run", &f, "spin", "--steps", "1000"]);
    assert_eq!(code(&o), 3);
    assert!(err(&o).contains("steps"), "{}", err(&o));
}

const CHAIN: &str = "bench 1\nrecord N { next: N? }\nfn build(k: int) -> N { var n = N(next: none)\nfor i in 0 ..< k { n = N(next: n) }\nreturn n }\nfn depth(k: int) -> int { let n = build(k)\nreturn k }\nfn deep(k: int) -> int { return 1 + deep(k + 1) }\n";

#[test]
fn run_drops_a_two_million_deep_value_without_crashing() {
    let f = temp("chain.bench", CHAIN);
    let o = wb(&["bench", "run", &f, "depth", "[2000000]"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(out(&o), "2000000\n");
}

#[test]
fn run_says_a_result_too_deep_for_json_has_no_json_form() {
    let f = temp("chain-out.bench", CHAIN);
    let o = wb(&["bench", "run", &f, "build", "[2000000]"]);
    assert_eq!(code(&o), 3, "{}", err(&o));
    assert!(
        err(&o).contains("no JSON form") && err(&o).contains("256"),
        "{}",
        err(&o)
    );
}

#[test]
fn run_with_a_huge_depth_budget_still_traps_instead_of_overflowing_the_stack() {
    let f = temp("chain-deep.bench", CHAIN);
    let o = wb(&[
        "bench",
        "run",
        &f,
        "deep",
        "[0]",
        "--depth",
        "1000000000",
        "--steps",
        "100000000",
    ]);
    assert_eq!(code(&o), 3, "{}", err(&o));
    assert!(err(&o).contains("depth"), "{}", err(&o));
}

/// A constant is computed before `run` starts, under the same huge budget: its recursion needs the
/// host's stack-size guard too (rev48 finding; `wb` aborted with SIGABRT).
#[test]
fn run_with_a_huge_depth_budget_traps_a_recursive_constant_instead_of_overflowing() {
    let f = temp(
        "const-deep.bench",
        "bench 1\nfn deep(k: int) -> int { if k > 100000000 { return 0 }\nreturn 1 + deep(k + 1) }\nlet K: int = deep(0)\nfn main() -> int { return K }\n",
    );
    let o = wb(&[
        "bench",
        "run",
        &f,
        "main",
        "--depth",
        "1000000000",
        "--steps",
        "1000000000",
    ]);
    assert_eq!(o.status.code(), Some(3), "{}", err(&o));
    assert!(err(&o).contains("depth"), "{}", err(&o));
}

#[test]
fn run_stops_a_doubling_string_at_the_cell_budget_with_exit_3() {
    let f = temp(
        "doubles.bench",
        "bench 1\nfn grow() { var s = \"ab\"\nwhile true { s += s } }\n",
    );
    let o = wb(&["bench", "run", &f, "grow"]);
    assert_eq!(code(&o), 3);
    assert!(err(&o).contains("cells"), "{}", err(&o));
}

#[test]
fn run_stops_deep_recursion_without_crashing() {
    let f = temp("deep.bench", "bench 1\nfn f(n: int) -> int { return f(n + 1) + 1 }\n");
    let o = wb(&["bench", "run", &f, "f", "[0]"]);
    assert_eq!(code(&o), 3);
    assert!(err(&o).contains("depth"), "{}", err(&o));
}

#[test]
fn run_refuses_a_program_that_does_not_check() {
    let o = wb(&["bench", "run", &leg("round5/bench-haiku/peg.bench"), "main"]);
    assert_eq!(code(&o), 1);
    assert!(out(&o).contains("A007"), "{}", out(&o));
    assert!(err(&o).contains("wb bench check"), "{}", err(&o));
}

#[test]
fn run_usage_errors_say_what_to_do() {
    let f = temp(
        "two.bench",
        "bench 1\nfn one(a: int) -> int { return a }\nfn two() -> int { return 2 }\n",
    );
    let o = wb(&["bench", "run", &f, "nope"]);
    assert_eq!(code(&o), 2);
    assert!(err(&o).contains("one") && err(&o).contains("two"), "{}", err(&o));
    let o = wb(&["bench", "run", &f, "one", "[1, 2]"]);
    assert_eq!(code(&o), 2);
    assert!(err(&o).contains("1 argument"), "{}", err(&o));
    let o = wb(&["bench", "run", &f, "one", "[not json"]);
    assert_eq!(code(&o), 2);
    assert!(err(&o).contains("JSON"), "{}", err(&o));
    let o = wb(&["bench", "run", &f, "one", "[\"x\"]"]);
    assert_eq!(code(&o), 2);
    assert!(err(&o).contains("int"), "{}", err(&o));
    let o = wb(&["bench", "run", &f, "two", "--steps", "many"]);
    assert_eq!(code(&o), 2);
}

#[test]
fn output_is_the_same_bytes_every_time() {
    let args = [
        "bench",
        "run",
        &leg("round7/optics-sonnet/optics.bench"),
        "codeIndex",
        "[\"517642\"]",
    ];
    let (a, b) = (wb(&args), wb(&args));
    assert_eq!(a.stdout, b.stdout);
}
