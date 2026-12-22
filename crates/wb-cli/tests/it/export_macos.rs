//! `wb export c --platform macos`: the folder, its refusals, the build line it prints and what the built app does. The
//! quick tests hold the folder, the refusals and one small build; the `prerelease` ones build the founding readers
//! (reaction-diffusion, CHIP-8, the photo filter) and replay their records on the tree, wasm and c engines. Every test
//! that builds runs the app with `--headless`, which needs no window server, except `a_window_opens...`, which opens
//! one and says so loudly, and passes, when the session has none.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use wb_base::Value;
use wb_base::json::{canonical, parse};

fn wb(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_wb"))
        .args(args)
        .env("WB_C_CACHE", Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-c"))
        .output()
        .expect("run wb")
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
        .join("tests/fixtures/macos")
        .join(name)
}

fn example(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples").join(path)
}

fn scratch(tag: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("wb-macos-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch");
    dir
}

fn export(dir: &Path, file: &Path, extra: &[&str]) -> (PathBuf, Output) {
    let folder = dir.join("folder");
    let mut a = vec!["export", "c", file.to_str().expect("utf-8")];
    a.extend(["--platform", "macos", "--out", folder.to_str().expect("utf-8")]);
    a.extend(extra);
    let o = wb(&a);
    (folder, o)
}

fn cc_line(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout)
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with("cc "))
        .unwrap_or_else(|| panic!("no cc line in:\n{}", all(o)))
        .to_string()
}

/// Whether this machine can build the folder: macOS with clang.
fn can_build() -> bool {
    cfg!(target_os = "macos")
        && Command::new("clang")
            .arg("--version")
            .output()
            .is_ok_and(|o| o.status.success())
}

/// Builds the folder with the printed line run word for word, `-Wall -Wextra -Werror` added, with `main` as its
/// `main.c` (none: the file is left out of the line). The binary's path, or the compiler's words.
fn build(folder: &Path, line: &str, main: Option<&Path>) -> Result<PathBuf, String> {
    let words: Vec<&str> = line.split_whitespace().collect();
    assert_eq!(words[0], "cc");
    let name = words[words.iter().position(|w| *w == "-o").expect("-o") + 1];
    let mut cmd = Command::new("clang");
    cmd.current_dir(folder).args(["-Wall", "-Wextra", "-Werror"]);
    for w in &words[1..] {
        if *w == "main.c" && main.is_none() {
            continue;
        }
        cmd.arg(w);
    }
    if let Some(m) = main {
        std::fs::copy(m, folder.join("main.c")).expect("main.c");
    } else {
        let _ = std::fs::remove_file(folder.join("main.c"));
    }
    let o = cmd.output().expect("clang");
    if o.status.success() && o.stderr.is_empty() {
        Ok(folder.join(name))
    } else {
        Err(all(&o))
    }
}

fn app(binary: &Path, dir: &Path, args: &[&str]) -> Output {
    Command::new(binary)
        .current_dir(dir)
        .args(args)
        .output()
        .expect("run the app")
}

fn replays(file: &Path, record: &Path, engine: &str) -> Output {
    wb(&[
        "bench",
        "play",
        file.to_str().expect("utf-8"),
        "--replay",
        record.to_str().expect("utf-8"),
        "--engine",
        engine,
    ])
}

fn replays_everywhere(file: &Path, record: &Path) {
    for engine in ["tree", "wasm", "c"] {
        let o = replays(file, record, engine);
        assert_eq!(code(&o), 0, "the record must replay on {engine}: {}", all(&o));
    }
}

/// `(width, height)` of a PNG, after its signature and IHDR are checked.
fn png_size(path: &Path) -> (u32, u32) {
    let b = std::fs::read(path).expect("the shot");
    assert_eq!(&b[..8], b"\x89PNG\r\n\x1a\n", "a PNG signature");
    assert_eq!(&b[12..16], b"IHDR");
    let n = |i: usize| u32::from_be_bytes(b[i..i + 4].try_into().expect("4 bytes"));
    (n(16), n(20))
}

/// The inputs of a record's log that a person (or `--do`) made: `<T> <name> <the record, canonical JSON>`, in order,
/// leaving out the host's own (a decode, an encode, a save's outcome) which only a Program that asks for one has.
fn made(record: &Path, names: &[&str]) -> Vec<String> {
    let v = parse(&std::fs::read_to_string(record).expect("the record")).expect("a JSON record");
    let log = v.get("log").expect("the record's log");
    let Some(Value::Array(inputs)) = log.get("inputs") else {
        panic!("a log with inputs")
    };
    inputs
        .iter()
        .filter_map(|i| {
            let name = match i.get("name") {
                Some(Value::String(n)) => n.clone(),
                _ => return None,
            };
            let t = match i.get("T") {
                Some(Value::String(t)) => t.clone(),
                _ => return None,
            };
            names
                .contains(&name.as_str())
                .then(|| format!("{t} {name} {}", canonical(i.get("value").expect("a value"))))
        })
        .collect()
}

