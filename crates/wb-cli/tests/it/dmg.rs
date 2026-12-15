//! The DMG example (`examples/dmg/`): a four-shade handheld screen run by rules, driven headlessly by `wb run`.
//! The whack-a-mole game scores on a hit and not on a miss; the screen draws at most 40 sprites and 10 on a scan
//! line, dropping the higher index; and the game runs compiled (a fall back to the tree walker passes every
//! `expect`, so the engine is asserted).

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const WB: &str = env!("CARGO_BIN_EXE_wb");

fn repo(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(rel)
}

fn mole() -> String {
    repo("examples/dmg/mole.bench").to_string_lossy().into_owned()
}

fn snake() -> String {
    repo("examples/dmg/snake.bench").to_string_lossy().into_owned()
}

fn package() -> String {
    repo("examples/dmg/packages/dmg").to_string_lossy().into_owned()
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

/// `wb <args>` with nothing on stdin.
fn wb(args: &[&str]) -> Output {
    Command::new(WB)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .expect("run wb")
}

/// `wb run <file> <extra>` with `script` on a stdin that is a pipe.
fn run(file: &str, extra: &[&str], script: &str) -> Output {
    let mut child = Command::new(WB)
        .arg("run")
        .arg(file)
        .args(extra)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn wb");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(script.as_bytes())
        .expect("write script");
    child.wait_with_output().expect("wait")
}

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-dmg").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    dir
}

fn passed(o: &Output) {
    assert_eq!(code(o), 0, "{}{}", out(o), err(o));
    assert!(out(o).contains(", 0 failed, 0 cascaded"), "{}", out(o));
}

/// The index of the first mole shown after `seconds`, read from the game's own text.
fn first_mole(seconds: f64) -> usize {
    let o = run(&mole(), &[], &format!("wait for={seconds}\nprint\n"));
    passed(&o);
    out(&o)
        .lines()
        .find_map(|l| {
            let rest = l.trim().strip_prefix("text game  sprite ")?;
            let (i, art) = rest.split_once(' ')?;
            (art.starts_with("mole ")).then(|| i.parse().expect("a sprite index"))
        })
        .expect("a mole is up")
}

