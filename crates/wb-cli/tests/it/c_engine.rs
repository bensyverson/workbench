//! `--engine c`: the hooks as C, built by a compiler on this machine and run as a child process.
//! A record made on it is the wasm engine's, and a host with no compiler says so.

use super::play::{all, code, dir, err, out, put};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

/// `wb`, its C binaries cached under the build folder and not the user's.
fn wb(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_wb"))
        .args(args)
        .env("WB_C_CACHE", Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-c"))
        .output()
        .expect("run wb")
}

fn example(path: &str) -> String {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(path)
        .to_string_lossy()
        .into_owned()
}

/// The record `args` makes on `engine`, every state hashed.
fn record(folder: &Path, args: &[&str], engine: &str) -> String {
    let file = folder.join(format!("{engine}.json")).to_string_lossy().into_owned();
    let mut all_args = args.to_vec();
    all_args.extend(["--engine", engine, "--hash-every", "step", "--record", &file, "--json"]);
    let o = wb(&all_args);
    assert_eq!(code(&o), 0, "{engine}: {}", all(&o));
    // the engine asked for ran the hooks: none of them fell back to another
    let said = out(&o);
    let ran = if said.contains("\"fallbacks\":") {
        // a workbench: the engine of every part, and those that fell back
        said.contains(&format!("\"engine\":\"{engine}\",\"fallbacks\":[]"))
    } else {
        said.contains(&format!("\"used\":\"{engine}\""))
    };
    assert!(ran, "{engine}: {said}");
    std::fs::read_to_string(&file).expect("the record")
}

/// `args` play the same record on the C engine and on wasm, and the record replays on the C engine.
fn same_as_wasm(name: &str, args: &[&str], steps_at_least: usize) {
    let folder = dir(name);
    let c = record(&folder, args, "c");
    let wasm = record(&folder, args, "wasm");
    assert_eq!(c, wasm, "{name}");
    // a hash a step: a Program's record holds hashes, a workbench's a list of its parts'
    let hashed = c.matches("\"hash\":\"").count().max(c.matches("\"parts\":[").count());
    assert!(hashed >= steps_at_least, "{name}: {c}");
    let (verb, file) = args.split_at(args.iter().position(|a| a.ends_with(".bench")).expect("the file"));
    let mut replay = verb.to_vec();
    let rec = folder.join("wasm.json").to_string_lossy().into_owned();
    replay.extend([file[0], "--replay", &rec, "--engine", "c"]);
    let o = wb(&replay);
    assert_eq!(code(&o), 0, "{name}: {}", all(&o));
    assert!(
        out(&o).contains("same state hashes") || out(&o).contains("same part hashes"),
        "{name}: {}",
        all(&o)
    );
}

#[test]
fn an_fm_patch_records_the_same_on_c_as_on_wasm() {
    let fm = example("fm-synth/fm-synth.bench");
    same_as_wasm(
        "c-fm",
        &["bench", "play", &fm, "--program", "epiano", "--until", "1/4"],
        20,
    );
}

#[test]
fn lens_bench_records_the_same_on_c_as_on_wasm() {
    let lens = example("lens-bench/lens-bench.bench");
    let folder = dir("c-lens-log");
    let inputs = r#"[{"T": "1/1", "kind": "param", "name": "fnumber", "value": 4},
      {"T": "2/1", "kind": "param", "name": "objdist", "value": 500}]"#;
    let log = put(
        &folder.join("log.json"),
        &format!("{{\"format\": \"wb-run-log\", \"program\": \"lensBench\", \"seed\": 0, \"inputs\": {inputs}}}"),
    );
    same_as_wasm("c-lens", &["play", &lens, &log], 3);
}

