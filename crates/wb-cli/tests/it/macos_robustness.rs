//! What the macOS platform promises when a run goes wrong: a Program slower than its clock, a demand clock with
//! `--frames`, a signal, a full queue, a Control too big for the platform's arrays, flags that cannot be kept. Each
//! began as a review probe that failed on the first platform commits. Every test runs `--headless` but the windowed
//! signal test, which opens a window for a moment (and passes without asserting where there is no window server).

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn wb(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_wb"))
        .args(args)
        .env("WB_C_CACHE", Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-c"))
        .output()
        .expect("run wb")
}

fn scratch(tag: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("wb-revmac-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch");
    dir
}

/// Exports `source` for macOS with `main_c` and builds it; the binary's path.
fn build(dir: &Path, source: &str, main_c: &str) -> PathBuf {
    build_with(dir, source, main_c, &[])
}

/// [`build`] with more compiler flags (a sanitizer).
fn build_with(dir: &Path, source: &str, main_c: &str, flags: &[&str]) -> PathBuf {
    let file = dir.join("p.bench");
    std::fs::write(&file, source).expect("write");
    let folder = dir.join("folder");
    let o = wb(&[
        "export",
        "c",
        file.to_str().expect("utf-8"),
        "--platform",
        "macos",
        "--out",
        folder.to_str().expect("utf-8"),
    ]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let line = String::from_utf8_lossy(&o.stdout)
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with("cc "))
        .expect("cc line")
        .to_string();
    std::fs::write(folder.join("main.c"), main_c).expect("main.c");
    let words: Vec<&str> = line.split_whitespace().collect();
    let name = words[words.iter().position(|w| *w == "-o").expect("-o") + 1];
    let c = Command::new("clang")
        .current_dir(&folder)
        .args(&words[1..])
        .args(flags)
        .output()
        .expect("clang");
    assert!(c.status.success(), "{}", String::from_utf8_lossy(&c.stderr));
    folder.join(name)
}

const SLOW: &str = "bench 1

record State { n: int = 0, acc: int = 0 }

pub builder Slow {}

pub language Slow {
  fn clock(p: Slow) -> Clock { return .tick(seconds: 0.002) }
  fn init(p: Slow) -> State { return State() }
  fn step(st: inout State, p: Slow) {
    var i = 0
    while i < 4000000 {
      st.acc += i % 7
      i += 1
    }
    st.n += 1
  }
}

pub let slow = Slow()
";

const COUNT_DRAWS: &str = "#include <stdio.h>
#include \"wb_macos.h\"
void wb_macos_draw(wb_app_run *run, wb_canvas *canvas) {
  (void)run; (void)canvas;
  fprintf(stderr, \"DRAWN\\n\");
}
";

/// A Program whose step costs more than its period must still show its picture: the README promises \"at most 1/15 s
/// behind: ... runs slow and does not skip\". The catch-up cap is applied once per outer pass, not inside the loop that
/// runs the due steps, so with a step slower than its period that loop never returns to draw.
#[test]
fn a_program_slower_than_its_clock_still_draws_while_it_runs() {
    let dir = scratch("spiral");
    let bin = build(&dir, SLOW, COUNT_DRAWS);
    let o = Command::new(&bin)
        .current_dir(&dir)
        .args(["--headless", "--frames", "120"])
        .output()
        .expect("run");
    let said = String::from_utf8_lossy(&o.stderr).into_owned();
    let draws = said.matches("DRAWN").count();
    // 120 steps at >= 2 ms each is more than 1/15 s of work: a run that honors its cap draws several times.
    assert!(draws >= 4, "drawn {draws} times in 120 steps: {said}");
    assert!(!said.contains("slowed=0"), "the run said it was slowed: {said}");
}

/// A demand-clock Program with `--frames` and nothing to give it never reaches its frames: the run waits for an
/// event forever. An agent's headless run has no one to wake it.
#[test]
fn a_frames_run_of_a_demand_program_ends() {
    let dir = scratch("demand");
    let src = SLOW.replace("  fn clock(p: Slow) -> Clock { return .tick(seconds: 0.002) }\n", "");
    let bin = build(&dir, &src, "#include \"wb_macos.h\"\n");
    let mut child = Command::new(&bin)
        .current_dir(&dir)
        .args(["--headless", "--frames", "3"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn");
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(10) {
        if let Some(status) = child.try_wait().expect("wait") {
            assert_eq!(
                status.code(),
                Some(0),
                "a demand Program with nothing to give ends cleanly"
            );
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = child.kill();
    let _ = child.wait();
    panic!("--frames 3 on a demand Program was still waiting after 10 s");
}

/// Runs `bin` headless with a record until it has been going for a moment, signals it, and gives its exit code.
fn signalled_run(tag: &str, signal: &str) -> (Option<i32>, String) {
    let dir = scratch(tag);
    let src = SLOW.replace("4000000", "10");
    let bin = build(&dir, &src, "#include \"wb_macos.h\"\n");
    let mut child = Command::new(&bin)
        .current_dir(&dir)
        .args([
            "--headless",
            "--frames",
            "100000000",
            "--record",
            "rec.json",
            "--shot",
            "s.png",
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn");
    std::thread::sleep(Duration::from_millis(1500));
    let _ = Command::new("kill").arg(signal).arg(child.id().to_string()).status();
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(10) {
        if let Some(status) = child.try_wait().expect("wait") {
            assert!(dir.join("s.png").exists(), "the shot is written on a signal");
            return (
                status.code(),
                std::fs::read_to_string(dir.join("rec.json")).unwrap_or_default(),
            );
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = child.kill();
    let _ = child.wait();
    panic!("the app did not end within 10 s of {signal}");
}

#[test]
fn sigint_ends_the_run_through_the_close_exit_130() {
    let (exit, record) = signalled_run("int", "-INT");
    assert_eq!(exit, Some(130));
    assert!(
        record.contains("\"stopped\""),
        "the record is whole: {} bytes",
        record.len()
    );
}

#[test]
fn sigterm_ends_the_run_through_the_close_exit_143() {
    let (exit, record) = signalled_run("term2", "-TERM");
    assert_eq!(exit, Some(143));
    assert!(
        record.contains("\"stopped\""),
        "the record is whole: {} bytes",
        record.len()
    );
}

/// A signal to a windowed app ends it. `terminate:` asked for from a main-queue block waits for a reply that only
/// that queue can deliver: the app then answers no signal and no Command-Q.
#[test]
#[ignore = "prerelease"]
fn a_signal_to_a_windowed_app_ends_it() {
    let dir = scratch("windowed-signal");
    let src = SLOW.replace("while i < 4000000", "while i < 10");
    let app = build(&dir, &src, "#include \"wb_macos.h\"\n");
    for (signal, expected) in [("-TERM", 143), ("-INT", 130)] {
        let mut child = Command::new(&app)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn");
        std::thread::sleep(Duration::from_secs(2));
        if let Some(status) = child.try_wait().expect("wait") {
            assert_eq!(status.code(), Some(3), "only no window server ends it early");
            return;
        }
        let killed = Command::new("kill")
            .args([signal, &child.id().to_string()])
            .status()
            .expect("kill");
        assert!(killed.success());
        let deadline = Instant::now() + Duration::from_secs(10);
        let status = loop {
            if let Some(status) = child.try_wait().expect("wait") {
                break status;
            }
            if Instant::now() > deadline {
                let _ = child.kill();
                let _ = child.wait();
                panic!("the app ignored {signal}");
            }
            std::thread::sleep(Duration::from_millis(50));
        };
        assert_eq!(status.code(), Some(expected), "{signal}");
    }
}

/// A queue 1100 events deep, with a key up and a Quit last: the Quit and the up are not lost to the full queue, and the
/// run ends (a lost Quit waits for ever).
#[test]
fn a_full_queue_loses_neither_a_key_up_nor_the_quit() {
    let dir = scratch("queue");
    let main_c = "#include <stdio.h>
#include \"platform_macos.h\"
void wb_macos_setup(wb_macos_config *config) {
  int i;
  (void)config;
  for (i = 0; i < 1100; i++) {
    wb_event ev = {.kind = WB_EVENT_KEY};
    ev.key = (wb_key){1, 0, true, false, 0};
    wb_plat_post(&ev);
  }
  wb_event up = {.kind = WB_EVENT_KEY, .keep = true};
  up.key = (wb_key){2, 0, false, false, 0};
  wb_plat_post(&up);
  wb_event quit = {.kind = WB_EVENT_QUIT};
  wb_plat_post(&quit);
}
wb_status wb_macos_key(wb_app_run *run, const wb_key *key) {
  (void)run;
  fprintf(stderr, key->down ? \"KEYDOWN\\n\" : \"KEYUP\\n\");
  return WB_OK;
}
";
    let bin = build(&dir, SLOW.replace("4000000", "10").as_str(), main_c);
    let mut child = Command::new(&bin)
        .current_dir(&dir)
        .args(["--headless"])
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn");
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(10) {
        if child.try_wait().expect("wait").is_some() {
            let mut said = String::new();
            std::io::Read::read_to_string(&mut child.stderr.take().expect("stderr"), &mut said).expect("read");
            assert_eq!(said.matches("KEYUP").count(), 1, "the key up is kept: {said}");
            assert_eq!(
                said.matches("KEYDOWN").count(),
                960,
                "the downs fill the queue less its reserve: {said}"
            );
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = child.kill();
    let _ = child.wait();
    panic!("the run did not end: its Quit was dropped");
}

const BIG_BUTTONS: &str = "bench 1
use view { Node, View, el, text }

record Held { a: bool, b: bool, c: bool, d: bool, e: bool, f: bool, g: bool, h: bool, i: bool, j: bool, k: bool, l: bool, m: bool, n: bool, o: bool, p: bool, q: bool, r: bool }
record State { on: int = 0 }

pub builder Big {}

pub language Big {
  fn clock(p: Big) -> Clock { return .tick(seconds: 0.02) }
  fn init(p: Big) -> State { return State() }
  fn step(st: inout State, p: Big, held: [Held last 1]) {
    for h in held { if h.r { st.on += 1 } }
  }
}

pub ui Big {
  page = .pane(view: shell)
  /// Held
  control held = .buttons()
  fn shell(st: State, p: Big, v: View) -> Node { return el(.div, .(), [text(\"x\")]) }
}

pub let big = Big()
";

/// A Control with more fields than the platform's value arrays hold is left out, saying why, and the app built with
/// the address sanitizer neither reads past an array nor accepts the action.
#[test]
fn a_buttons_control_of_eighteen_is_left_out_and_asan_is_clean() {
    let dir = scratch("big");
    let bin = build_with(
        &dir,
        BIG_BUTTONS,
        "#include \"wb_macos.h\"\n",
        &["-fsanitize=address", "-g"],
    );
    let table = std::fs::read_to_string(dir.join("folder/controls_big.c")).expect("controls_big.c");
    assert!(table.contains("wbc_control_count = 0"), "{table}");
    let readme = std::fs::read_to_string(dir.join("folder/README")).expect("README");
    assert!(
        readme.contains("held: its record has 18 fields and the panel gives at most 16"),
        "{readme}"
    );
    let ran = Command::new(&bin)
        .current_dir(&dir)
        .args(["--headless", "--frames", "5", "--do", "1:held.r=down"])
        .output()
        .expect("run");
    let said = String::from_utf8_lossy(&ran.stderr).into_owned();
    assert!(!said.contains("AddressSanitizer"), "{said}");
    assert_eq!(ran.status.code(), Some(2), "the action names no Control: {said}");
}

/// `--do` at the step `--frames` ends the run on is never made: it is refused at startup, not dropped.
#[test]
fn a_do_at_or_past_frames_is_exit_2_at_startup() {
    let dir = scratch("do-late");
    let bin = build(
        &dir,
        SLOW.replace("4000000", "10").as_str(),
        "#include \"wb_macos.h\"\n",
    );
    for step in ["30", "31", "99"] {
        let action = format!("{step}:+KeyA");
        let ran = Command::new(&bin)
            .current_dir(&dir)
            .args(["--headless", "--frames", "30", "--do", &action])
            .output()
            .expect("run");
        let said = String::from_utf8_lossy(&ran.stderr).into_owned();
        assert_eq!(ran.status.code(), Some(2), "{action}: {said}");
        assert!(said.contains(&format!("`--do {action}`")), "{action} is named: {said}");
    }
    let ran = Command::new(&bin)
        .current_dir(&dir)
        .args(["--headless", "--frames", "30", "--do", "29:+KeyA"])
        .output()
        .expect("run");
    assert_eq!(ran.status.code(), Some(0), "{}", String::from_utf8_lossy(&ran.stderr));
}

/// A `--memory` that wraps around when its suffix is applied is refused, not made a small size.
#[test]
fn a_memory_that_overflows_is_refused() {
    let dir = scratch("memory");
    let bin = build(
        &dir,
        SLOW.replace("4000000", "10").as_str(),
        "#include \"wb_macos.h\"\n",
    );
    for size in ["17179869185g", "18446744073709551615k", "0"] {
        let ran = Command::new(&bin)
            .current_dir(&dir)
            .args(["--headless", "--frames", "2", "--memory", size])
            .output()
            .expect("run");
        assert_eq!(
            ran.status.code(),
            Some(2),
            "{size}: {}",
            String::from_utf8_lossy(&ran.stderr)
        );
    }
}

/// A trap in a run with no window and no `--frames` ends the run (exit 1, the record whole): no one is there to close it.
#[test]
fn a_headless_trap_without_frames_ends_the_run_exit_1() {
    let dir = scratch("trap-headless");
    let src = "bench 1

record State { n: int = 0, per: int = 0 }

pub builder Countdown {}

pub language Countdown {
  fn clock(p: Countdown) -> Clock { return .tick(seconds: 0.01) }
  fn init(p: Countdown) -> State { return State() }
  fn step(st: inout State, p: Countdown) {
    st.n += 1
    st.per = 1000 / (6 - st.n)
  }
}

pub let countdown = Countdown()
";
    let bin = build(&dir, src, "#include \"wb_macos.h\"\n");
    let mut child = Command::new(&bin)
        .current_dir(&dir)
        .args(["--headless", "--record", "rec.json"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn");
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(10) {
        if let Some(status) = child.try_wait().expect("wait") {
            assert_eq!(status.code(), Some(1));
            let record = std::fs::read_to_string(dir.join("rec.json")).expect("record");
            assert!(record.contains("\"stopped\""), "{record}");
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = child.kill();
    let _ = child.wait();
    panic!("a headless run that trapped did not end");
}

/// `release` lets go of every held button, of a Control past the sixty-fourth too.
#[test]
fn release_lets_go_of_the_buttons_of_every_control_not_the_first_sixty_four() {
    let dir = scratch("release");
    let mut src = String::from("bench 1\nuse view { Node, View, el, text }\n\n");
    let mut params = String::new();
    let mut controls = String::new();
    for i in 0..70 {
        src.push_str(&format!("record B{i} {{ a: bool }}\n"));
        params.push_str(&format!(", b{i}: [B{i} last 1]"));
        controls.push_str(&format!("  /// B{i}\n  control b{i} = .buttons()\n"));
    }
    src.push_str(&format!(
        "record State {{ n: int = 0 }}\n\npub builder Many {{}}\n\npub language Many {{\n  fn clock(p: Many) -> Clock {{ return .tick(seconds: 0.01) }}\n  fn init(p: Many) -> State {{ return State() }}\n  fn step(st: inout State, p: Many{params}) {{\n    st.n += 1\n  }}\n}}\n\npub ui Many {{\n  page = .pane(view: shell)\n{controls}  fn shell(st: State, p: Many, v: View) -> Node {{ return el(.div, .(), [text(\"x\")]) }}\n}}\n\npub let many = Many()\n"
    ));
    let bin = build(&dir, &src, "#include \"wb_macos.h\"\n");
    let ran = Command::new(&bin)
        .current_dir(&dir)
        .args([
            "--headless",
            "--frames",
            "6",
            "--record",
            "rec.json",
            "--do",
            "1:b68.a=down",
            "--do",
            "3:release",
        ])
        .output()
        .expect("run");
    assert_eq!(ran.status.code(), Some(0), "{}", String::from_utf8_lossy(&ran.stderr));
    let record = std::fs::read_to_string(dir.join("rec.json")).expect("record");
    let at = |needle: &str| record.find(needle);
    let down = at("{\"a\":true}").expect("the press is given");
    let up = record.rfind("{\"a\":false}").expect("the release is given");
    assert!(up > down, "{record}");
}

/// A seam that says each pointer event it is given: kind, button, x, y, inside and the steps run so far.
const SAY_POINTER: &str = "#include <stdio.h>
#include \"wb_macos.h\"
void wb_macos_setup(wb_macos_config *config) {
  config->width = 100;
  config->height = 50;
}
wb_status wb_macos_pointer(wb_app_run *run, const wb_pointer *p) {
  static const char *const kinds[] = {\"move\", \"down\", \"drag\", \"up\"};
  fprintf(stderr, \"PTR %s %d %g %g %d n=%d\\n\", kinds[p->kind], p->button, p->x, p->y, p->inside,
          (int)slow_state(run).n);
  return WB_OK;
}
";

/// `--do <n>:pointer=...` calls main.c's pointer seam as the window does: between steps, a move with a button down
/// a drag, one with none a move with button -1, off the canvas not inside, and `release` lets the held buttons up.
#[test]
fn do_presses_drags_and_lets_go_of_the_pointer() {
    let dir = scratch("pointer");
    let bin = build(&dir, SLOW.replace("4000000", "10").as_str(), SAY_POINTER);
    let mut args = vec!["--headless", "--fast", "--frames", "10"];
    for action in [
        "1:pointer=move,3,4",
        "2:pointer=down,10,20",
        "2:pointer=move,12.5,21",
        "3:pointer=move,-1,50",
        "4:pointer=up,13,22",
        "5:pointer=down,1,1,1",
        "5:pointer=down,2,2,2",
        "6:pointer=move,99,49,2",
        "7:release",
        "8:pointer=move,5,5",
    ] {
        args.extend(["--do", action]);
    }
    let ran = Command::new(&bin).current_dir(&dir).args(&args).output().expect("run");
    let said = String::from_utf8_lossy(&ran.stderr).into_owned();
    assert_eq!(ran.status.code(), Some(0), "{said}");
    let got: Vec<&str> = said.lines().filter(|l| l.starts_with("PTR ")).collect();
    assert_eq!(
        got,
        [
            "PTR move -1 3 4 1 n=1",
            "PTR down 0 10 20 1 n=2",
            "PTR drag 0 12.5 21 1 n=2",
            "PTR drag 0 -1 50 0 n=3",
            "PTR up 0 13 22 1 n=4",
            "PTR down 1 1 1 1 n=5",
            "PTR down 2 2 2 1 n=5",
            "PTR drag 2 99 49 1 n=6",
            "PTR up 1 99 49 1 n=7",
            "PTR up 2 99 49 1 n=7",
            "PTR move -1 5 5 1 n=8",
        ],
        "{said}"
    );
}

#[test]
fn a_bad_pointer_action_is_exit_2_and_names_it() {
    let dir = scratch("pointer-bad");
    let bin = build(&dir, SLOW.replace("4000000", "10").as_str(), SAY_POINTER);
    for (action, why) in [
        ("pointer=press,1,1", "down, move or up"),
        ("pointer=down", "<x>,<y>"),
        ("pointer=down,1", "<x>,<y>"),
        ("pointer=down,a,1", "<x>,<y>"),
        ("pointer=down,nan,1", "<x>,<y>"),
        ("pointer=down,1,1,3", "0 (left), 1 (right) or 2"),
        ("pointer=down,1,1,0,9", "0 (left), 1 (right) or 2"),
        ("pointer=move,1,1,0", "not held"),
    ] {
        let action = format!("1:{action}");
        let ran = Command::new(&bin)
            .current_dir(&dir)
            .args(["--headless", "--frames", "3", "--do", &action])
            .output()
            .expect("run");
        let said = String::from_utf8_lossy(&ran.stderr).into_owned();
        assert_eq!(ran.status.code(), Some(2), "{action}: {said}");
        assert!(said.contains(&format!("--do {action}")), "{action} is named: {said}");
        assert!(said.contains(why), "{action} says `{why}`: {said}");
        assert!(!said.contains("PTR "), "{action} gives nothing: {said}");
    }
}

const POINTER_CONTROL: &str = "bench 1
use view { Node, View, el, text }

record Flag { value: bool = false }
record State { on: bool = false }

pub builder Named {}

pub language Named {
  fn clock(p: Named) -> Clock { return .tick(seconds: 0.01) }
  fn init(p: Named) -> State { return State() }
  fn step(st: inout State, p: Named, pointer: [Flag last 1]) {
    for f in pointer { st.on = f.value }
  }
}

pub ui Named {
  page = .pane(view: shell)
  /// Pointer
  control pointer = .toggle()
  fn shell(st: State, p: Named, v: View) -> Node { return el(.div, .(), [text(\"x\")]) }
}

pub let named = Named()
";

/// A Control the Program names `pointer` is still the Control's by its values; the pointer's three words are the
/// pointer's.
#[test]
fn a_control_named_pointer_keeps_its_values() {
    let dir = scratch("pointer-control");
    let bin = build(&dir, POINTER_CONTROL, "#include \"wb_macos.h\"\n");
    let ran = Command::new(&bin)
        .current_dir(&dir)
        .args(["--headless", "--fast", "--frames", "4", "--record", "rec.json"])
        .args(["--do", "1:pointer=true", "--do", "2:pointer=down,1,1"])
        .output()
        .expect("run");
    let said = String::from_utf8_lossy(&ran.stderr).into_owned();
    assert_eq!(ran.status.code(), Some(0), "{said}");
    let record = std::fs::read_to_string(dir.join("rec.json")).expect("record");
    assert!(record.contains("{\"value\":true}"), "{record}");
}