#[test]
fn the_game_checks_clean_and_previews() {
    let o = wb(&["bench", "check", "--deny-warnings", &mole()]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    let o = wb(&["preview", &mole()]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
}

#[test]
fn a_hit_scores() {
    // The first mole rises at frame 45 (0.75 s) over one of nine holes; the cursor starts on the middle one.
    let hole = first_mole(0.76) - 9;
    let (col, row) = (hole % 3, hole / 3);
    let mut script = String::from("wait for=0.76\n");
    for _ in 0..(1usize.abs_diff(col)) {
        script += &format!(
            "control name=pad press={}\nwait for=0.05\n",
            if col < 1 { "left" } else { "right" }
        );
    }
    for _ in 0..(1usize.abs_diff(row)) {
        script += &format!(
            "control name=pad press={}\nwait for=0.05\n",
            if row < 1 { "up" } else { "down" }
        );
    }
    script += "control name=pad press=a\nwait for=0.05\n";
    script += "expect text=game has=\"score=1\\n\"\nexpect text=game has=\"misses=0\\n\"\n";
    passed(&run(&mole(), &[], &script));
}

#[test]
fn a_miss_does_not_score() {
    // Nothing is up before frame 45: a whack on an empty hole is a miss and scores nothing.
    let script = "wait for=0.1\ncontrol name=pad press=a\nwait for=0.1\n\
                  expect text=game has=\"misses=1\\n\"\nexpect text=game has=\"score=0\\n\"\n";
    passed(&run(&mole(), &[], script));
}

#[test]
fn five_misses_end_the_game_and_start_plays_again() {
    // Nothing is up before frame 45, so each whack is a miss; the fifth ends the game.
    let mut script = String::new();
    for _ in 0..5 {
        script += "control name=pad press=a\nwait for=0.05\n";
    }
    script += "expect text=game has=\"over=1\\n\"\nexpect text=game has=\"GAME OVER\"\n\
               control name=pad press=start\nwait for=0.1\nexpect text=game has=\"over=0\\n\"\n\
               expect text=game has=\"misses=0\\n\"\n";
    passed(&run(&mole(), &[], &script));
}

#[test]
fn the_shipped_script_passes() {
    let script = std::fs::read_to_string(repo("examples/dmg/mole.wbrun")).expect("mole.wbrun");
    passed(&run(&mole(), &[], &script));
}

#[test]
fn the_game_runs_compiled_and_agrees_with_the_tree_walker() {
    let hash = |engine: &str| -> String {
        let o = wb(&[
            "bench",
            "play",
            &mole(),
            "--program",
            "game",
            "--until",
            "1",
            "--last",
            "--hash-every",
            "end",
            "--engine",
            engine,
            "--json",
        ]);
        assert_eq!(code(&o), 0, "{engine}: {}{}", out(&o), err(&o));
        let text = out(&o);
        if engine != "tree" {
            assert!(
                text.contains(&format!("\"used\":\"{engine}\"")),
                "{engine} fell back: {text}"
            );
        }
        let at = text.rfind("\"hash\":\"").expect("a hash") + 8;
        text[at..at + 64].to_owned()
    };
    let tree = hash("tree");
    assert_eq!(hash("wasm"), tree, "wasm");
    assert_eq!(hash("lir"), tree, "lir");
}

// ---- The screen's limits: written as Programs of the package's own, with a square of ink a sprite. ----

/// A Program of `n` 2 by 2 sprites, the i'th at `(xs[i], ys[i])`, `hidden` of them not shown.
fn sprites_program(placed: &[(i32, i32, bool)]) -> String {
    let mut text =
        String::from("bench 1\n\nuse dmg { Dmg }\n\npub let game = Dmg()\n  .art(block, [\"33\", \"33\"])\n");
    for (x, y, shown) in placed {
        text += &format!("  .sprite(art: block, x: {x}, y: {y}, shown: {shown})\n");
    }
    text
}

/// A scratch folder holding `text` as `game.bench`; `wb run` on it with the package.
fn run_screen(name: &str, text: &str, script: &str) -> (Output, PathBuf) {
    let dir = scratch(name);
    let file = dir.join("game.bench");
    std::fs::write(&file, text).expect("write");
    let o = run(
        &file.to_string_lossy(),
        &["--package", &package(), "--out", &dir.to_string_lossy()],
        script,
    );
    (o, dir)
}

/// The RGBA pixels of the screen's picture, from the `shot` the run wrote.
fn screen(dir: &Path) -> Vec<u8> {
    let file = std::fs::File::open(dir.join("screen-screen-image1.png")).expect("the shot's picture");
    let mut reader = png::Decoder::new(std::io::BufReader::new(file))
        .read_info()
        .expect("a PNG");
    let mut buf = vec![0; reader.output_buffer_size().expect("a size")];
    let info = reader.next_frame(&mut buf).expect("a frame");
    assert_eq!((info.width, info.height), (160, 144));
    buf
}

/// Whether the pixel is not the blank screen's.
fn inked(px: &[u8], x: usize, y: usize) -> bool {
    let at = |x: usize, y: usize| px[(y * 160 + x) * 4..(y * 160 + x) * 4 + 4].to_vec();
    at(x, y) != at(159, 143)
}

const SHOT: &str = "wait for=0.05\nshot file=screen.png pane=screen\n";

#[test]
fn ten_sprites_on_a_line_are_all_drawn() {
    let placed: Vec<_> = (0..10).map(|i| (i * 4, 20, true)).collect();
    let script = format!("{SHOT}expect text=game has=\"budget busiest=10 dropped=0\\n\"\n");
    let (o, dir) = run_screen("ten", &sprites_program(&placed), &script);
    passed(&o);
    let px = screen(&dir);
    for i in 0..10 {
        assert!(inked(&px, i * 4, 20), "sprite {i} is drawn");
    }
}

#[test]
fn an_eleventh_sprite_on_a_line_is_dropped() {
    let placed: Vec<_> = (0..11).map(|i| (i * 4, 20, true)).collect();
    let script = format!("{SHOT}expect text=game has=\"budget busiest=11 dropped=2\\n\"\n");
    let (o, dir) = run_screen("eleven", &sprites_program(&placed), &script);
    passed(&o);
    let px = screen(&dir);
    for i in 0..10 {
        assert!(inked(&px, i * 4, 20), "sprite {i} is drawn");
    }
    assert!(!inked(&px, 40, 20) && !inked(&px, 41, 21), "the eleventh is dropped");
}

#[test]
fn the_lower_index_is_the_one_kept() {
    // Index 0 is the rightmost on the line and index 10 the leftmost: by index and not by place, 0 stays and 10 goes.
    let mut placed = vec![(100, 20, true)];
    placed.extend((1..10).map(|i| (i * 4, 20, true)));
    placed.push((0, 20, true));
    assert_eq!(placed.len(), 11);
    let (o, dir) = run_screen("order", &sprites_program(&placed), SHOT);
    passed(&o);
    let px = screen(&dir);
    assert!(inked(&px, 100, 20), "index 0 is kept");
    assert!(!inked(&px, 0, 20), "index 10 is dropped");
}

#[test]
fn a_hidden_sprite_does_not_count_toward_the_line() {
    let mut placed: Vec<_> = (0..10).map(|i| (i * 4, 20, true)).collect();
    placed.insert(3, (40, 20, false));
    placed.push((44, 20, true));
    let script = format!("{SHOT}expect text=game has=\"budget busiest=11 dropped=2\\n\"\n");
    // The hidden one is skipped: ten shown plus the last make eleven shown, so the last is dropped.
    let (o, dir) = run_screen("hidden", &sprites_program(&placed), &script);
    passed(&o);
    assert!(!inked(&screen(&dir), 44, 20));
    // Without the extra shown sprite the ten shown are all drawn, hidden one or not.
    placed.pop();
    let script = format!("{SHOT}expect text=game has=\"budget busiest=10 dropped=0\\n\"\n");
    let (o, dir) = run_screen("hidden-ok", &sprites_program(&placed), &script);
    passed(&o);
    assert!(inked(&screen(&dir), 36, 20));
}

#[test]
fn sprites_on_other_lines_do_not_share_the_limit() {
    // Eleven sprites, the eleventh one line lower than the rest does not overlap: 2 rows tall, so y 22 is clear.
    let mut placed: Vec<_> = (0..10).map(|i| (i * 4, 20, true)).collect();
    placed.push((40, 22, true));
    let script = format!("{SHOT}expect text=game has=\"budget busiest=10 dropped=0\\n\"\n");
    let (o, dir) = run_screen("lines", &sprites_program(&placed), &script);
    passed(&o);
    assert!(inked(&screen(&dir), 40, 22));
}

#[test]
fn the_panel_counts_are_right_on_a_crowded_line() {
    // Twelve one-pixel sprites, all on scan line y=20, all shown, and the game's own ink count.
    // Hand-computed: all twelve cover line 20, the ten lowest indexes draw, so busiest=12; the two
    // dropped sprites cost one sprite row each (their art is one row), so dropped=2; twelve shown
    // sprites make the ink count 12. The mole-era tests above cover which sprite a line keeps;
    // this one checks the panel's three numbers together on a line over the ten-sprite limit.
    let placed: Vec<_> = (0..12).map(|i| (i * 4, 20, true)).collect();
    let mut text = String::from(
        "bench 1\n\nuse dmg { Dmg }\n\npub let game = Dmg()\n  .art(pip, [\"3\"])\n\
         \n  .var(ink, 0)\n\
         \n  .frame((w) => {\n    var next = w\n    var n = 0\n    for s in w.sprites {\n\
         \n      if s.shown {\n        n += 1\n      }\n    }\n    next.vars[ink] = n\n    return next\n  })\n",
    );
    for (x, y, shown) in &placed {
        text += &format!("  .sprite(art: pip, x: {x}, y: {y}, shown: {shown})\n");
    }
    let script = "wait for=0.05\nexpect text=game has=\"budget busiest=12 dropped=2\\n\"\n\
                  expect text=game has=\"ink=12\\n\"\n";
    let (o, _) = run_screen("panel", &text, script);
    passed(&o);
}

#[test]
fn forty_sprites_are_the_most() {
    // `wb run` checks the file before it plays, and a refusal is exit 1.
    let forty: Vec<_> = (0..40).map(|i| ((i % 20) * 8, (i / 20) * 20, true)).collect();
    let (o, _) = run_screen("forty", &sprites_program(&forty), "wait for=0.05\n");
    passed(&o);
    let mut forty_one = forty.clone();
    forty_one.push((0, 60, true));
    let (o, _) = run_screen("forty-one", &sprites_program(&forty_one), "wait for=0.05\n");
    assert_eq!(
        code(&o),
        1,
        "a forty-first sprite step is refused: {}{}",
        out(&o),
        err(&o)
    );
}

// ---- Coil, the snake: the second game, its body kept in the background tile map. ----

#[test]
fn the_snake_checks_clean_and_previews() {
    let o = wb(&["bench", "check", "--deny-warnings", &snake()]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    let o = wb(&["preview", &snake()]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
}

#[test]
fn the_snake_is_driven_eats_grows_dies_and_restarts() {
    // The head starts at (6,9) facing right, three long, the berry at (10,9). A step runs every
    // ten frames (frames 10, 20, 30, 40), so at 0.7 s (42 frames) the snake has eaten and is 4 long.
    // Every `wait for` lands one frame late at worst, so each window below holds at least two
    // steps either side of the moves it counts (moves run at frames 10, 20, 30, …).
    let mut script = String::from("wait for=0.7\nexpect text=game has=\"len=4\\n\"\n");
    script += "control name=pad press=down\nwait for=0.35\n";
    // Two steps since the press (frames 50 and 60): the head is at (10,11), sprite 0 at 80,88.
    script += "expect text=game has=\"sprite 0 head 80,88\\n\"\n";
    // Up is the reverse of down and is ignored: two more steps, the head is at (10,13).
    script += "control name=pad press=up\nwait for=0.35\n";
    script += "expect text=game has=\"sprite 0 head 80,104\\n\"\n";
    // Down to the wall ring: the steps at frames 90..120 carry it to (10,16), then the wall ends it.
    script += "wait for=0.7\nexpect text=game has=\"over=1\\n\"\n";
    script += "control name=pad press=start\nwait for=0.15\n";
    script += "expect text=game has=\"over=0\\n\"\nexpect text=game has=\"len=3\\n\"\n";
    passed(&run(&snake(), &[], &script));
}

#[test]
fn the_snake_bot_eats_and_grows() {
    // The bot on from the start: the first berry is straight ahead at (10,9), so the snake eats it
    // at frame 40 whatever it does after. One meal means it is longer than it started: `ate` is no
    // longer 0 by 1.2 s (72 frames, three moves past the meal).
    let script = "control name=auto value=true\nwait for=1.2\nexpect text=game lacks=\"ate=0\\n\"\n";
    passed(&run(&snake(), &[], script));
}

#[test]
fn the_shipped_snake_script_passes() {
    let script = std::fs::read_to_string(repo("examples/dmg/snake.wbrun")).expect("snake.wbrun");
    passed(&run(&snake(), &[], &script));
}

#[test]
fn a_rule_adding_the_forty_first_sprite_stops_the_run() {
    let forty: Vec<_> = (0..40).map(|i| ((i % 20) * 8, (i / 20) * 20, true)).collect();
    let mut text = sprites_program(&forty);
    text += "  .press(button: .a, run: (w) => {\n    var next = w\n    next.sprites.push(Sprite(art: block, x: 0, y: 100))\n    return next\n  })\n";
    let text = text.replace("use dmg { Dmg }", "use dmg { Dmg, Sprite }");
    let script = "wait for=0.05\ncontrol name=pad press=a\nwait for=0.05\ndiagnostics\n";
    let (o, _) = run_screen("overflow", &text, script);
    assert_ne!(code(&o), 0, "{}{}", out(&o), err(&o));
    assert!(out(&o).contains("N015"), "a trap stops the run: {}", out(&o));
}
