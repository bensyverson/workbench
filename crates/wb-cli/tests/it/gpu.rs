//! `wb gpu` driving the binary on the fields example's swirl surface (`examples/fields-live/fields.bench`): the shader as
//! the page is sent it, the interpreter's reference pixels, and a readback held to them by the kit's figure. No GPU runs
//! here: the readbacks are the reference itself or the reference with a planted miss.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use wb_base::{Value, parse};

const WB: &str = env!("CARGO_BIN_EXE_wb");

fn here(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(rel)
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("mkdir");
    for e in std::fs::read_dir(from).expect("read_dir") {
        let e = e.expect("entry");
        let dest = to.join(e.file_name());
        if e.path().is_dir() {
            copy_dir(&e.path(), &dest);
        } else {
            std::fs::copy(e.path(), dest).expect("copy");
        }
    }
}

/// A folder holding the fields example beside the kit's `view` package, where `use view` finds it.
fn setup(test: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-gpu-tests").join(test);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    std::fs::copy(
        here("../../examples/fields-live/fields.bench"),
        dir.join("fields.bench"),
    )
    .expect("copy");
    copy_dir(&here("../../bench/packages/view"), &dir.join("packages/view"));
    dir
}

fn wb(dir: &Path, args: &[&str]) -> Output {
    Command::new(WB).current_dir(dir).args(args).output().expect("run wb")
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

/// `wb gpu fields.bench --grid <grid> --json <more>` as a value.
fn json(dir: &Path, grid: &str, more: &[&str]) -> Value {
    let mut args = vec!["gpu", "fields.bench", "--grid", grid, "--json"];
    args.extend_from_slice(more);
    let o = wb(dir, &args);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    parse(&out(&o)).expect("json")
}

fn reference(v: &Value, set: usize) -> Vec<f32> {
    v.get("sets").unwrap().as_array().unwrap()[set]
        .get("reference")
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_f64().unwrap() as f32)
        .collect()
}

/// A readback file of `floats`, little-endian.
fn write_floats(dir: &Path, name: &str, floats: &[f32]) -> String {
    let bytes: Vec<u8> = floats.iter().flat_map(|f| f.to_le_bytes()).collect();
    std::fs::write(dir.join(name), bytes).expect("write");
    name.to_string()
}