#[test]
fn the_playground_records_the_same_on_c_as_on_wasm() {
    let playground = example("playground/playground.bench");
    let folder = dir("c-playground-log");
    let inputs = r#"[{"T": "1/1", "kind": "event", "name": "lp.pick", "value": {"language": "json", "example": 1}},
      {"T": "2/1", "kind": "event", "name": "lp.pick", "value": {"language": "logic", "example": 2}}]"#;
    let log = put(
        &folder.join("log.json"),
        &format!("{{\"format\": \"wb-run-log\", \"program\": \"playground\", \"seed\": 0, \"inputs\": {inputs}}}"),
    );
    same_as_wasm("c-playground", &["play", &playground, &log], 3);
}

#[test]
fn a_function_runs_on_c_with_the_trees_answer_and_traps() {
    let d = dir("c-run");
    let source = "bench 1
record P { name: String, tags: [String] = [String](), at: int = 0 }
fn f(n: int) -> int { var t = 0
  for i in 0..<n { t += i * i }
  return t }
fn bad(i: int) -> int { let xs = [1, 2]
  return xs[i] }
fn words(s: String) -> [P] {
  var out = [P]()
  for (i, w) in s.split(\" \").indexed() { out.push(P(name: w, tags: [w, w.uppercased()], at: i)) }
  return out }
fn tally(ws: [String]) -> {String: int} {
  var m = {String: int}()
  for w in ws { m[w] = (m[w] ?? 0) + 1 }
  return m }
fn deep(n: int) -> int { if n == 0 { return 0 }
  return 1 + deep(n - 1) }
fn show(x: f64) -> String { return \"{x} {x * 0.1} {sin(x)} {pow(x, 0.5)}\" }
";
    let file = put(&d.join("f.bench"), source);
    let calls: &[(&str, &str, &[&str])] = &[
        ("f", "[1000]", &[]),
        ("bad", "[1]", &[]),
        ("bad", "[7]", &[]),
        ("words", "[\"one two three two\"]", &[]),
        ("tally", "[[\"a\", \"b\", \"a\"]]", &[]),
        ("deep", "[200]", &[]),
        ("deep", "[100000]", &[]),
        ("deep", "[100000]", &["--depth", "200000"]),
        ("show", "[2.5]", &[]),
        ("f", "[1000000]", &["--steps", "1000"]),
        ("words", "[\"one two three two\"]", &["--cells", "20"]),
    ];
    for (func, args, flags) in calls {
        let on = |engine: &str| {
            let mut a = vec!["bench", "run", &file, func, args, "--engine", engine];
            a.extend(*flags);
            let o = wb(&a);
            (code(&o), all(&o))
        };
        assert_eq!(on("c"), on("tree"), "{func} {args} {flags:?}");
    }
}

#[test]
fn with_no_c_compiler_the_command_says_so_and_how_to_get_one() {
    let d = dir("c-none");
    let file = put(&d.join("f.bench"), "bench 1\nfn f() -> int { return 1 }\n");
    let o = Command::new(env!("CARGO_BIN_EXE_wb"))
        .args(["bench", "run", &file, "f", "--engine", "c"])
        .env("WB_CC", "no-such-compiler")
        .output()
        .expect("run wb");
    assert_eq!(code(&o), 5, "{}", all(&o));
    for part in ["no usable C compiler", "no-such-compiler", "Install one", "WB_CC"] {
        assert!(all(&o).contains(part), "{part}: {}", all(&o));
    }
    // a Program too: refused before it starts, not run on another engine
    let playground = example("playground/playground.bench");
    let o = Command::new(env!("CARGO_BIN_EXE_wb"))
        .args(["play", &playground, "--engine", "c"])
        .env("WB_CC", "no-such-compiler")
        .output()
        .expect("run wb");
    assert_eq!(code(&o), 5, "{}", all(&o));
    assert!(all(&o).contains("no usable C compiler"), "{}", all(&o));
}

/// The page `wb run` drives plays on the C engine too, and says and records what it does on the tree walker.
#[test]
fn wb_run_plays_the_same_page_on_c() {
    let lens = example("lens-bench/lens-bench.bench");
    let on = |engine: &str| {
        let folder = dir(&format!("c-wb-run-{engine}"));
        let mut child = Command::new(env!("CARGO_BIN_EXE_wb"))
            .args(["run", &lens, "--engine", engine, "--out"])
            .arg(&folder)
            .env("WB_C_CACHE", folder.join("cache"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("run wb");
        let commands = b"set value=4 param=fnumber\nnames\nrecord file=r.json\n";
        child.stdin.take().expect("stdin").write_all(commands).expect("write");
        let o = child.wait_with_output().expect("wb ends");
        assert_eq!(code(&o), 0, "{engine}: {}", all(&o));
        // the C engine built binaries for the parts; the walker built none
        let built = std::fs::read_dir(folder.join("cache")).map_or(0, |d| d.count());
        assert_eq!(built > 1, engine == "c", "{engine}: {built} built");
        let record = std::fs::read_to_string(folder.join("r.json")).expect("the record");
        (out(&o).replace(folder.to_str().expect("utf-8"), "DIR"), record)
    };
    let (said, record) = on("c");
    assert!(record.contains("\"hash") || record.contains("\"parts\":["), "{record}");
    assert_eq!((said, record), on("tree"));
}

#[test]
fn wb_run_with_no_c_compiler_says_so_before_anything_runs() {
    let lens = example("lens-bench/lens-bench.bench");
    let o = Command::new(env!("CARGO_BIN_EXE_wb"))
        .args(["run", &lens, "--engine", "c"])
        .env("WB_CC", "no-such-compiler")
        .stdin(Stdio::null())
        .output()
        .expect("run wb");
    assert_eq!(code(&o), 5, "{}", all(&o));
    assert!(all(&o).contains("no usable C compiler"), "{}", all(&o));
}

// ---- what a failing or changed compiler, cache or child is told as ----

/// A `sh` script at `path`, runnable.
fn script(path: &Path, body: &str) -> String {
    use std::os::unix::fs::PermissionsExt;
    let at = put(path, &format!("#!/bin/sh\n{body}"));
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    at
}

/// A compiler that passes discovery and fails every Program's unit.
fn no_unit(folder: &Path) -> String {
    script(
        &folder.join("nounit.sh"),
        "for a in \"$@\"; do case \"$a\" in *unit.c) grep -q 'the child ----' \"$a\" && \
         { echo 'error: refused' >&2; exit 1; };; esac; done\nexec cc \"$@\"\n",
    )
}

/// `wb` with `env` set, `input` on stdin.
fn wb_env(args: &[&str], env: &[(&str, &str)], input: &str) -> Output {
    let mut c = Command::new(env!("CARGO_BIN_EXE_wb"));
    c.args(args)
        .env("WB_C_CACHE", Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-c"));
    for (k, v) in env {
        c.env(k, v);
    }
    let mut child = c
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run wb");
    // a command that does not read its input closes it first
    let _ = child.stdin.take().expect("stdin").write_all(input.as_bytes());
    child.wait_with_output().expect("wb ends")
}

const TICKS: &str = "bench 1\npub builder B { }\nrecord State { out n: int = 0 }\npub language B {\n  \
    fn clock(p: B) -> Clock { return .tick(seconds: 0.25) }\n  fn init(p: B) -> State { return State() }\n  \
    fn step(st: inout State, p: B) { st.n += 1 }\n  fn text(st: State, p: B) -> String { return \"{st.n}\" }\n}\n\
    pub let b = B()\n";

#[test]
fn a_program_whose_c_does_not_build_says_so_wherever_it_runs() {
    let d = dir("c-fallback");
    let cc = no_unit(&d);
    let env = [("WB_CC", cc.as_str())];
    let said = |o: &Output| {
        assert_eq!(code(o), 0, "{}", all(o));
        assert!(
            all(o).contains("asked for c, ran on ir") && all(o).contains("cannot compile it"),
            "{}",
            all(o)
        );
    };
    let program = put(&d.join("ticks.bench"), TICKS);
    let record = d.join("rec.json").to_string_lossy().into_owned();
    let play = ["bench", "play", &program, "--program", "b", "--until", "1"];
    said(&wb_env(
        &[&play[..], &["--engine", "c", "--record", &record]].concat(),
        &env,
        "",
    ));
    let replay = ["bench", "play", &program, "--replay", &record, "--engine", "c"];
    said(&wb_env(&replay, &env, ""));
    said(&wb_env(&[&replay[..], &["--json"]].concat(), &env, ""));
    let lens = example("lens-bench/lens-bench.bench");
    let record = d.join("lens.json").to_string_lossy().into_owned();
    said(&wb_env(
        &["play", &lens, "--engine", "c", "--record", &record],
        &env,
        "",
    ));
    said(&wb_env(
        &["play", &lens, "--replay", &record, "--engine", "c"],
        &env,
        "",
    ));
    said(&wb_env(&["run", &lens, "--engine", "c"], &env, "names\n"));
    let json = wb_env(&["run", &lens, "--engine", "c", "--json"], &env, "names\n");
    said(&json);
    assert!(out(&json).lines().all(|l| l.starts_with('{')), "{}", out(&json));
}

const F: &str = "bench 1\nfn f() -> int { return 41 + 1 }\n";

fn run_f(d: &Path, env: &[(&str, &str)]) -> Output {
    let file = put(&d.join("f.bench"), F);
    let cache = d.join("cache").to_string_lossy().into_owned();
    let env = [&[("WB_C_CACHE", cache.as_str())], env].concat();
    wb_env(&["bench", "run", &file, "f", "--engine", "c"], &env, "")
}

fn cached(d: &Path) -> Vec<std::path::PathBuf> {
    std::fs::read_dir(d.join("cache"))
        .map(|r| r.map(|e| e.expect("entry").path()).collect())
        .unwrap_or_default()
}

#[test]
fn a_damaged_cache_entry_is_built_again() {
    for damage in ["empty", "half", "zeros"] {
        let d = dir(&format!("c-damaged-{damage}"));
        // one compiler, so that a damaged probe cannot send the search on to the next one
        let first = run_f(&d, &[("WB_CC", "cc")]);
        assert_eq!(code(&first), 0, "{}", all(&first));
        // the probe's binary and the function's
        assert_eq!(cached(&d).len(), 2);
        for path in cached(&d) {
            let data = std::fs::read(&path).expect("binary");
            let new = match damage {
                "empty" => Vec::new(),
                "half" => data[..data.len() / 2].to_vec(),
                _ => vec![0; data.len()],
            };
            std::fs::write(&path, new).expect("damage");
        }
        let again = run_f(&d, &[("WB_CC", "cc")]);
        assert_eq!(
            (code(&again), out(&again)),
            (0, out(&first)),
            "{damage}: {}",
            all(&again)
        );
    }
}

#[test]
fn a_cache_that_cannot_be_written_is_named_and_no_compiler_is_asked_for() {
    let d = dir("c-unwritable");
    let in_the_way = put(&d.join("a-file"), "");
    let cache = format!("{in_the_way}/cache");
    let o = run_f(&d, &[("WB_C_CACHE", cache.as_str())]);
    assert_eq!(code(&o), 5, "{}", all(&o));
    assert!(
        all(&o).contains(&cache) && all(&o).contains("WB_C_CACHE"),
        "{}",
        all(&o)
    );
    assert!(!all(&o).contains("Install one"), "{}", all(&o));
}

/// `wb bench run f --engine c` with `WB_C_CACHE`, `XDG_CACHE_HOME` and `HOME` removed, and `TMPDIR`
/// set to `tmp`, from the leaf qxWfzS fallback tests.
fn run_without_cache_vars(d: &Path, tmp: &Path) -> Output {
    let file = put(&d.join("f.bench"), F);
    let mut c = Command::new(env!("CARGO_BIN_EXE_wb"));
    c.args(["bench", "run", &file, "f", "--engine", "c"])
        .env_remove("WB_C_CACHE")
        .env_remove("XDG_CACHE_HOME")
        .env("HOME", d.join("home").to_string_lossy().as_ref())
        .env("TMPDIR", tmp.to_string_lossy().as_ref());
    c.output().expect("run wb")
}

#[test]
fn an_unwritable_default_cache_falls_back_to_the_temporary_one_saying_so() {
    let d = dir("c-cache-fallback");
    // `HOME` is a file, so `<HOME>/.cache/wb/c` cannot be made: the K2 case
    put(&d.join("home"), "");
    let tmp = d.join("tmp");
    std::fs::create_dir_all(&tmp).expect("mkdir tmp");
    let o = run_without_cache_vars(&d, &tmp);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert_eq!(out(&o).trim(), "42", "{}", all(&o));
    // the run says, in one line on stderr, where its binaries went instead
    let said = err(&o);
    let note: Vec<&str> = said.lines().filter(|l| l.contains("wb-c")).collect();
    assert_eq!(note.len(), 1, "{}", all(&o));
    assert!(note[0].contains("WB_C_CACHE"), "{}", all(&o));
    // the fallback folder holds the built binary, and no other user can write in it
    let cache = tmp.join("wb-c");
    let entries: Vec<_> = std::fs::read_dir(&cache)
        .expect("the fallback cache")
        .map(|e| e.expect("entry").path())
        .collect();
    assert!(!entries.is_empty(), "the binary is cached in the fallback folder");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&cache).expect("stat").permissions().mode();
        assert_eq!(mode & 0o777, 0o700, "the fallback cache is private: {mode:o}");
    }
}

#[test]
fn a_shared_fallback_folder_writable_by_others_is_refused() {
    let d = dir("c-cache-fallback-unsafe");
    put(&d.join("home"), "");
    let tmp = d.join("tmp");
    std::fs::create_dir_all(tmp.join("wb-c")).expect("mkdir tmp/wb-c");
    // planted by another user: a shared folder in the temporary directory
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(tmp.join("wb-c"), std::fs::Permissions::from_mode(0o777)).expect("chmod");
    }
    let o = run_without_cache_vars(&d, &tmp);
    assert_eq!(code(&o), 5, "{}", all(&o));
    let said = all(&o);
    assert!(said.contains("writable"), "{said}");
    assert!(said.contains("WB_C_CACHE"), "{said}");
    // nothing ran from it: the file a program would print never appears
    assert_ne!(out(&o).trim(), "42", "{said}");
}

#[cfg(unix)]
#[test]
fn a_fallback_folder_that_is_a_link_is_refused() {
    let d = dir("c-cache-fallback-link");
    put(&d.join("home"), "");
    let tmp = d.join("tmp");
    // planted by another user: a link to a folder they choose
    std::fs::create_dir_all(tmp.join("elsewhere")).expect("mkdir");
    std::os::unix::fs::symlink(tmp.join("elsewhere"), tmp.join("wb-c")).expect("symlink");
    let o = run_without_cache_vars(&d, &tmp);
    assert_eq!(code(&o), 5, "{}", all(&o));
    let said = all(&o);
    // the refusal names the link's own place, not just any cache failure: the pre-commit code
    // refused here for an unrelated reason (the HOME candidate) and passed a message check alone
    assert!(said.contains("no folder"), "{said}");
    assert!(said.contains(tmp.join("wb-c").to_string_lossy().as_ref()), "{said}");
}

#[test]
fn a_compiler_changed_behind_a_wrapper_builds_again() {
    let d = dir("c-wrapped");
    put(&d.join("version"), "one\n");
    let fake = script(
        &d.join("fake.sh"),
        &format!(
            "if [ \"$1\" = --version ]; then cat '{}'; exit 0; fi\nexec cc \"$@\"\n",
            d.join("version").display()
        ),
    );
    let wrapped = format!("env {fake}");
    let o = run_f(&d, &[("WB_CC", wrapped.as_str())]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert_eq!(cached(&d).len(), 2);
    put(&d.join("version"), "two\n");
    let o = run_f(&d, &[("WB_CC", wrapped.as_str())]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert_eq!(cached(&d).len(), 4, "the new compiler builds its own");
}

const LONG: &str = "bench 1\nfn g(n: int) -> int { var t = 0\n  for j in 0..<n { for i in 0..<1000000000 { t = (t * 31 + i) % 1000003 } }\n  return t }\n";

#[test]
fn timed_the_limit_on_a_call_is_wb_c_timeout() {
    let d = dir("c-timeout");
    let file = put(&d.join("g.bench"), LONG);
    let run = [
        "bench",
        "run",
        &file,
        "g",
        "[1000]",
        "--steps",
        "100000000000000",
        "--engine",
        "c",
    ];
    let o = wb_env(&run, &[("WB_C_TIMEOUT", "1")], "");
    assert_eq!(code(&o), 5, "{}", all(&o));
    for part in ["did not answer in 1s", "WB_C_TIMEOUT", "0 for no limit"] {
        assert!(all(&o).contains(part), "{part}: {}", all(&o));
    }
    // none: a quick call is as before
    let short = ["bench", "run", &file, "g", "[0]", "--engine", "c"];
    let o = wb_env(&short, &[("WB_C_TIMEOUT", "0")], "");
    assert_eq!(code(&o), 0, "{}", all(&o));
    let o = wb_env(&short, &[("WB_C_TIMEOUT", "soon")], "");
    assert_eq!(code(&o), 5, "{}", all(&o));
    assert!(all(&o).contains("WB_C_TIMEOUT"), "{}", all(&o));
}

fn children_of(pid: u32) -> Vec<String> {
    let o = Command::new("pgrep")
        .args(["-P", &pid.to_string()])
        .output()
        .expect("pgrep");
    out(&o).split_whitespace().map(String::from).collect()
}

fn alive(pid: &str) -> bool {
    Command::new("kill")
        .args(["-0", pid])
        .stderr(Stdio::null())
        .status()
        .expect("kill")
        .success()
}

#[test]
fn timed_a_child_does_not_outlive_a_wb_that_is_terminated() {
    use std::time::{Duration, Instant};
    let d = dir("c-orphan");
    let file = put(&d.join("g.bench"), LONG);
    let mut parent = Command::new(env!("CARGO_BIN_EXE_wb"))
        .args([
            "bench",
            "run",
            &file,
            "g",
            "[1000]",
            "--steps",
            "100000000000000",
            "--engine",
            "c",
        ])
        .env("WB_C_CACHE", Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-c"))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("run wb");
    // the compiled program is the child still there a while after it starts
    let since = Instant::now();
    let child = loop {
        let seen = children_of(parent.id());
        std::thread::sleep(Duration::from_millis(500));
        let still: Vec<String> = children_of(parent.id())
            .into_iter()
            .filter(|c| seen.contains(c))
            .collect();
        if let Some(c) = still.first() {
            break c.clone();
        }
        assert!(since.elapsed() < Duration::from_secs(60), "no child");
    };
    let sent = Command::new("kill")
        .arg(parent.id().to_string())
        .status()
        .expect("kill");
    assert!(sent.success());
    parent.wait().expect("wb ends");
    let since = Instant::now();
    while alive(&child) && since.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(100));
    }
    let left = alive(&child);
    if left {
        let _ = Command::new("kill").args(["-9", &child]).status();
    }
    assert!(!left, "the child spins on without its parent");
}