/// What `--report` printed: the value of `key=`.
fn reported(stderr: &str, key: &str) -> f64 {
    let at = stderr
        .find(&format!("{key}="))
        .unwrap_or_else(|| panic!("no {key} in {stderr}"))
        + key.len()
        + 1;
    stderr[at..]
        .split_whitespace()
        .next()
        .expect("a value")
        .parse()
        .unwrap_or_else(|_| panic!("{key} is a number in {stderr}"))
}

// ---- the folder ----

#[test]
fn the_folder_has_the_platform_the_facts_and_no_main_c() {
    let dir = scratch("folder");
    let (folder, o) = export(&dir, &fixture("countdown.bench"), &[]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    for f in [
        "countdown.h",
        "countdown.c",
        "wb.h",
        "wb_cli.h",
        "wb_app.h",
        "wb_macos.h",
        "platform_macos.h",
        "platform_macos.m",
        "platform_macos_run.c",
        "platform_cli.c",
        "platform_pictures_stb.c",
        "vendor/stb_image_write.h",
        "README",
    ] {
        assert!(folder.join(f).is_file(), "missing {f}: {}", all(&o));
    }
    assert!(!folder.join("main.c").exists(), "the export writes no main.c");
    let line = cc_line(&o);
    for word in [
        "-std=c11",
        "-O1",
        "-ffp-contract=off",
        "-fobjc-arc",
        "-lm",
        "platform_macos.m",
    ] {
        assert!(line.split_whitespace().any(|w| w == word), "{word} in {line}");
    }
    for fw in ["Cocoa", "QuartzCore"] {
        assert!(line.contains(&format!("-framework {fw}")), "{fw} in {line}");
    }
    let readme = std::fs::read_to_string(folder.join("README")).expect("README");
    assert!(readme.contains(&line), "the README prints the build line");
    for flag in ["--frames", "--shot", "--record", "--headless"] {
        assert!(readme.contains(flag), "the README says {flag}");
    }
}

#[test]
fn a_second_export_leaves_main_c_alone() {
    let dir = scratch("again");
    let file = fixture("countdown.bench");
    let (folder, o) = export(&dir, &file, &[]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    std::fs::write(folder.join("main.c"), "/* mine */\n").expect("main.c");
    std::fs::write(folder.join("platform_macos.m"), "/* edited */\n").expect("edit");
    let (_, o) = export(&dir, &file, &[]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert_eq!(
        std::fs::read_to_string(folder.join("main.c")).expect("main.c"),
        "/* mine */\n"
    );
    assert!(
        std::fs::read_to_string(folder.join("platform_macos.m"))
            .expect("platform")
            .contains("platform_macos.m: the window"),
        "the kit's own files are written again"
    );
}

#[test]
fn the_files_of_a_program_with_a_file_input_are_offered_by_the_platform() {
    let dir = scratch("files");
    let (folder, o) = export(&dir, &example("photo-filter/photo.bench"), &[]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let app_h = std::fs::read_to_string(folder.join("wb_app.h")).expect("wb_app.h");
    assert!(app_h.contains("\"source\", \"Choose a picture\""), "{app_h}");
    assert!(app_h.contains("\".jpg\", \".jpeg\", \".png\""), "{app_h}");
    assert!(app_h.contains("photo_give_source"), "{app_h}");
    assert!(app_h.contains("#define WB_APP_PICTURES 1"), "{app_h}");
    assert!(
        folder.join("platform_pictures_wuffs.c").is_file(),
        "the decoder is in the folder"
    );
}

// ---- the refusals ----

#[test]
fn a_workbench_a_build_flag_and_a_folder_file_name_are_refused() {
    let dir = scratch("refused");
    let file = fixture("countdown.bench");
    let f = file.to_str().expect("utf-8");
    let o = wb(&["export", "c", f, "--platform", "macos", "--workbench", "w"]);
    assert_eq!(code(&o), 2, "{}", all(&o));
    assert!(all(&o).contains("one Program, not a workbench"), "{}", all(&o));
    let o = wb(&["export", "c", f, "--platform", "macos", "--build"]);
    assert_eq!(code(&o), 2, "{}", all(&o));
    assert!(all(&o).contains("--build"), "{}", all(&o));
    for name in ["platform_macos", "wb_macos", "wb_app", "main"] {
        let source = std::fs::read_to_string(&file)
            .expect("fixture")
            .replace("Countdown", "Thing")
            .replace("pub let countdown", &format!("pub let {name}"));
        let path = dir.join(format!("{name}.bench"));
        std::fs::write(&path, source).expect("write");
        let (_, o) = export(&dir, &path, &[]);
        assert_eq!(code(&o), 1, "`{name}` must be refused: {}", all(&o));
        assert!(
            all(&o).contains("name of one of the export's own files"),
            "{name}: {}",
            all(&o)
        );
    }
}

#[test]
fn help_says_what_the_macos_platform_is() {
    let o = wb(&["help", "export"]);
    let said = all(&o);
    for part in [
        "--platform cli|esp32-c3|macos",
        "platform_macos.m",
        "--frames <n>",
        "--headless",
        "wb_macos_draw",
    ] {
        assert!(said.contains(part), "`wb help export` says {part}: {said}");
    }
    let o = wb(&["export", "c", "x.bench", "--platform", "windows"]);
    assert_eq!(code(&o), 2);
    assert!(all(&o).contains("`macos`"), "{}", all(&o));
}

// ---- the build ----

#[test]
fn the_folder_builds_as_printed_with_and_without_a_main_c_warning_free() {
    if !can_build() {
        eprintln!("SKIPPED: this test builds the macOS folder and needs macOS with clang");
        return;
    }
    let dir = scratch("build");
    let (folder, o) = export(&dir, &fixture("countdown.bench"), &[]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let line = cc_line(&o);
    // without a main.c: the weak defaults of every seam, a black canvas
    let bare = build(&folder, &line, None).unwrap_or_else(|e| panic!("without main.c: {e}"));
    let ran = app(&bare, &dir, &["--headless", "--frames", "3", "--shot", "bare.png"]);
    assert_eq!(code(&ran), 0, "{}", all(&ran));
    assert_eq!(png_size(&dir.join("bare.png")), (256, 256), "the default canvas");
    // with one
    let mine = build(&folder, &line, Some(&fixture("countdown_main.c"))).unwrap_or_else(|e| panic!("with main.c: {e}"));
    let ran = app(&mine, &dir, &["--headless", "--frames", "3", "--shot", "mine.png"]);
    assert_eq!(code(&ran), 0, "{}", all(&ran));
    assert_eq!(png_size(&dir.join("mine.png")), (32, 8), "main.c's canvas");
}

#[test]
fn a_trap_says_where_and_leaves_a_record_that_replays_to_it() {
    if !can_build() {
        eprintln!("SKIPPED: this test builds the macOS folder and needs macOS with clang");
        return;
    }
    let dir = scratch("trap");
    let file = fixture("countdown.bench");
    let (folder, o) = export(&dir, &file, &[]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let bin = build(&folder, &cc_line(&o), Some(&fixture("countdown_main.c"))).expect("builds");
    let ran = app(
        &bin,
        &dir,
        &[
            "--headless",
            "--fast",
            "--frames",
            "50",
            "--record",
            "rec.json",
            "--shot",
            "trap.png",
        ],
    );
    let said = String::from_utf8_lossy(&ran.stderr).into_owned();
    assert_eq!(code(&ran), 1, "a trap is exit 1: {said}");
    for part in [
        "trap kind=division-by-zero",
        "countdown.bench",
        "line=13",
        "column=14",
        "function=",
    ] {
        assert!(said.contains(part), "the trap line says {part}: {said}");
    }
    assert_eq!(png_size(&dir.join("trap.png")), (32, 8), "the last picture is kept");
    assert!(reported(&said, "steps") >= 5.0, "{said}");
    let record = dir.join("rec.json");
    let text = std::fs::read_to_string(&record).expect("the record");
    assert!(
        text.contains("\"stopped\":\"1/10\""),
        "the record is whole and says it stopped at the sixth instant (T = 5 x 1/50 s): {text}"
    );
    for engine in ["tree", "c"] {
        let o = replays(&file, &record, engine);
        assert_eq!(code(&o), 0, "the record replays on {engine}: {}", all(&o));
    }
}

#[test]
fn a_bad_flag_is_exit_2_and_names_it() {
    if !can_build() {
        eprintln!("SKIPPED: this test builds the macOS folder and needs macOS with clang");
        return;
    }
    let dir = scratch("flags");
    let (folder, o) = export(&dir, &fixture("countdown.bench"), &[]);
    let bin = build(&folder, &cc_line(&o), None).expect("builds");
    for (args, said) in [
        (vec!["--nope"], "`--nope` is not a flag"),
        (vec!["--frames", "0"], "`--frames` takes a number"),
        (vec!["--fast"], "`--fast` needs `--frames"),
        (vec!["--headless", "--memory", "1k"], "is under the"),
    ] {
        let ran = app(&bin, &dir, &args);
        assert_eq!(code(&ran), 2, "{args:?}: {}", all(&ran));
        assert!(all(&ran).contains(said), "{args:?} says {said}: {}", all(&ran));
    }
}

#[test]
fn a_window_opens_and_shows_frames_or_the_session_has_no_window_server() {
    if !can_build() {
        eprintln!("SKIPPED: this test builds the macOS folder and needs macOS with clang");
        return;
    }
    let dir = scratch("window");
    let (folder, o) = export(&dir, &fixture("countdown.bench"), &[]);
    let bin = build(&folder, &cc_line(&o), Some(&fixture("countdown_main.c"))).expect("builds");
    let ran = app(&bin, &dir, &["--frames", "10", "--shot", "win.png"]);
    if code(&ran) == 3 {
        eprintln!(
            "SKIPPED LOUDLY: no window server in this session, so no window was opened and nothing about the window was tested: {}",
            all(&ran)
        );
        return;
    }
    assert!(code(&ran) == 0 || code(&ran) == 1, "the window ran: {}", all(&ran));
    assert_eq!(png_size(&dir.join("win.png")), (32, 8));
}

// ---- the founding readers (prerelease: each builds and replays on three engines) ----

/// The tree takes 0.6 s a step over the 65,536 cells, so it replays a record of the first 60 frames (all 300 under
/// `WB_SWEEP=full`); wasm and c replay all 300. In a debug `wb` wasm is about as slow as the tree. The same suite's `macos.prerelease.js` replays a
/// 300-frame painted dish on the tree with a release `wb`.
#[test]
#[ignore = "prerelease"]
fn reaction_diffusion_runs_300_frames_and_its_record_replays_everywhere() {
    if !can_build() {
        eprintln!("SKIPPED: this test builds the macOS folder and needs macOS with clang");
        return;
    }
    let dir = scratch("dish");
    let file = example("reaction-diffusion/reaction.bench");
    let (folder, o) = export(&dir, &file, &[]);
    let bin = build(&folder, &cc_line(&o), Some(&fixture("dish_main.c"))).expect("builds");
    let run = |frames: usize, record: &str| {
        let frames = frames.to_string();
        let ran = app(
            &bin,
            &dir,
            &[
                "--headless",
                "--frames",
                &frames,
                "--record",
                record,
                "--shot",
                "dish.png",
            ],
        );
        assert_eq!(code(&ran), 0, "{}", all(&ran));
        assert_eq!(png_size(&dir.join("dish.png")), (256, 256));
        dir.join(record)
    };
    let whole = run(300, "rec.json");
    let short = run(wb_sweep::Sweep::new().count(60, 300), "short.json");
    for (engine, record) in [("wasm", &whole), ("c", &whole), ("tree", &short)] {
        let o = replays(&file, record, engine);
        assert_eq!(code(&o), 0, "the record must replay on {engine}: {}", all(&o));
    }
}

#[test]
#[ignore = "prerelease"]
fn chip8_runs_at_sixty_steps_a_second_given_a_rom_and_its_record_replays() {
    if !can_build() {
        eprintln!("SKIPPED: this test builds the macOS folder and needs macOS with clang");
        return;
    }
    let dir = scratch("chip8");
    let file = example("chip8/chip8.bench");
    let (folder, o) = export(&dir, &file, &[]);
    let bin = build(&folder, &cc_line(&o), Some(&fixture("chip8_main.c"))).expect("builds");
    let rom = fixture("ball.ch8");
    let ran = app(
        &bin,
        &dir,
        &[
            "--headless",
            "--open",
            rom.to_str().expect("utf-8"),
            "--frames",
            "180",
            "--record",
            "rec.json",
            "--shot",
            "c8.png",
        ],
    );
    assert_eq!(code(&ran), 0, "{}", all(&ran));
    let said = String::from_utf8_lossy(&ran.stderr).into_owned();
    let rate = reported(&said, "steps_per_s");
    assert!(
        (57.0..=63.0).contains(&rate),
        "60 steps a second at the clock's pace, not {rate}: {said}"
    );
    assert_eq!(reported(&said, "overruns"), 0.0, "{said}");
    assert_eq!(reported(&said, "slowed"), 0.0, "{said}");
    assert_eq!(png_size(&dir.join("c8.png")), (64, 32));
    replays_everywhere(&file, &dir.join("rec.json"));
}

#[test]
#[ignore = "prerelease"]
fn the_photo_filter_opens_a_png_and_its_record_with_the_decode_replays() {
    if !can_build() {
        eprintln!("SKIPPED: this test builds the macOS folder and needs macOS with clang");
        return;
    }
    let dir = scratch("photo");
    let file = example("photo-filter/photo.bench");
    let (folder, o) = export(&dir, &file, &[]);
    let bin = build(&folder, &cc_line(&o), Some(&fixture("photo_main.c"))).expect("builds");
    let png = fixture("swatch.png");
    let ran = app(
        &bin,
        &dir,
        &[
            "--headless",
            "--open",
            png.to_str().expect("utf-8"),
            "--frames",
            "30",
            "--record",
            "rec.json",
            "--shot",
            "photo.png",
        ],
    );
    assert_eq!(code(&ran), 0, "{}", all(&ran));
    assert_eq!(
        png_size(&dir.join("photo.png")),
        (192, 64),
        "the original and the result side by side"
    );
    replays_everywhere(&file, &dir.join("rec.json"));
}

// ---- the Controls: the panel's table, the key table and `--do` ----

/// Builds the rig (one of each Control) and runs it with `args`; the record, the stderr and the exit.
fn run_rig(tag: &str, args: &[&str]) -> (PathBuf, String, i32) {
    let dir = scratch(tag);
    let (folder, o) = export(&dir, &fixture("rig.bench"), &[]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let bin = build(&folder, &cc_line(&o), None).unwrap_or_else(|e| panic!("the rig builds: {e}"));
    let mut a = vec!["--headless", "--record", "rec.json"];
    a.extend_from_slice(args);
    let ran = app(&bin, &dir, &a);
    (
        dir.clone(),
        String::from_utf8_lossy(&ran.stderr).into_owned(),
        code(&ran),
    )
}

const RIG: [&str; 8] = ["level", "volts", "flag", "mode", "press", "note", "held", "pad"];

/// The rig's `to:` Controls the panel draws.
const RIG_TO: [&str; 13] = [
    "depth", "big", "gain", "cap", "pace", "armed", "quiet", "tone", "lean", "title", "soft", "zoom", "second",
];

#[test]
fn the_controls_of_a_program_make_the_panel_and_the_keys_and_the_readme_says_what_is_not_there() {
    let dir = scratch("panel");
    let (folder, o) = export(&dir, &fixture("rig.bench"), &[]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let table = std::fs::read_to_string(folder.join("controls_rig.c")).expect("controls_rig.c");
    for name in RIG.iter().chain(&RIG_TO) {
        assert!(
            table.contains(&format!("\"{name}\"")),
            "`{name}` is in the panel's table"
        );
    }
    for name in ["tint", "period"] {
        assert!(!table.contains(&format!("\"{name}\"")), "`{name}` has no widget");
    }
    assert!(
        table.contains("rig_give_note(run, (int32_t)v[0].i, v[1].b, (rig_Mode)v[2].member, v[3].str)"),
        "{table}"
    );
    assert!(
        table.contains("rig_adjust_cap(run, !v[0].none, ") && table.contains("rig_adjust_title(run, v[0].str)"),
        "a `to:` row gives by its adjust: {table}"
    );
    assert!(
        table.contains("rig_builder(run)"),
        "a `to:` row reads the builder: {table}"
    );
    for (code, what) in [
        ("KeyZ", "WBC_T_DOWN"),
        ("KeyF", "WBC_T_TOGGLE"),
        ("Digit3", "WBC_T_TRIGGER"),
        ("KeyD", "WBC_T_BUTTON"),
        ("KeyJ", "WBC_T_DOWN"),
    ] {
        assert!(
            table.contains(&format!("{{\"{code}\", ")) && table.contains(what),
            "{code} binds {what}"
        );
    }
    let readme = std::fs::read_to_string(folder.join("README")).expect("README");
    for said in [
        "Adjustable, not drawn",
        "tint: the panel has no `.vector` widget yet; main.c sets it with `rig_adjust_tint`",
        "Not adjustable",
        "`period` is not live in the app: the clock reads it",
        "fixed for good",
        "KeyF: flips `flag`",
        "KeyJ: steps `depth` down",
        "`--do <n>:<control>=<value>`",
        "\"kind\":\"target\"",
        "`wb_app_run` is your Program's `rig_run`",
        "ends only by `--frames",
    ] {
        assert!(readme.contains(said), "the README says {said}: {readme}");
    }
    assert!(
        !readme.contains("an app has no source"),
        "a live `to:` Control is in the app: {readme}"
    );
    // CHIP-8's speed and style are `to:` Controls in its panel, beside its hex pad
    let (folder, o) = export(&dir, &example("chip8/chip8.bench"), &[]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let table = std::fs::read_to_string(folder.join("controls_machine.c")).expect("controls");
    assert!(table.contains("\"speed\"") && table.contains("\"style\""));
    assert!(table.contains("\"keys\"") && table.contains("\"command\"") && table.contains("\"rom\""));
    assert_eq!(
        table.matches("WBC_T_TRIGGER").count(),
        16,
        "sixteen keys play the hex pad"
    );
}

#[test]
fn do_actions_drive_every_kind_of_control_and_the_record_replays() {
    if !can_build() {
        eprintln!("SKIPPED: this test builds the macOS folder and needs macOS with clang");
        return;
    }
    let (dir, said, exit) = run_rig(
        "rig",
        &[
            "--frames",
            "30",
            "--shown",
            "--do",
            "1:level=7",
            "--do",
            "2:volts=42.5",
            "--do",
            "3:flag=true",
            "--do",
            "4:mode=high",
            "--do",
            "5:note=4,true,low,hello",
            "--do",
            "6:+KeyX",
            "--do",
            "6:-KeyX",
            "--do",
            "7:+KeyF",
            "--do",
            "7:-KeyF",
            "--do",
            "8:+ArrowLeft",
            "--do",
            "8:-ArrowLeft",
            "--do",
            "9:+KeyA",
            "--do",
            "9:+KeyD",
            "--do",
            "10:-KeyA",
            "--do",
            "11:-KeyD",
            "--do",
            "12:+Digit2",
            "--do",
            "12:+Digit3",
            "--do",
            "13:release",
            "--do",
            "20:press",
        ],
    );
    assert_eq!(exit, 0, "{said}");
    let record = dir.join("rec.json");
    let want = [
        "1/50 level {\"value\":7}",
        "1/25 volts {\"value\":42.5}",
        "3/50 flag {\"value\":true}",
        "2/25 mode {\"value\":\"high\"}",
        "1/10 note {\"loud\":true,\"mode\":\"low\",\"which\":4,\"word\":\"hello\"}",
        // a key steps a number by one (from 7), flips a toggle (true to false), moves a choice (high to mid)
        "3/25 level {\"value\":8}",
        "7/50 flag {\"value\":false}",
        "4/25 mode {\"value\":\"mid\"}",
        // a place held by a key: both buttons are down, then each goes up on its own
        "9/50 held {\"left\":true,\"right\":true}",
        "1/5 held {\"left\":false,\"right\":true}",
        "11/50 held {\"left\":false,\"right\":false}",
        "6/25 pad {\"index\":1,\"on\":true,\"velocity\":1}",
        "6/25 pad {\"index\":2,\"on\":true,\"velocity\":1}",
        // a lost focus lets both triggers go
        "13/50 pad {\"index\":1,\"on\":false,\"velocity\":1}",
        "13/50 pad {\"index\":2,\"on\":false,\"velocity\":1}",
        "2/5 press {}",
    ];
    assert_eq!(made(&record, &RIG), want);
    // a Reset moved every widget back, through `shows:`: what the Controls show at the end is the first values
    assert!(
        said.contains("rig: shown level=3 volts=5 flag=false mode=low"),
        "{said}"
    );
    replays_everywhere(&fixture("rig.bench"), &record);
}

#[test]
fn a_place_held_by_two_sources_is_one_hold_and_a_key_up_that_was_never_down_is_nothing() {
    if !can_build() {
        eprintln!("SKIPPED: this test builds the macOS folder and needs macOS with clang");
        return;
    }
    // KeyA twice down (two sources are one hold: one record), up once (still held), up again (off); a lone up sends nothing
    let (dir, said, exit) = run_rig(
        "holds",
        &[
            "--frames",
            "12",
            "--do",
            "1:+KeyA",
            "--do",
            "2:+KeyA",
            "--do",
            "3:held.left=down",
            "--do",
            "4:-KeyA",
            "--do",
            "5:held.left=up",
            "--do",
            "6:-KeyD",
            "--do",
            "7:-Digit4",
        ],
    );
    assert_eq!(exit, 0, "{said}");
    assert_eq!(
        made(&dir.join("rec.json"), &RIG),
        [
            "1/50 held {\"left\":true,\"right\":false}",
            // the keyboard's A is still down when the pointer's hold on the same button lets go, and the other way: the
            // last up sends the off
            "1/10 held {\"left\":false,\"right\":false}",
        ]
    );
}

#[test]
fn a_bad_action_is_exit_2_and_names_the_action() {
    if !can_build() {
        eprintln!("SKIPPED: this test builds the macOS folder and needs macOS with clang");
        return;
    }
    let dir = scratch("bad-do");
    let (folder, o) = export(&dir, &fixture("rig.bench"), &[]);
    let bin = build(&folder, &cc_line(&o), None).expect("the rig builds");
    for (action, said) in [
        ("1:nosuch=1", "`nosuch=1` is no Control of this Program"),
        ("1:level=abc", "`abc` is not a number"),
        ("1:level=2.5", "`2.5` is not a whole number"),
        ("1:mode=purple", "`purple` is no member"),
        ("1:+NoKey", "`NoKey` is no key"),
        ("1:held=down", "is held"),
        ("1:tint=2", "is no Control of this Program"),
        ("1:depth=none", "`none` is not a number"),
    ] {
        let ran = app(&bin, &dir, &["--headless", "--frames", "3", "--do", action]);
        let err = String::from_utf8_lossy(&ran.stderr).into_owned();
        assert_eq!(code(&ran), 2, "{action}: {err}");
        assert!(err.contains(said), "{action} says {said}: {err}");
    }
}

// ---- the live `to:` Controls ----

#[test]
fn the_to_controls_play_by_do_show_by_shown_and_replay_everywhere() {
    if !can_build() {
        eprintln!("SKIPPED: this test builds the macOS folder and needs macOS with clang");
        return;
    }
    let (dir, said, exit) = run_rig(
        "to",
        &[
            "--frames",
            "20",
            "--shown",
            "--do",
            "1:depth=5",
            "--do",
            "1:big=123456",
            "--do",
            "2:gain=1500000",
            "--do",
            "2:cap=0.0301",
            "--do",
            "3:pace=6.5",
            "--do",
            "3:armed=true",
            "--do",
            "4:quiet=true",
            "--do",
            "4:tone=high",
            "--do",
            "5:lean=mid",
            "--do",
            "5:title=a \"b\", c",
            "--do",
            "6:pace=none",
            "--do",
            "7:quiet=none",
            // past a range and past an int: refused, and nothing logged
            "--do",
            "8:depth=12",
            "--do",
            "8:big=5000000000",
            "--do",
            "9:soft=0.1",
            "--do",
            "10:zoom=4",
            "--do",
            "10:second=7",
        ],
    );
    assert_eq!(exit, 0, "{said}");
    for refused in ["8:depth=12", "8:big=5000000000"] {
        assert!(said.contains(&format!("--do {refused} was refused")), "{said}");
    }
    let shown = "depth=5 big=123456 gain=1500000 cap=0.0301 pace=none armed=true quiet=none tone=high lean=mid title=\"a \\\"b\\\", c\" soft=0.1 zoom=4 second=7\n";
    assert!(said.contains(shown), "{shown} in {said}");
    let record = dir.join("rec.json");
    assert_eq!(
        made(&record, &[&RIG_TO[..], &["look.zoom", "items[1].r"]].concat()),
        [
            "1/50 depth 5",
            "1/50 big 123456",
            "1/25 gain 1500000",
            "1/25 cap 0.0301",
            "3/50 pace 6.5",
            "3/50 armed true",
            "2/25 quiet true",
            "2/25 tone \"high\"",
            "1/10 lean \"mid\"",
            "1/10 title \"a \\\"b\\\", c\"",
            "3/25 pace null",
            "7/50 quiet null",
            "9/50 soft 0.1",
            "1/5 look.zoom 4",
            "1/5 items[1].r 7",
        ]
    );
    replays_everywhere(&fixture("rig.bench"), &record);
    // a text is shown whole, past the 256 bytes of a small buffer
    let long = "\u{e9}".repeat(300);
    let set = format!("1:title={long}");
    let (_, said, exit) = run_rig("to-long", &["--frames", "4", "--shown", "--do", &set]);
    assert_eq!(exit, 0, "{said}");
    assert!(said.contains(&format!("title=\"{long}\"")), "{said}");
}

#[test]
fn a_to_control_moved_by_main_c_moves_its_widget_and_a_key_nudges_from_there() {
    if !can_build() {
        eprintln!("SKIPPED: this test builds the macOS folder and needs macOS with clang");
        return;
    }
    let dir = scratch("seam");
    let (folder, o) = export(&dir, &fixture("rig.bench"), &[]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let bin = build(&folder, &cc_line(&o), Some(&fixture("rig_main.c"))).expect("builds");
    let ran = app(
        &bin,
        &dir,
        &[
            "--headless",
            "--frames",
            "6",
            "--shown",
            "--do",
            "2:+KeyM",
            "--do",
            "2:-KeyM",
        ],
    );
    let said = String::from_utf8_lossy(&ran.stderr).into_owned();
    assert_eq!(code(&ran), 0, "{said}");
    assert!(said.contains(" depth=7 "), "main.c moved the widget: {said}");
    // a key before the next step nudges from what main.c set, and an auto number from the Program's pick
    let ran = app(
        &bin,
        &dir,
        &[
            "--headless",
            "--frames",
            "6",
            "--shown",
            "--record",
            "rec.json",
            "--do",
            "2:+KeyM",
            "--do",
            "2:+KeyK",
            "--do",
            "3:+Period",
        ],
    );
    let said = String::from_utf8_lossy(&ran.stderr).into_owned();
    assert_eq!(code(&ran), 0, "{said}");
    assert!(said.contains(" depth=8 ") && said.contains(" pace=43 "), "{said}");
    assert_eq!(
        made(&dir.join("rec.json"), &["depth", "pace"]),
        ["1/25 depth 8", "3/50 pace 43"]
    );
}

#[test]
fn the_loan_explorer_is_moved_on_a_demand_clock_and_auto_is_none() {
    if !can_build() {
        eprintln!("SKIPPED: this test builds the macOS folder and needs macOS with clang");
        return;
    }
    let dir = scratch("loan");
    let file = example("loan-explorer/loan-explorer.bench");
    let (folder, o) = export(&dir, &file, &["--program", "first"]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let bin = build(&folder, &cc_line(&o), None).expect("builds");
    let ran = app(
        &bin,
        &dir,
        &[
            "--headless",
            "--frames",
            "3",
            "--do",
            "0:years=15",
            "--do",
            "1:payment=1800",
            "--do",
            "2:payment=none",
            "--record",
            "rec.json",
            "--shown",
        ],
    );
    let said = String::from_utf8_lossy(&ran.stderr).into_owned();
    assert_eq!(code(&ran), 0, "{said}");
    assert!(
        said.contains("first: shown principal=350000 rate=6.5 years=15 extra=0 biweekly=false payment=none"),
        "{said}"
    );
    let record = dir.join("rec.json");
    assert_eq!(
        made(&record, &["years", "payment"]),
        ["1/1000 years 15", "1/500 payment 1800", "3/1000 payment null"]
    );
    replays_everywhere(&file, &record);
}

// ---- the readers' Controls (prerelease) ----

#[test]
#[ignore = "prerelease"]
fn the_photo_filter_is_moved_by_its_panel_and_agrees_with_every_engine() {
    if !can_build() {
        eprintln!("SKIPPED: this test builds the macOS folder and needs macOS with clang");
        return;
    }
    let dir = scratch("photo-panel");
    let file = example("photo-filter/photo.bench");
    let (folder, o) = export(&dir, &file, &[]);
    let bin = build(&folder, &cc_line(&o), Some(&fixture("photo_main.c"))).expect("builds");
    let png = fixture("swatch.png");
    let ran = app(
        &bin,
        &dir,
        &[
            "--headless",
            "--open",
            png.to_str().expect("utf-8"),
            "--saves",
            "saved",
            "--frames",
            "60",
            "--record",
            "rec.json",
            "--shot",
            "photo.png",
            "--shown",
            "--do",
            "5:brightness=40",
            "--do",
            "8:contrast=-20",
            "--do",
            "9:blur=3",
            "--do",
            "10:gray=true",
            "--do",
            "12:save",
        ],
    );
    let said = String::from_utf8_lossy(&ran.stderr).into_owned();
    assert_eq!(code(&ran), 0, "{said}");
    assert!(
        said.contains("photo: shown brightness=40 contrast=-20 blur=3 gray=true"),
        "{said}"
    );
    assert!(
        dir.join("saved/swatch-edited.png").is_file(),
        "the Save wrote its file: {said}"
    );
    let record = dir.join("rec.json");
    assert_eq!(
        made(&record, &["source", "brightness", "contrast", "blur", "gray", "save"])[1..],
        [
            "1/12 brightness {\"value\":40}",
            "2/15 contrast {\"value\":-20}",
            "3/20 blur {\"value\":3}",
            "1/6 gray {\"value\":true}",
            "1/5 save {}",
        ]
    );
    replays_everywhere(&file, &record);
    // a Reset: the sliders go back through `shows:`
    let ran = app(
        &bin,
        &dir,
        &[
            "--headless",
            "--open",
            png.to_str().expect("utf-8"),
            "--frames",
            "30",
            "--shown",
            "--do",
            "5:brightness=40",
            "--do",
            "10:gray=true",
            "--do",
            "20:reset",
        ],
    );
    let said = String::from_utf8_lossy(&ran.stderr).into_owned();
    assert!(
        said.contains("photo: shown brightness=0 contrast=0 blur=0 gray=false"),
        "{said}"
    );
}

#[test]
#[ignore = "prerelease"]
fn chip8s_hex_pad_plays_from_the_keyboard_with_no_main_c_key_code_and_a_lost_focus_lets_go() {
    if !can_build() {
        eprintln!("SKIPPED: this test builds the macOS folder and needs macOS with clang");
        return;
    }
    let dir = scratch("chip8-keys");
    let file = example("chip8/chip8.bench");
    let (folder, o) = export(&dir, &file, &[]);
    let main = fixture("chip8_main.c");
    assert!(
        !std::fs::read_to_string(&main).expect("main.c").contains("wb_macos_key"),
        "the fixture has no key code"
    );
    let bin = build(&folder, &cc_line(&o), Some(&main)).expect("builds");
    let rom = fixture("ball.ch8");
    let ran = app(
        &bin,
        &dir,
        &[
            "--headless",
            "--open",
            rom.to_str().expect("utf-8"),
            "--frames",
            "30",
            "--record",
            "rec.json",
            "--do",
            "3:+Digit1",
            "--do",
            "6:-Digit1",
            "--do",
            "8:+KeyQ",
            "--do",
            "10:release",
            "--do",
            "12:command=pause",
            "--do",
            "14:command=pause",
        ],
    );
    assert_eq!(code(&ran), 0, "{}", all(&ran));
    let record = dir.join("rec.json");
    assert_eq!(
        made(&record, &["keys", "command"]),
        [
            "1/20 keys {\"index\":1,\"on\":true,\"velocity\":1}",
            "1/10 keys {\"index\":1,\"on\":false,\"velocity\":1}",
            "2/15 keys {\"index\":4,\"on\":true,\"velocity\":1}",
            "1/6 keys {\"index\":4,\"on\":false,\"velocity\":1}",
            "1/5 command {\"what\":\"pause\"}",
            "7/30 command {\"what\":\"pause\"}",
        ]
    );
    replays_everywhere(&file, &record);
}

#[test]
#[ignore = "prerelease"]
fn the_lens_program_exported_alone_agrees_with_every_engine_on_its_sliders_and_key_nudges() {
    if !can_build() {
        eprintln!("SKIPPED: this test builds the macOS folder and needs macOS with clang");
        return;
    }
    let dir = scratch("lens");
    let file = example("virtual-camera/virtual-camera.bench");
    let (folder, o) = export(&dir, &file, &["--program", "camera"]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let table = std::fs::read_to_string(folder.join("controls_camera.c")).expect("controls");
    assert_eq!(
        table.matches(", true, false,").count(),
        3,
        "three log sliders (focal, focus, aperture): {table}"
    );
    let bin = build(&folder, &cc_line(&o), None).expect("builds");
    let ran = app(
        &bin,
        &dir,
        &[
            "--headless",
            "--frames",
            "30",
            "--record",
            "rec.json",
            "--shown",
            "--do",
            "2:focal=100",
            "--do",
            "3:aperture=4",
            "--do",
            "4:+KeyA",
            "--do",
            "6:-KeyA",
            "--do",
            "7:nudge.zoomIn=down",
            "--do",
            "9:nudge.zoomIn=up",
            "--do",
            "11:choose=2",
        ],
    );
    let said = String::from_utf8_lossy(&ran.stderr).into_owned();
    assert_eq!(code(&ran), 0, "{said}");
    let record = dir.join("rec.json");
    let inputs = made(&record, &["focal", "aperture", "nudge", "choose"]);
    assert_eq!(
        inputs.len(),
        7,
        "two sliders, four nudge records (A down and up, zoom in down and up), a preset: {inputs:?}"
    );
    assert!(inputs[0].ends_with("focal {\"value\":100}"), "{inputs:?}");
    assert!(inputs[2].contains("\"nearer\":true"), "{inputs:?}");
    assert!(inputs[6].ends_with("choose {\"which\":2}"), "{inputs:?}");
    replays_everywhere(&file, &record);
}