#[test]
fn it_prints_the_shader_its_table_and_the_reference_pixels() {
    let dir = setup("print");
    let o = wb(&dir, &["gpu", "fields.bench", "--grid", "16"]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    let t = out(&o);
    assert!(t.contains("Program swirl, view swirl, surface 0, 16x16, 1 set"), "{t}");
    assert!(t.contains("#version 300 es"), "{t}");
    assert!(
        t.contains("wb_uv = wb_frame.xy + gl_FragCoord.xy / wb_resolution * wb_frame.zw"),
        "{t}"
    );
    assert!(t.contains("line map"), "{t}");
    assert!(t.contains("u_a f32 words 0..1  capture 0"), "{t}");
    assert!(t.contains("u_c vec2f words 1..3  capture 1  = 75 75"), "{t}");
    assert!(t.contains("wb_resolution f32 (the page's size)  = 16 16"), "{t}");
    assert!(t.contains("wb_frame f32 (the surface's frame)  = 0 0 1 1"), "{t}");
    assert!(t.contains("reference (the IR interpreter at pixel centers"), "{t}");
    assert!(t.contains("from `grid` return at fields.bench:"), "{t}");
    assert!(t.contains("the kit's 0.001 per component, alpha exactly 1"), "{t}");
}

#[test]
fn the_json_reference_is_one_opaque_color_per_pixel_and_swirl_moves_pixels() {
    let dir = setup("json");
    let v = json(&dir, "20x10", &[]);
    assert_eq!(v.get("width").unwrap().as_f64(), Some(20.0));
    assert_eq!(v.get("height").unwrap().as_f64(), Some(10.0));
    let r = reference(&v, 0);
    assert_eq!(r.len(), 20 * 10 * 4);
    assert!(r.chunks(4).all(|p| p[3] == 1.0));
    let mut colors: Vec<Vec<u32>> = r.chunks(4).map(|p| p.iter().map(|x| x.to_bits()).collect()).collect();
    colors.sort();
    colors.dedup();
    assert!(colors.len() >= 3, "{} colors", colors.len());
    assert!(v.get("glsl").unwrap().as_str().unwrap().starts_with("#version 300 es"));
    let table = v.get("table").unwrap().as_str().unwrap();
    assert!(
        table.len() > 20 && table.bytes().all(|b| b.is_ascii_hexdigit()),
        "{table}"
    );
    let tolerance = v.get("figure").unwrap().get("tolerance").unwrap().as_f64().unwrap();
    assert!((tolerance - 0.001).abs() < 1e-9, "{tolerance}");
}

#[test]
fn param_sets_are_written_into_the_text_and_change_the_words_and_the_pixels() {
    let dir = setup("sets");
    let v = json(
        &dir,
        "30",
        &["--set", "angle=2.4,cx=75,cy=75", "--set", "angle=-5.5,cx=40,cy=110"],
    );
    let sets = v.get("sets").unwrap().as_array().unwrap();
    assert_eq!(sets.len(), 2);
    assert_eq!(sets[0].get("label").unwrap().as_str(), Some("angle=2.4 cx=75 cy=75"));
    assert_eq!(sets[1].get("label").unwrap().as_str(), Some("angle=-5.5 cx=40 cy=110"));
    let words = |i: usize| sets[i].get("words").unwrap().as_array().unwrap().len();
    assert_eq!(words(0), words(1));
    let w1: Vec<u32> = sets[1]
        .get("words")
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w.as_f64().unwrap() as u32)
        .collect();
    assert_eq!(f32::from_bits(w1[0]), -5.5);
    assert_eq!((f32::from_bits(w1[1]), f32::from_bits(w1[2])), (40.0, 110.0));
    assert_ne!(reference(&v, 0), reference(&v, 1));
}

#[test]
fn an_exact_readback_is_within_the_figure() {
    let dir = setup("exact");
    let v = json(&dir, "24", &["--set", "angle=2.4", "--set", "angle=-5.5"]);
    let mut all = reference(&v, 0);
    all.extend(reference(&v, 1));
    let f = write_floats(&dir, "read.bin", &all);
    let o = wb(
        &dir,
        &[
            "gpu",
            "fields.bench",
            "--grid",
            "24",
            "--set",
            "angle=2.4",
            "--set",
            "angle=-5.5",
            "--readback",
            &f,
        ],
    );
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    assert!(out(&o).contains("parity ok: 2 sets of 24x24"), "{}", out(&o));
    assert!(out(&o).contains("kit figure 0.001"), "{}", out(&o));
}

#[test]
fn a_planted_miss_fails_and_says_where_its_color_came_from() {
    let dir = setup("miss");
    let v = json(&dir, "150", &[]);
    let mut got = reference(&v, 0);
    // pixel (0, 0) of the swirl at 150 is the major grid line's red: `return vec4f(0.886, 0.0, 0.102, 1.0)` in `grid`
    assert!((got[0] - 0.886).abs() < 1e-6 && got[1] == 0.0);
    got[1] += 0.01;
    let f = write_floats(&dir, "read.bin", &got);
    let o = wb(&dir, &["gpu", "fields.bench", "--grid", "150", "--readback", &f]);
    assert_eq!(code(&o), 1, "{}{}", out(&o), err(&o));
    let t = out(&o);
    assert!(t.contains("parity FAIL"), "{t}");
    assert!(
        t.contains("worst 0.010000 at set 0 (as written) pixel (0, 0) green"),
        "{t}"
    );
    assert!(t.contains("the `return` in `grid` at fields.bench:"), "{t}");
    assert!(t.contains("return vec4f(0.886, 0.0, 0.102, 1.0)"), "{t}");
    assert!(t.contains("GLSL line 29"), "{t}");
}

