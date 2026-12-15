//! `wb export c --platform macos`: the folder, its refusals, the build line it prints and what the built app does. The
//! quick tests hold the folder, the refusals and one small build; the `prerelease` ones build the founding readers
//! (reaction-diffusion, CHIP-8, the photo filter) and replay their records on the tree, wasm and c engines. Every test
//! that builds runs the app with `--headless`, which needs no window server, except `a_window_opens...`, which opens
//! one and says so loudly, and passes, when the session has none.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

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
    let ran = app(
        &bin,
        &dir,
        &[
            "--headless",
            "--frames",
            "300",
            "--record",
            "rec.json",
            "--shot",
            "dish.png",
        ],
    );
    assert_eq!(code(&ran), 0, "{}", all(&ran));
    assert_eq!(png_size(&dir.join("dish.png")), (256, 256));
    replays_everywhere(&file, &dir.join("rec.json"));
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
