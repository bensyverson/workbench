//! `wb export c --platform esp32-c3`: the folder `idf.py build` takes, and what it does under QEMU. The quick tests
//! hold the folder and the refusals; the `prerelease` ones build and run it, driven by a file of input lines, and
//! compare with `wb run` of the same actions. They need ESP-IDF and QEMU under `~/esp`
//! (scripts/esp32-spike/README.md) and say so and pass without them.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use wb_base::Value;
use wb_base::json::{canonical, parse};

fn wb(dir: Option<&Path>, args: &[&str]) -> Output {
    let mut c = Command::new(env!("CARGO_BIN_EXE_wb"));
    c.args(args)
        .env("WB_C_CACHE", Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-c"));
    if let Some(d) = dir {
        c.current_dir(d);
    }
    c.output().expect("run wb")
}

fn all(o: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

fn code(o: &Output) -> i32 {
    o.status.code().expect("exit code")
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/esp32")
        .join(name)
}

fn scratch(tag: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("wb-esp32-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch");
    dir
}

fn put(path: &Path, text: &str) {
    std::fs::write(path, text).expect("write");
}

fn export(dir: &Path, file: &Path, extra: &[&str]) -> (PathBuf, Output) {
    let folder = dir.join("folder");
    let mut a = vec!["export", "c", file.to_str().expect("utf-8")];
    a.extend(["--platform", "esp32-c3", "--out", folder.to_str().expect("utf-8")]);
    a.extend(extra);
    let o = wb(None, &a);
    (folder, o)
}

#[test]
fn the_folder_has_the_project_the_platform_and_no_main_c() {
    let dir = scratch("folder");
    let (folder, o) = export(&dir, &fixture("logger.bench"), &[]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    for f in [
        "CMakeLists.txt",
        "sdkconfig.defaults",
        "run.sh",
        "README",
        "main/CMakeLists.txt",
        "main/logger.c",
        "main/logger.h",
        "main/wb.h",
        "main/wb_app.h",
        "main/wb_esp32.h",
        "main/platform_esp32.c",
    ] {
        assert!(folder.join(f).is_file(), "missing {f}: {}", all(&o));
    }
    for f in [
        "main/main.c",
        "main.c",
        "main/platform_cli.c",
        "main/hash.c",
        "main/json.c",
        "main/bench_math.c",
    ] {
        assert!(!folder.join(f).exists(), "{f} should not be there");
    }
    let cmake = std::fs::read_to_string(folder.join("main/CMakeLists.txt")).expect("cmake");
    assert!(
        cmake.contains("-std=c11") && cmake.contains("-ffp-contract=off"),
        "{cmake}"
    );
    let defaults = std::fs::read_to_string(folder.join("sdkconfig.defaults")).expect("defaults");
    assert!(defaults.contains("CONFIG_IDF_TARGET=\"esp32c3\""), "{defaults}");
    assert!(defaults.contains("CONFIG_COMPILER_OPTIMIZATION_PERF=y"), "{defaults}");
    let said = all(&o);
    assert!(said.contains("main/main.c") && said.contains("run.sh"), "{said}");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(folder.join("run.sh"))
            .expect("run.sh")
            .permissions()
            .mode();
        assert_ne!(mode & 0o111, 0, "run.sh is executable");
    }
}

#[test]
fn a_second_export_leaves_main_c_alone() {
    let dir = scratch("second");
    let (folder, o) = export(&dir, &fixture("logger.bench"), &[]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    put(&folder.join("main/main.c"), "/* mine */\n");
    let (_, o) = export(&dir, &fixture("logger.bench"), &[]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert_eq!(
        std::fs::read_to_string(folder.join("main/main.c")).expect("main.c"),
        "/* mine */\n"
    );
}

/// A Program that carries a 160 KB text table as a constant: more than the chip's one block (as in
/// `target_profiles.rs`).
fn hoarder() -> String {
    let table = "0123456789abcdef".repeat(10_000);
    format!(
        "bench 1
record State {{ n: int, table: String }}
pub builder Hoarder {{ every: int in 1...10 = 1 }}
pub language Hoarder {{
  fn init(p: Hoarder) -> State {{ return State(n: 0, table: \"{table}\") }}
  fn step(st: inout State, p: Hoarder) {{ st.n += p.every }}
}}
pub let hoard = Hoarder()
"
    )
}

#[test]
fn a_program_the_profile_refuses_is_refused_with_the_same_code() {
    let dir = scratch("over");
    let file = dir.join("hoarder.bench");
    put(&file, &hoarder());
    let (folder, o) = export(&dir, &file, &[]);
    assert_eq!(code(&o), 1, "{}", all(&o));
    let said = all(&o);
    assert!(said.contains(" R011 ") && said.contains("155648"), "{said}");
    assert!(!folder.exists(), "nothing is written for a refused export");
    // the same Program exports for the command line
    let cli = dir.join("cli");
    let o = wb(
        None,
        &[
            "export",
            "c",
            file.to_str().expect("utf-8"),
            "--out",
            cli.to_str().expect("utf-8"),
        ],
    );
    assert_eq!(code(&o), 0, "{}", all(&o));
}

#[test]
fn a_program_with_pictures_or_a_workbench_target_or_build_is_refused_by_name() {
    let dir = scratch("refused");
    let file = dir.join("pic.bench");
    put(
        &file,
        "bench 1
use host { Encode, Encoded }
record State { n: int = 0 }
pub builder Pic {}
pub language Pic {
  fn init(p: Pic) -> State { return State() }
  fn step(st: inout State, p: Pic, asks: inout [Encode max 1], got: [Encoded max 1]) { }
}
pub let pic = Pic()
",
    );
    let (folder, o) = export(&dir, &file, &[]);
    assert_eq!(code(&o), 1, "{}", all(&o));
    assert!(
        all(&o).contains("Encode") && all(&o).contains("esp32-c3"),
        "{}",
        all(&o)
    );
    assert!(!folder.exists());
    let logger = fixture("logger.bench");
    let (_, o) = export(&dir, &logger, &["--build"]);
    assert_eq!(code(&o), 2, "{}", all(&o));
    assert!(all(&o).contains("run.sh"), "{}", all(&o));
    let (_, o) = export(&dir, &logger, &["--workbench", "w"]);
    assert_eq!(code(&o), 2, "{}", all(&o));
    assert!(all(&o).contains("one Program"), "{}", all(&o));
    let o = wb(
        None,
        &["export", "c", logger.to_str().expect("utf-8"), "--platform", "stm32"],
    );
    assert_eq!(code(&o), 2, "{}", all(&o));
    assert!(all(&o).contains("cli") && all(&o).contains("esp32-c3"), "{}", all(&o));
}

#[test]
fn help_says_what_the_esp32_platform_is() {
    let o = wb(None, &["help", "export"]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let said = all(&o);
    for w in ["esp32-c3", "main/main.c", "run.sh"] {
        assert!(said.contains(w), "no {w}: {said}");
    }
}

// ---- red probes (reviews of 1c9b2cb6, 2026-12-14) ----
// `a_platform_word_input_port_is_refused` is fixed and runs; the check-command probe stays red.

/// A Program whose input port is named with one of the platform's own words, plus the map and string
/// machinery the probe below ran. platform_esp32.c's `handle` takes `end` (and `manual`, `auto`,
/// `seed`, `memory`, `start`, `step`, `text`) before `wb_main_line` sees them, so the chip can
/// never give an input of one of these names: the line the fixtures' convention names it by (`end`, as
/// logger_main.c does for `reading`) ends the run instead. Measured on QEMU 2026-12-14: the tree walker
/// steps twice on two `end` inputs (hashes fdc2ff0f..., 91b61adb...), the chip's record of the same
/// inputs has no step at all. The export refuses the name, as it refuses `Decode` and `Encode`.
const TALLY: &str = "bench 1
record Hit { key: int }
record State { hits: [int: int max 4] = [1: 0], n: int = 0, name: String = \"\" }
pub builder Tally {}
pub language Tally {
  fn init(p: Tally) -> State { return State() }
  fn step(st: inout State, p: Tally, end: [Hit max 1]) {
    for h in end {
      st.n += 1
      st.hits[h.key, default: 0] += 1
      st.name = st.name + \"x\"
    }
  }
  fn text(st: State, p: Tally) -> String {
    return \"n {st.n} k1 {st.hits[1, default: 0]} name {st.name}\"
  }
}
pub let tally = Tally()
";

#[test]
fn a_platform_word_input_port_is_refused() {
    let dir = scratch("reserved");
    let file = dir.join("tally.bench");
    put(&file, TALLY);
    let (folder, o) = export(&dir, &file, &[]);
    assert_eq!(
        code(&o),
        1,
        "the export should say the port cannot be given on the chip: {}",
        all(&o)
    );
    let said = all(&o);
    assert!(
        said.contains("input port") && said.contains("`end`") && said.contains("rename"),
        "the refusal names the port, the word and the rename: {said}"
    );
    assert!(!folder.exists(), "nothing is written for a refused export");
}

/// A value input named with a platform word: `handle` takes `seed` off the line before
/// `wb_main_line` sees it, so the port can never be set from a line, as an event input of the name
/// can never be given. The export refuses it; the same Program with the port named `level` exports.
const DIAL_RESERVED: &str = "bench 1
record State { shown: int = 0 }
pub builder Dial {}
pub language Dial {
  fn init(p: Dial) -> State { return State() }
  fn step(st: inout State, p: Dial, seed: int = 0) { st.shown = seed }
  fn text(st: State, p: Dial) -> String { return \"{st.shown}\" }
}
pub let dial = Dial()
";

#[test]
fn a_platform_word_value_input_port_is_refused() {
    let dir = scratch("reserved-value");
    let file = dir.join("dial.bench");
    put(&file, DIAL_RESERVED);
    let (folder, o) = export(&dir, &file, &[]);
    assert_eq!(
        code(&o),
        1,
        "a value input named with a platform word is refused: {}",
        all(&o)
    );
    let said = all(&o);
    assert!(
        said.contains("input port") && said.contains("`seed`") && said.contains("rename"),
        "the refusal names the port, the word and the rename: {said}"
    );
    assert!(!folder.exists(), "nothing is written for a refused export");
    // the same Program with the port named `level` exports
    let ok = dir.join("dial-ok.bench");
    put(&ok, &DIAL_RESERVED.replace("seed", "level"));
    let (folder, o) = export(&dir, &ok, &[]);
    assert_eq!(code(&o), 0, "the renamed port exports: {}", all(&o));
    assert!(folder.join("main/dial.c").is_file(), "the folder is written");
}

/// Near-misses of the platform words still export: the chip compares the line's word with `strcmp`
/// (byte for byte, case sensitive), so `endgame` and `End` reach `wb_main_line`.
const DIAL_NEAR: &str = "bench 1
record Hit { key: int }
record State { n: int = 0, shown: int = 0 }
pub builder Dial {}
pub language Dial {
  fn init(p: Dial) -> State { return State() }
  fn step(st: inout State, p: Dial, endgame: [Hit max 1], End: int = 0) {
    for h in endgame { st.n += 1 }
    st.shown = st.n + End
  }
  fn text(st: State, p: Dial) -> String { return \"{st.shown}\" }
}
pub let dial = Dial()
";

#[test]
fn near_misses_of_the_platform_words_still_export() {
    let dir = scratch("near-miss");
    let file = dir.join("dial.bench");
    put(&file, DIAL_NEAR);
    let (folder, o) = export(&dir, &file, &[]);
    assert_eq!(
        code(&o),
        0,
        "`endgame` and `End` are the Program's words, not the chip's: {}",
        all(&o)
    );
    assert!(folder.join("main/dial.c").is_file(), "the folder is written");
}

/// guide/topics/native.md's ESP32-C3 section and the export's own refusal name the check command for
/// the file the export takes - a Program file. `wb check` composes workbenches and exits 1 on one, so
/// the command is `wb bench check <file> --target <profile>`, which reads Program files and holds
/// their run to the profile the export holds it to.
#[test]
fn the_check_command_the_docs_name_works_on_the_export_s_file() {
    let file = fixture("logger.bench");
    let o = wb(
        None,
        &["bench", "check", file.to_str().expect("utf-8"), "--target", "esp32-c3"],
    );
    assert_eq!(code(&o), 0, "{}", all(&o));
}

// ---- under QEMU (prerelease) ----

/// Two builds or QEMUs at a time: each is heavy, and the suite runs every test at once. One at a time, these four
/// tests were the last three minutes of the suite, on an idle machine.
static ESP: [Mutex<()>; 2] = [Mutex::new(()), Mutex::new(())];
/// Which of the two the next test takes.
static TURN: AtomicUsize = AtomicUsize::new(0);

/// The lock and `true` when ESP-IDF and QEMU are here.
fn esp() -> Option<MutexGuard<'static, ()>> {
    let home = std::env::var("HOME").unwrap_or_default();
    let need = [
        format!("{home}/esp/esp-idf/export.sh"),
        format!("{home}/esp/qemu-riscv32/qemu/bin/qemu-system-riscv32"),
    ];
    if let Some(missing) = need.iter().find(|p| !Path::new(p).exists()) {
        eprintln!("skipped: {missing} is not there (scripts/esp32-spike/README.md installs ESP-IDF and QEMU)");
        return None;
    }
    let turn = TURN.fetch_add(1, Ordering::Relaxed) % ESP.len();
    Some(ESP[turn].lock().unwrap_or_else(PoisonError::into_inner))
}

/// What a run of `run.sh` left.
struct Ran {
    folder: PathBuf,
    console: String,
    build_log: String,
    exit: i32,
}

/// Exports `file` for the chip, puts `main` beside it, and runs `run.sh` over `input`.
fn run_on_chip(tag: &str, file: &Path, main: Option<&str>, input: &str) -> Ran {
    let dir = scratch(tag);
    let (folder, o) = export(&dir, file, &[]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    if let Some(main) = main {
        std::fs::copy(fixture(main), folder.join("main/main.c")).expect("main.c");
    }
    put(&folder.join("input.txt"), input);
    let o = Command::new("./run.sh")
        .arg("input.txt")
        .current_dir(&folder)
        .output()
        .expect("run.sh");
    let console = std::fs::read_to_string(folder.join("out/console.log")).unwrap_or_default();
    let build_log = std::fs::read_to_string(folder.join("out/build.log")).unwrap_or_default();
    let ran = Ran {
        folder,
        console,
        build_log,
        exit: code(&o),
    };
    assert!(
        !ran.console.is_empty(),
        "no console: {}\n{}",
        all(&o),
        ran.build_log
            .chars()
            .rev()
            .take(4000)
            .collect::<String>()
            .chars()
            .rev()
            .collect::<String>()
    );
    ran
}

/// No warning names a file of the folder's `main/`.
fn no_warnings(build_log: &str) {
    let bad: Vec<&str> = build_log
        .lines()
        .filter(|l| l.contains("warning:") && (l.contains("/main/") || l.contains("main/")))
        .collect();
    assert!(bad.is_empty(), "the kit's C warns:\n{}", bad.join("\n"));
    assert!(
        build_log.contains("platform_esp32.c"),
        "the log is of a build: {build_log}"
    );
}

/// The texts the chip printed (a `=== step` or `=== open` line, then `| ` lines), in order.
fn texts_of(console: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut now: Option<Vec<&str>> = None;
    for l in console.lines() {
        if let Some(t) = l.strip_prefix("| ").or_else(|| (l == "|").then_some("")) {
            now.get_or_insert_with(Vec::new).push(t);
        } else if let Some(t) = now.take() {
            out.push(t.join("\n"));
        }
    }
    if let Some(t) = now {
        out.push(t.join("\n"));
    }
    out
}

fn field<'a>(v: &'a Value, k: &str) -> &'a Value {
    v.get(k).unwrap_or_else(|| panic!("no `{k}` in {}", canonical(v)))
}

fn text_of(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        other => panic!("not text: {}", canonical(other)),
    }
}

fn list_of(v: &Value) -> &[Value] {
    match v {
        Value::Array(a) => a,
        other => panic!("not a list: {}", canonical(other)),
    }
}

/// A row of what `wb run` holds after one instant: its time, the state hash when its record kept one, and the
/// Program's text.
struct Row {
    t: String,
    hash: Option<String>,
    text: String,
}

/// What `wb run` of one Program did with `actions`, and the lines that do the same on the chip.
struct Oracle {
    first: Row,
    rows: Vec<Row>,
    chip: String,
}

fn seconds(t: &str) -> f64 {
    let (n, d) = t.split_once('/').unwrap_or((t, "1"));
    n.parse::<f64>().expect("n") / d.parse::<f64>().expect("d")
}

/// Runs `actions` (lines of `wb run`) on the Program `program`, then reads each instant back with `seek`. Each
/// input of its record becomes `line(name, value)` before the `step` of the first instant at or after its stamp.
fn oracle(
    tag: &str,
    file: &Path,
    program: &str,
    actions: &str,
    line: fn(&str, &Value) -> String,
    extra: &[&str],
) -> Oracle {
    let dir = scratch(tag);
    let rec = dir.join("wbrun.json");
    let base = format!("{actions}\nrecord file={}\n", rec.display());
    let run = |script: &str| -> Vec<Value> {
        let mut a = vec!["run", file.to_str().expect("utf-8"), "--json"];
        a.extend(extra);
        let mut child = Command::new(env!("CARGO_BIN_EXE_wb"))
            .args(&a)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .expect("wb run");
        std::io::Write::write_all(&mut child.stdin.take().expect("stdin"), script.as_bytes()).expect("script");
        let o = child.wait_with_output().expect("wb run");
        String::from_utf8_lossy(&o.stdout)
            .lines()
            .map(|l| parse(l).unwrap_or_else(|e| panic!("{e:?}: {l}")))
            .collect()
    };
    run(&base);
    let record = parse(&std::fs::read_to_string(&rec).expect("record")).expect("json");
    let times: Vec<String> = list_of(field(&record, "hashes"))
        .iter()
        .map(|h| text_of(field(h, "T")))
        .collect();
    let mut script = base;
    for t in &times {
        script += &format!("seek t={t}\nexpect text={program} value=\"\"\n");
    }
    let mut texts = Vec::new();
    for row in run(&script) {
        let command = row.get("command").map(text_of).unwrap_or_default();
        if command.starts_with("expect ") {
            let message = text_of(field(field(&row, "error"), "message"));
            let quoted = message
                .strip_prefix(&format!("text={program} reads "))
                .and_then(|m| m.strip_suffix(", not value="))
                .unwrap_or_else(|| panic!("{message}"));
            texts.push(text_of(&parse(quoted).expect("a quoted text")));
        } else if let Some(status) = row.get("status") {
            assert_eq!(text_of(status), "ok", "{}", canonical(&row));
        }
    }
    assert_eq!(texts.len(), times.len(), "a text for each instant");
    let inputs: Vec<(f64, String)> = list_of(field(field(&record, "log"), "inputs"))
        .iter()
        .filter_map(|i| {
            let name = text_of(field(i, "name"));
            let kind = text_of(field(i, "kind"));
            (kind != "frame" && name != "host.date" && name != "outcomes")
                .then(|| (seconds(&text_of(field(i, "T"))), line(&name, field(i, "value"))))
        })
        .collect();
    let mut chip = String::new();
    let mut before = -1.0;
    for t in &times {
        let now = seconds(t);
        for (_, l) in inputs.iter().filter(|(s, _)| *s > before && *s <= now) {
            chip += &format!("{l}\n");
        }
        chip += "step\n";
        before = now;
    }
    let hashes = list_of(field(&record, "hashes"));
    let rows = times
        .iter()
        .zip(texts)
        .zip(hashes)
        .map(|((t, text), h)| Row {
            t: t.clone(),
            hash: h.get("hash").map(text_of),
            text,
        })
        .collect();
    let o = wb(
        None,
        &[
            "bench",
            "play",
            file.to_str().expect("utf-8"),
            "--program",
            program,
            "--json",
        ],
    );
    assert_eq!(code(&o), 0, "{}", all(&o));
    let init = parse(String::from_utf8_lossy(&o.stdout).trim()).expect("json");
    let init = field(&init, "init");
    let first = Row {
        t: "init".to_string(),
        hash: Some(text_of(field(init, "hash"))),
        text: text_of(field(init, "text")),
    };
    Oracle { first, rows, chip }
}

/// The chip's console and record agree with `wb run`: the texts in order (a repeat is printed once), the hash of
/// `init`, every instant both kept a hash at, and the record's replay.
fn agrees(ran: &Ran, file: &Path, Oracle { first, rows, .. }: &Oracle) {
    let mut want: Vec<String> = vec![first.text.clone()];
    for r in rows {
        if want.last() != Some(&r.text) {
            want.push(r.text.clone());
        }
    }
    assert_eq!(texts_of(&ran.console), want, "{}", ran.console);
    let path = ran.folder.join("out/record.json");
    let text = std::fs::read_to_string(&path).expect("record");
    let record = parse(&text).expect("record json");
    assert_eq!(Some(text_of(field(&record, "init"))), first.hash, "init hash");
    let hashes = list_of(field(&record, "hashes"));
    assert_eq!(hashes.len(), rows.len(), "one entry a step: {text}");
    let mut checked = 0;
    for (h, r) in hashes.iter().zip(rows) {
        assert_eq!(text_of(field(h, "T")), r.t);
        if let (Some(got), Some(want)) = (h.get("hash"), &r.hash) {
            assert_eq!(&text_of(got), want, "hash at {}", r.t);
            checked += 1;
        }
    }
    assert!(checked >= 2, "both records keep hashes: {text}");
    let o = wb(
        None,
        &[
            "bench",
            "play",
            file.to_str().expect("utf-8"),
            "--replay",
            path.to_str().expect("utf-8"),
        ],
    );
    assert_eq!(code(&o), 0, "{}", all(&o));
}

const NOW: &str = "2026-03-01T10:00:00Z";

/// The logger's actions for `wb run`, seconds apart: a `control` plays on past its own `@<T>`, so the stamps the
/// record keeps (not these) are what the chip's lines follow.
const LOGGER_ACTIONS: &str = "@1/2 control name=reading value=21.5
@5/2 control name=reading value=-3.25
@9/2 control name=reading value=40
@13/2 control name=dump
@21/2 control name=reading value=19
@25/2 control name=dump
wait for=3";

fn logger_line(name: &str, value: &Value) -> String {
    match name {
        "reading" => format!("reading {}", canonical(field(value, "value"))),
        "dump" => "dump".to_string(),
        other => panic!("an input the chip has no line for: {other}"),
    }
}

#[test]
#[ignore = "prerelease"]
fn a_sensor_logger_on_the_chip_matches_wb_run_and_its_save_arrives() {
    let Some(_lock) = esp() else { return };
    let file = fixture("logger.bench");
    let saves = scratch("logger-saves");
    let want = oracle(
        "logger-oracle",
        &file,
        "logger",
        LOGGER_ACTIONS,
        logger_line,
        &["--now", NOW, "--out", saves.to_str().expect("utf-8")],
    );
    let input = format!("start {NOW}\n{}", want.chip);
    let ran = run_on_chip("logger", &file, Some("logger_main.c"), &input);
    assert_eq!(ran.exit, 0, "{}", ran.console);
    no_warnings(&ran.build_log);
    agrees(&ran, &file, &want);
    for name in ["readings.csv", "readings-2.csv"] {
        let got = std::fs::read(ran.folder.join("out/saved").join(name)).expect("the save on the host");
        assert_eq!(got, std::fs::read(saves.join(name)).expect("wb run's save"), "{name}");
    }
    for word in [
        "=== report ",
        "peak_stack=",
        "memory=",
        "slowest_step_us=",
        "=== halted",
    ] {
        assert!(ran.console.contains(word), "no {word}: {}", ran.console);
    }
}

const GAME_ACTIONS: &str = "@1/8 control name=move value=.left
@17/8 control name=move value=.left
@33/8 control name=move value=.right
wait for=3";

fn game_line(name: &str, value: &Value) -> String {
    assert_eq!(name, "move");
    text_of(field(value, "value"))
}

#[test]
#[ignore = "prerelease"]
fn a_small_game_on_the_chip_matches_wb_run_and_its_record_replays() {
    let Some(_lock) = esp() else { return };
    let file = fixture("game.bench");
    let want = oracle("game-oracle", &file, "game", GAME_ACTIONS, game_line, &[]);
    let ran = run_on_chip("game", &file, Some("game_main.c"), &want.chip);
    assert_eq!(ran.exit, 0, "{}", ran.console);
    no_warnings(&ran.build_log);
    agrees(&ran, &file, &want);
}

const TRAPPER: &str = "bench 1
record Poke { at: int in 0...100 }
record State { xs: [int max 4] = [10, 20, 30], sum: int = 0 }
pub builder Trapper {}
pub language Trapper {
  fn init(p: Trapper) -> State { return State() }
  fn step(st: inout State, p: Trapper, poke: [Poke max 1]) {
    for q in poke {
      st.sum += st.xs[q.at]
    }
  }
  fn text(st: State, p: Trapper) -> String { return \"sum {st.sum}\" }
}
pub let trapper = Trapper()
";

#[test]
#[ignore = "prerelease"]
fn a_trap_on_the_chip_says_where_and_leaves_a_record_that_replays_to_it() {
    let Some(_lock) = esp() else { return };
    let dir = scratch("trap-src");
    let file = dir.join("trapper.bench");
    put(&file, TRAPPER);
    // a `main.c` of this test's own: `poke <at>`
    let main = dir.join("trapper_main.c");
    put(
        &main,
        "#include <string.h>\n#include \"wb_esp32.h\"\nint wb_main_line(wb_app_run *run, const char *word, wb_line *line) {\n  long long at;\n  if (strcmp(word, \"poke\") != 0 || !wb_line_int(line, &at)) return WB_LINE_UNKNOWN;\n  return trapper_give_poke(run, at);\n}\n",
    );
    let o = export(&dir, &file, &[]);
    assert_eq!(code(&o.1), 0, "{}", all(&o.1));
    std::fs::copy(&main, o.0.join("main/main.c")).expect("main.c");
    put(&o.0.join("input.txt"), "poke 1\nstep\npoke 7\nstep\nstep\n");
    let r = Command::new("./run.sh")
        .arg("input.txt")
        .current_dir(&o.0)
        .output()
        .expect("run.sh");
    let console = std::fs::read_to_string(o.0.join("out/console.log")).unwrap_or_default();
    assert_eq!(code(&r), 1, "{console}");
    // the interpreter's own answer to the same pokes
    let log = dir.join("log.json");
    put(
        &log,
        "{\"format\":\"wb-run-log\",\"program\":\"trapper\",\"seed\":0,\"inputs\":[{\"T\":\"1/1000\",\"kind\":\"event\",\"name\":\"poke\",\"value\":{\"at\":1}},{\"T\":\"1/500\",\"kind\":\"event\",\"name\":\"poke\",\"value\":{\"at\":7}}]}",
    );
    let p = wb(
        None,
        &[
            "bench",
            "play",
            file.to_str().expect("utf-8"),
            log.to_str().expect("utf-8"),
            "--json",
        ],
    );
    let said = parse(String::from_utf8_lossy(&p.stdout).trim()).expect("json");
    let trap = field(&said, "stopped");
    let line = console
        .lines()
        .find(|l| l.starts_with("=== trap "))
        .unwrap_or_else(|| panic!("{console}"));
    assert!(line.contains("kind=index") && line.contains("trapper.bench"), "{line}");
    // the source's line and column, from the interpreter's message
    let message = canonical(trap);
    let at = |k: &str| {
        line.split(k)
            .nth(1)
            .and_then(|s| s.split(' ').next())
            .unwrap_or_else(|| panic!("{line}"))
            .to_string()
    };
    assert!(
        message.contains(&format!(":{}:{}", at("line="), at("column="))),
        "{line} vs {message}"
    );
    assert!(
        console.contains("=== report ") && console.contains("=== halted"),
        "{console}"
    );
    let rec = o.0.join("out/record.json");
    let replay = wb(
        None,
        &[
            "bench",
            "play",
            file.to_str().expect("utf-8"),
            "--replay",
            rec.to_str().expect("utf-8"),
        ],
    );
    assert_eq!(code(&replay), 0, "{}", all(&replay));
    let record = parse(&std::fs::read_to_string(&rec).expect("record")).expect("record json");
    assert!(
        record.get("stopped").is_some_and(|s| *s != Value::Null),
        "the record says it stopped"
    );
}

#[test]
#[ignore = "prerelease"]
fn a_buffer_the_chip_cannot_give_is_reported_not_a_crash() {
    let Some(_lock) = esp() else { return };
    // no main.c: the folder builds as it is
    let ran = run_on_chip("nomem", &fixture("game.bench"), None, "memory 4000000\nstep\n");
    assert_eq!(ran.exit, 1, "{}", ran.console);
    assert!(
        ran.console.contains("=== memory: cannot allocate 4000000"),
        "{}",
        ran.console
    );
    assert!(ran.console.contains("=== halted"), "{}", ran.console);
    assert!(
        !ran.console.contains("Guru Meditation") && !ran.console.contains("abort()"),
        "{}",
        ran.console
    );
}