#[test]
fn alpha_must_read_back_exactly_one() {
    let dir = setup("alpha");
    let v = json(&dir, "12", &[]);
    let mut got = reference(&v, 0);
    got[3] = 0.9999;
    let f = write_floats(&dir, "read.bin", &got);
    let o = wb(&dir, &["gpu", "fields.bench", "--grid", "12", "--readback", &f]);
    assert_eq!(code(&o), 1, "{}", out(&o));
    assert!(out(&o).contains("first alpha miss"), "{}", out(&o));
}

#[test]
fn another_figure_needs_its_reason() {
    let dir = setup("override");
    let v = json(&dir, "12", &[]);
    let mut got = reference(&v, 0);
    got[1] += 0.02;
    let f = write_floats(&dir, "read.bin", &got);
    let bare = wb(
        &dir,
        &[
            "gpu",
            "fields.bench",
            "--grid",
            "12",
            "--readback",
            &f,
            "--tolerance",
            "0.05",
        ],
    );
    assert_eq!(code(&bare), 2, "{}", out(&bare));
    assert!(err(&bare).contains("needs a stated reason"), "{}", err(&bare));
    let lone = wb(
        &dir,
        &[
            "gpu",
            "fields.bench",
            "--grid",
            "12",
            "--readback",
            &f,
            "--reason",
            "because",
        ],
    );
    assert_eq!(code(&lone), 2);
    let ok = wb(
        &dir,
        &[
            "gpu",
            "fields.bench",
            "--grid",
            "12",
            "--readback",
            &f,
            "--tolerance",
            "0.05",
            "--reason",
            "a planted fixture",
        ],
    );
    assert_eq!(code(&ok), 0, "{}{}", out(&ok), err(&ok));
    assert!(
        out(&ok).contains("overridden to 0.05 because a planted fixture"),
        "{}",
        out(&ok)
    );
    // and the kit's figure still refuses the same readback
    let kit = wb(&dir, &["gpu", "fields.bench", "--grid", "12", "--readback", &f]);
    assert_eq!(code(&kit), 1);
}

#[test]
fn refusals_name_what_to_do_next() {
    let dir = setup("refusals");
    let no_grid = wb(&dir, &["gpu", "fields.bench"]);
    assert_eq!(code(&no_grid), 2);
    assert!(err(&no_grid).contains("`--grid` is needed"), "{}", err(&no_grid));
    let surface = wb(&dir, &["gpu", "fields.bench", "--grid", "8", "--surface", "1"]);
    assert_eq!(code(&surface), 2);
    assert!(
        err(&surface).contains("draws 1 surface, so surface 1 is not one"),
        "{}",
        err(&surface)
    );
    let unknown = wb(&dir, &["gpu", "fields.bench", "--grid", "8", "--set", "nosuch=1"]);
    assert_eq!(code(&unknown), 2, "{}", err(&unknown));
    assert!(err(&unknown).contains("cannot set `nosuch`"), "{}", err(&unknown));
    let range = wb(&dir, &["gpu", "fields.bench", "--grid", "8", "--set", "angle=100"]);
    assert_eq!(code(&range), 2);
    assert!(err(&range).contains("H012"), "{}", err(&range));
    let missing = wb(&dir, &["gpu", "absent.bench", "--grid", "8"]);
    assert_eq!(code(&missing), 4);
    std::fs::write(dir.join("short.bin"), [0u8; 12]).unwrap();
    let short = wb(&dir, &["gpu", "fields.bench", "--grid", "8", "--readback", "short.bin"]);
    assert_eq!(code(&short), 4);
    assert!(err(&short).contains("the readback holds 3 floats"), "{}", err(&short));
    let lost = wb(&dir, &["gpu", "fields.bench", "--grid", "8", "--readback", "gone.bin"]);
    assert_eq!(code(&lost), 4);
    let help = wb(&dir, &["gpu", "--help"]);
    assert_eq!(code(&help), 0);
    assert!(out(&help).contains("--readback"));
}

#[test]
fn a_surface_the_gpu_refused_points_at_a_line_and_column_and_shows_the_source() {
    let dir = setup("refusal-place");
    let text = std::fs::read_to_string(dir.join("fields.bench")).unwrap();
    let bad = text.replace("let dist = length(d)", "let dist = length(d) + f32(int(uv.x) + 1)");
    assert_ne!(text, bad, "the fixture changed: the test must change with it");
    let line = bad.lines().position(|l| l.contains("int(uv.x) + 1")).unwrap() + 1;
    std::fs::write(dir.join("fields.bench"), bad).unwrap();
    let o = wb(&dir, &["gpu", "fields.bench", "--grid", "8"]);
    let e = err(&o);
    assert_eq!(code(&o), 1, "{}{e}", out(&o));
    assert!(e.contains("R007"), "{e}");
    assert!(e.contains(&format!("fields.bench:{line}:")), "{e}");
    assert!(!e.contains("@0:"), "no byte range: {e}");
    assert!(e.contains("`int(uv.x) + 1`"), "{e}");
    assert!(e.contains(" on int "), "the source's name for the type: {e}");
}

#[test]
fn a_refused_set_says_what_its_code_means_and_what_to_write() {
    let dir = setup("set-words");
    let unknown = wb(&dir, &["gpu", "fields.bench", "--grid", "8", "--set", "nosuch=1"]);
    assert_eq!(code(&unknown), 2, "{}", err(&unknown));
    let e = err(&unknown);
    assert!(e.contains("H011"), "{e}");
    assert!(e.contains("matches no param"), "{e}");
    assert!(e.contains("<program>.<field>.value"), "{e}");
    assert!(!e.contains("NoPlace"), "the code's word is the kit's, not Rust's: {e}");

    let range = wb(&dir, &["gpu", "fields.bench", "--grid", "8", "--set", "angle=100"]);
    assert!(err(&range).contains("outside its `in:` range"), "{}", err(&range));

    // A param whose literal is arithmetic is not one place to write.
    let text = std::fs::read_to_string(dir.join("fields.bench")).unwrap();
    let computed = text.replace(".angle(param(2.4,", ".angle(param(1.2 + 1.2,");
    assert_ne!(text, computed, "the fixture changed: the test must change with it");
    std::fs::write(dir.join("fields.bench"), computed).unwrap();
    let o = wb(&dir, &["gpu", "fields.bench", "--grid", "8", "--set", "angle=2"]);
    assert_eq!(code(&o), 2, "{}{}", out(&o), err(&o));
    let e = err(&o);
    assert!(e.contains("H011"), "{e}");
    assert!(e.contains("is not a literal"), "{e}");
    assert!(e.contains("param(<number>"), "{e}");
    assert!(!e.contains("Computed"), "{e}");
}

#[test]
fn a_param_named_twice_in_one_set_is_refused_not_resolved_by_order() {
    let dir = setup("set-twice");
    for set in ["angle=2,angle=3", "angle=2,swirl.angle.value=3"] {
        let o = wb(&dir, &["gpu", "fields.bench", "--grid", "8", "--set", set]);
        assert_eq!(code(&o), 2, "{set}: {}{}", out(&o), err(&o));
        assert!(err(&o).contains("twice"), "{set}: {}", err(&o));
    }
    let two_sets = wb(
        &dir,
        &[
            "gpu",
            "fields.bench",
            "--grid",
            "8",
            "--set",
            "angle=2",
            "--set",
            "angle=3",
        ],
    );
    assert_eq!(code(&two_sets), 0, "{}", err(&two_sets));
}

#[test]
fn a_file_with_no_surface_says_so() {
    let dir = setup("nosurface");
    let text = std::fs::read_to_string(dir.join("fields.bench")).unwrap();
    let plain = text.replace(
        "surface((uv) => swirled(uv, a, c), .(x: 0.0, y: 0.0, width: 1.0, height: 1.0)),",
        "",
    );
    assert_ne!(plain, text);
    std::fs::write(dir.join("plain.bench"), plain).unwrap();
    let o = wb(&dir, &["gpu", "plain.bench", "--grid", "8"]);
    assert_eq!(code(&o), 2, "{}{}", out(&o), err(&o));
    assert!(err(&o).contains("draws 0 surfaces"), "{}", err(&o));
}

#[test]
fn the_wb_primer_lists_the_verb() {
    let dir = setup("primer");
    let o = wb(&dir, &[]);
    assert!(out(&o).contains("wb gpu"), "{}", out(&o));
}

// ---- --pixel: the pixel debugger's CPU form ----

#[test]
fn a_pixel_prints_the_interpreters_steps_with_their_spans_and_ends_on_the_reference_color() {
    let dir = setup("pixel");
    let o = wb(&dir, &["gpu", "fields.bench", "--grid", "150", "--pixel", "0,0"]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    let t = out(&o);
    assert!(t.contains("pixel (0, 0) of 150x150, set as written"), "{t}");
    // swirl at (0, 0) is outside the lens and on a major grid line: `grid` returns the red
    assert!(t.contains("fields.bench:"), "steps carry their Bench spans: {t}");
    assert!(t.contains("return vec4f(0.886, 0.0, 0.102, 1.0)"), "{t}");
    assert!(t.contains("color 0.886 0 0.102 1 (the last step's value)"), "{t}");
    assert!(t.contains("GPU value not read"), "{t}");
    assert!(t.contains("--readback"), "says how to give it: {t}");
    // the whole GLSL dump is not printed in this mode
    assert!(!t.contains("#version 300 es"), "{t}");
}

#[test]
fn a_pixels_last_step_value_is_the_reference_pixel_of_the_same_run() {
    let dir = setup("pixel-ref");
    let v = json(&dir, "24", &["--set", "angle=2.4"]);
    let all = reference(&v, 0);
    // (7, 9) is inside the lens, where the swirl moves the pixel
    let at = 4 * (9 * 24 + 7);
    let o = wb(
        &dir,
        &[
            "gpu",
            "fields.bench",
            "--grid",
            "24",
            "--set",
            "angle=2.4",
            "--pixel",
            "7,9",
        ],
    );
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    let want: Vec<String> = all[at..at + 4].iter().map(f32::to_string).collect();
    assert!(
        out(&o).contains(&format!("color {} (the last step's value)", want.join(" "))),
        "{want:?} in {}",
        out(&o)
    );
    assert!(out(&o).contains("set angle=2.4"), "{}", out(&o));
}

#[test]
fn a_readback_adds_the_gpu_value_of_the_pixel_and_holds_it_to_the_figure() {
    let dir = setup("pixel-gpu");
    let v = json(&dir, "12", &[]);
    let mut grid = reference(&v, 0);
    let f = write_floats(&dir, "grid.bin", &grid);
    let ok = wb(
        &dir,
        &[
            "gpu",
            "fields.bench",
            "--grid",
            "12",
            "--pixel",
            "3,4",
            "--readback",
            &f,
        ],
    );
    assert_eq!(code(&ok), 0, "{}{}", out(&ok), err(&ok));
    assert!(out(&ok).contains("GPU value "), "{}", out(&ok));
    assert!(out(&ok).contains("within the figure"), "{}", out(&ok));
    assert!(!out(&ok).contains("not read"), "{}", out(&ok));
    // one pixel's four floats are a readback too
    let at = 4 * (4 * 12 + 3);
    let one = write_floats(&dir, "one.bin", &grid[at..at + 4]);
    let ok1 = wb(
        &dir,
        &[
            "gpu",
            "fields.bench",
            "--grid",
            "12",
            "--pixel",
            "3,4",
            "--readback",
            &one,
        ],
    );
    assert_eq!(code(&ok1), 0, "{}{}", out(&ok1), err(&ok1));
    assert!(out(&ok1).contains("within the figure"), "{}", out(&ok1));
    // a GPU that disagrees on this pixel is outside it, and the verb says by how much
    grid[at + 1] += 0.01;
    let bad = write_floats(&dir, "bad.bin", &grid);
    let no = wb(
        &dir,
        &[
            "gpu",
            "fields.bench",
            "--grid",
            "12",
            "--pixel",
            "3,4",
            "--readback",
            &bad,
        ],
    );
    assert_eq!(code(&no), 1, "{}{}", out(&no), err(&no));
    assert!(out(&no).contains("OUTSIDE the figure"), "{}", out(&no));
    assert!(out(&no).contains("worst difference 0.0099"), "{}", out(&no));
    // a miss elsewhere in the grid is not this pixel's
    let mut other = reference(&v, 0);
    other[0] += 0.5;
    let far = write_floats(&dir, "far.bin", &other);
    let fine = wb(
        &dir,
        &[
            "gpu",
            "fields.bench",
            "--grid",
            "12",
            "--pixel",
            "3,4",
            "--readback",
            &far,
        ],
    );
    assert_eq!(code(&fine), 0, "{}{}", out(&fine), err(&fine));
}

#[test]
fn a_pixel_refusal_says_what_to_do_next() {
    let dir = setup("pixel-refuse");
    for (arg, why) in [("5", "`--pixel 5` is not `<i>,<j>`"), ("a,1", "is not `<i>,<j>`")] {
        let o = wb(&dir, &["gpu", "fields.bench", "--grid", "8", "--pixel", arg]);
        assert_eq!(code(&o), 2, "{}{}", out(&o), err(&o));
        assert!(err(&o).contains(why), "{}", err(&o));
    }
    let outside = wb(&dir, &["gpu", "fields.bench", "--grid", "8", "--pixel", "8,0"]);
    assert_eq!(code(&outside), 2);
    assert!(err(&outside).contains("outside the 8x8 grid"), "{}", err(&outside));
    std::fs::write(dir.join("odd.bin"), [0u8; 20]).unwrap();
    let odd = wb(
        &dir,
        &[
            "gpu",
            "fields.bench",
            "--grid",
            "8",
            "--pixel",
            "1,1",
            "--readback",
            "odd.bin",
        ],
    );
    assert_eq!(code(&odd), 4, "{}{}", out(&odd), err(&odd));
    assert!(err(&odd).contains("5 floats"), "{}", err(&odd));
    let both = wb(
        &dir,
        &["gpu", "fields.bench", "--grid", "8", "--pixel", "1,1", "--json"],
    );
    assert_eq!(code(&both), 2, "{}{}", out(&both), err(&both));
    assert!(err(&both).contains("--pixel"), "{}", err(&both));
}

/// The picture blur example beside the kit's `view` and `shade` packages.
fn setup_blur(test: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-gpu-tests").join(test);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    std::fs::copy(here("../../bench/examples/blur-gpu.bench"), dir.join("blur.bench")).expect("copy");
    for p in ["view", "shade", "host"] {
        copy_dir(
            &here(&format!("../../bench/packages/{p}")),
            &dir.join(format!("packages/{p}")),
        );
    }
    dir
}

#[test]
fn a_picture_surfaces_words_end_with_its_texels_as_the_page_is_sent_them() {
    let dir = setup_blur("blur");
    let o = wb(&dir, &["gpu", "blur.bench", "--grid", "8", "--json"]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    let v = parse(&out(&o)).expect("json");
    let words: Vec<f64> = v.get("sets").unwrap().as_array().unwrap()[0]
        .get("words")
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w.as_f64().expect("number"))
        .collect();
    // 8 by 8 RGBA8 texels, one word each, after the uniforms'; texel (0, 0) is (240, 0, 0, 255)
    let texels = &words[words.len() - 64..];
    assert_eq!(texels[0], f64::from(0xFF00_00F0u32));
    // (1, 0): red 20, green 32, blue 0, alpha 255
    assert_eq!(texels[1], f64::from(0xFF00_2014u32));
}

#[test]
fn it_prints_the_static_cost_of_a_pixel_and_the_heaviest_loops_line() {
    let dir = setup("cost");
    std::fs::copy(here("../../bench/examples/data-gpu.bench"), dir.join("data.bench")).expect("copy");
    let text = std::fs::read_to_string(dir.join("data.bench")).expect("read");
    // the 1000-sample loop does more for one pixel than the 300-marble one
    let line = text
        .lines()
        .position(|l| l.contains("for i in 0 ..< ys.count"))
        .expect("the loop")
        + 1;
    let o = wb(&dir, &["gpu", "data.bench", "--grid", "2"]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    let t = out(&o);
    assert!(t.contains("cost (static, worst case): "), "{t}");
    assert!(
        t.contains(&format!("heaviest loop data.bench:{line}, 1000 iterations")),
        "{t}"
    );
    let o = wb(&dir, &["gpu", "data.bench", "--grid", "2", "--json"]);
    let v = parse(&out(&o)).expect("json");
    let cost = v.get("cost").expect("cost");
    assert!(
        cost.get("operations")
            .and_then(Value::as_f64)
            .is_some_and(|n| n > 1000.0)
    );
    let heavy = cost.get("heaviest").expect("a heaviest loop");
    assert_eq!(heavy.get("line").and_then(Value::as_f64), Some(line as f64));
    assert_eq!(heavy.get("iterations").and_then(Value::as_f64), Some(1000.0));
}

/// A driver that will compare a readback does not need the pixels before it draws: the interpreter computes them in the
/// comparison, and they cost minutes on the data-texture cases.
#[test]
fn without_a_reference_the_json_is_the_same_but_for_the_pixels() {
    let dir = setup("no-reference");
    let sets = ["--set", "angle=2.4,cx=75,cy=75", "--set", "angle=-5.5,cx=40,cy=110"];
    let full = json(&dir, "8", &sets);
    let mut args = sets.to_vec();
    args.push("--no-reference");
    let bare = json(&dir, "8", &args);
    let keys = |v: &Value| match v {
        Value::Object(o) => o.iter().map(|(k, _)| k.clone()).collect::<Vec<_>>(),
        other => panic!("an object, not {other:?}"),
    };
    assert_eq!(keys(&bare), keys(&full));
    for key in keys(&full).iter().filter(|k| *k != "sets") {
        assert_eq!(bare.get(key), full.get(key), "{key}");
    }
    let sets_of = |v: &Value| v.get("sets").unwrap().as_array().unwrap().to_vec();
    assert_eq!(sets_of(&bare).len(), 2);
    for (without, with) in sets_of(&bare).iter().zip(&sets_of(&full)) {
        let mut wanted = keys(with);
        wanted.retain(|k| k != "reference");
        assert_eq!(wanted.len(), keys(with).len() - 1, "each full set has a reference");
        assert_eq!(keys(without), wanted);
        for key in &wanted {
            assert_eq!(without.get(key), with.get(key), "{key}");
        }
    }
}

#[test]
fn no_reference_is_only_for_json_that_compares_nothing() {
    let dir = setup("no-reference-refused");
    let zeros = write_floats(&dir, "zeros.bin", &[0.0; 8 * 8 * 4]);
    for more in [
        vec!["--no-reference"],
        vec!["--no-reference", "--json", "--readback", zeros.as_str()],
        vec!["--no-reference", "--pixels", "--json"],
        vec!["--no-reference", "--pixel", "1,1"],
    ] {
        let mut args = vec!["gpu", "fields.bench", "--grid", "8"];
        args.extend(more.iter().copied());
        let o = wb(&dir, &args);
        assert_eq!(code(&o), 2, "{more:?}: {}{}", out(&o), err(&o));
        assert!(err(&o).contains("`--no-reference` only"), "{more:?}: {}", err(&o));
    }
}
