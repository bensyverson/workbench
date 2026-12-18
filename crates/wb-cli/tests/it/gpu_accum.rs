//! `wb gpu --passes <n>`: an accumulating surface (`accumulate`, `[gpu.accumulate]`) whose picture is DEFINED as the `f32`
//! mean of its shader over the passes 0 to `n` - 1, summed in pass order. The reference the verb prints is that definition on
//! the IR interpreter; these tests hold it to a hand-made mean, and hold the refusals.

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

/// A Program with one surface whose `surface` expression is `node` (with `k` the `gain` param as an `f32`).
fn source(node: &str) -> String {
    format!(
        r#"bench 1
use view {{ Node, View, Extent, el, text, surface, accumulate, accumulateShown }}

pub builder Acc {{
  gain: Param<f64>,
}}

record State {{ shown: bool }}

pub language Acc {{
  fn clock(p: Acc) -> Clock {{
    return .demand
  }}
  fn init(p: Acc) -> State {{
    return State(shown: true)
  }}
  fn text(st: State, p: Acc) -> String {{
    return "{{p.name}}"
  }}
}}

pub let acc = Acc()
  .gain(param(1.0, in: 0.5...2.0))

frame picture: 2

pub ui Acc {{
  frame picture(st: State, p: Acc) -> Extent {{
    return Extent(min: vec2(0.0, 0.0), max: vec2(1.0, 1.0), y: .up)
  }}
  /// Acc
  /// An accumulating surface.
  fn show(st: State, p: Acc, v: View) -> Node @ picture {{
    let k = f32(p.gain.value)
    return el(.svg, .(), [
      {node},
    ])
  }}
}}
"#
    )
}

/// The folder for one test, holding `acc.bench` with `node` as its surface and the kit's packages.
fn setup(test: &str, node: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-gpu-accum").join(test);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    std::fs::write(dir.join("acc.bench"), source(node)).expect("write");
    for p in ["view", "shade", "host"] {
        copy_dir(
            &here(&format!("../../bench/packages/{p}")),
            &dir.join(format!("packages/{p}")),
        );
    }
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

fn reference(v: &Value) -> Vec<f32> {
    v.get("sets").unwrap().as_array().unwrap()[0]
        .get("reference")
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_f64().unwrap() as f32)
        .collect()
}

const SHADER: &str = "(uv, n) => vec4f(uv.x + f32(n) * 0.125 * k, uv.y * f32(n), 0.5, 1.0)";

/// The red probe: `accumulate(<shader>, .(…, passes: 4))` did not check (there was no such node), and now it
/// checks and its reference is the hand mean of four interpreter passes, summed in pass order and divided once.
#[test]
fn the_reference_is_the_f32_mean_over_the_passes() {
    let dir = setup(
        "mean",
        &format!("accumulate({SHADER}, .(x: 0.0, y: 0.0, width: 1.0, height: 1.0, passes: 4))"),
    );
    let o = wb(&dir, &["gpu", "acc.bench", "--grid", "4", "--passes", "4", "--json"]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    let got = reference(&parse(&out(&o)).expect("json"));
    assert_eq!(got.len(), 4 * 4 * 4);
    let mut want = Vec::new();
    for j in 0..4u32 {
        for i in 0..4u32 {
            let (u, v) = ((i as f32 + 0.5) / 4.0, (j as f32 + 0.5) / 4.0);
            let mut sum = [0.0f32; 4];
            for n in 0..4u32 {
                let s = [u + n as f32 * 0.125, v * n as f32, 0.5, 1.0];
                for c in 0..4 {
                    sum[c] += s[c];
                }
            }
            want.extend(sum.map(|x| x / 4.0));
        }
    }
    assert_eq!(got, want);
}

/// `show` runs on the mean, not on each pass.
#[test]
fn show_is_applied_to_the_mean() {
    let dir = setup(
        "show",
        &format!(
            "accumulateShown({SHADER}, (m) => vec4f(m.x * m.x, m.y, m.z, 1.0), .(x: 0.0, y: 0.0, width: 1.0, height: 1.0, passes: 4))"
        ),
    );
    let o = wb(&dir, &["gpu", "acc.bench", "--grid", "2", "--passes", "4", "--json"]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    let got = reference(&parse(&out(&o)).expect("json"));
    // pixel (0, 0): u = 0.25, the mean of u + n/8 over n = 0..3 is 0.25 + 0.1875
    let mx = (0.25f32 + 0.0 + 0.25 + 0.125 + 0.25 + 0.25 + 0.25 + 0.375) / 4.0;
    assert_eq!(got[0], mx * mx);
    assert_eq!(got[3], 1.0);
}

/// `--passes` says how many passes the reference sums; the surface's own `passes:` is what the page draws. They may
/// differ (the verb asks for a cheaper check of a long picture), and the one the verb was given wins.
#[test]
fn passes_default_to_the_surfaces_own() {
    let dir = setup(
        "default",
        &format!("accumulate({SHADER}, .(x: 0.0, y: 0.0, width: 1.0, height: 1.0, passes: 2))"),
    );
    let two = wb(&dir, &["gpu", "acc.bench", "--grid", "2", "--json"]);
    let said = wb(&dir, &["gpu", "acc.bench", "--grid", "2", "--passes", "2", "--json"]);
    assert_eq!(code(&two), 0, "{}{}", out(&two), err(&two));
    assert_eq!(out(&two), out(&said));
}

#[test]
fn passes_on_a_plain_surface_is_refused_and_so_is_a_bad_count() {
    let dir = setup(
        "plain",
        "surface((uv) => vec4f(uv.x, uv.y, 0.5, 1.0), .(x: 0.0, y: 0.0, width: 1.0, height: 1.0))",
    );
    let o = wb(&dir, &["gpu", "acc.bench", "--grid", "2", "--passes", "4"]);
    assert_eq!(code(&o), 2, "{}{}", out(&o), err(&o));
    assert!(err(&o).contains("does not accumulate"), "{}", err(&o));
    let o = wb(&dir, &["gpu", "acc.bench", "--grid", "2", "--passes", "0"]);
    assert_eq!(code(&o), 2, "{}{}", out(&o), err(&o));
    assert!(err(&o).contains("from 1"), "{}", err(&o));
}

/// The page's two programs reach the parity driver: the pass program is the top-level `glsl`, `table` and `words`, the
/// show program and the passes are `accumulate`, and each set's `showWords` are what follows the passes in a draw.
#[test]
fn the_json_carries_both_programs_and_the_shows_words() {
    let dir = setup(
        "json",
        &format!(
            "accumulateShown({SHADER}, (m) => vec4f(m.x * k, m.y, m.z, 1.0), .(x: 0.0, y: 0.0, width: 1.0, height: 1.0, passes: 3))"
        ),
    );
    let o = wb(&dir, &["gpu", "acc.bench", "--grid", "2", "--passes", "5", "--json"]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    let v = parse(&out(&o)).expect("json");
    let text = |v: &Value, k: &str| v.get(k).unwrap().as_str().unwrap().to_owned();
    assert!(text(&v, "glsl").contains("uniform int wb_pass;"));
    let acc = v.get("accumulate").expect("accumulate");
    assert_eq!(
        acc.get("passes").unwrap().as_f64(),
        Some(5.0),
        "the verb's own count wins"
    );
    let show = acc.get("show").unwrap();
    assert!(text(show, "glsl").contains("uniform float wb_passes;"));
    assert!(!text(show, "table").is_empty());
    let set = &v.get("sets").unwrap().as_array().unwrap()[0];
    // the show's one uniform is the gain `k` = 1.0
    let words: Vec<f64> = set
        .get("showWords")
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w.as_f64().unwrap())
        .collect();
    assert_eq!(words, [f64::from(1.0f32.to_bits())]);
}

#[test]
fn a_surface_with_no_show_still_names_the_program_that_draws_the_mean() {
    let dir = setup(
        "json-mean",
        &format!("accumulate({SHADER}, .(x: 0.0, y: 0.0, width: 1.0, height: 1.0, passes: 2))"),
    );
    let o = wb(&dir, &["gpu", "acc.bench", "--grid", "2", "--json"]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    let v = parse(&out(&o)).expect("json");
    let show = v.get("accumulate").unwrap().get("show").unwrap();
    assert!(show.get("glsl").unwrap().as_str().unwrap().contains("/ wb_passes;"));
    let set = &v.get("sets").unwrap().as_array().unwrap()[0];
    assert!(set.get("showWords").unwrap().as_array().unwrap().is_empty());
    // a plain surface has none of it
    let plain = setup(
        "json-plain",
        "surface((uv) => vec4f(uv.x, uv.y, 0.5, 1.0), .(x: 0.0, y: 0.0, width: 1.0, height: 1.0))",
    );
    let o = wb(&plain, &["gpu", "acc.bench", "--grid", "2", "--json"]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    assert!(parse(&out(&o)).expect("json").get("accumulate").is_none());
}

/// The slot check lowers each `gpu` place as its own role: an accumulating surface's `(uv, pass)` shader and its `show` are
/// not pixel shaders, and `wb bench check` and `wb bundle` must not refuse them as such.
#[test]
fn the_checks_and_the_bundle_take_an_accumulating_surface() {
    let rect = "x: 0.0, y: 0.0, width: 1.0, height: 1.0, passes: 4";
    for (name, node) in [
        ("check-acc", format!("accumulate({SHADER}, .({rect}))")),
        (
            "check-shown",
            format!("accumulateShown({SHADER}, (m) => vec4f(m.x * k, m.y, m.z, 1.0), .({rect}))"),
        ),
        (
            "check-plain",
            "surface((uv) => vec4f(uv.x, uv.y, 0.5, 1.0), .(x: 0.0, y: 0.0, width: 1.0, height: 1.0))".to_owned(),
        ),
    ] {
        let dir = setup(name, &node);
        let o = wb(&dir, &["bench", "check", "acc.bench"]);
        assert_eq!(
            (code(&o), out(&o)),
            (0, "ok acc.bench\n".to_owned()),
            "{name}: {}",
            err(&o)
        );
        let page = dir.join("page.html");
        let core = dir.join("core.wasm");
        std::fs::write(&core, [0, 97, 115, 109, 1, 0, 0, 0]).expect("write");
        let o = wb(
            &dir,
            &[
                "bundle",
                "acc.bench",
                "--wasm",
                core.to_str().expect("utf-8"),
                "--out",
                page.to_str().expect("utf-8"),
            ],
        );
        assert_eq!(code(&o), 0, "{name}: {}{}", out(&o), err(&o));
    }
}

/// A shader that does not fit its role is still refused, in words that say what the role takes.
#[test]
fn a_function_of_no_role_is_still_refused_readably() {
    let dir = setup(
        "check-bad",
        "surface((uv) => vec4f(uv.x, uv.y, 0.5, 1.0), .(x: 0.0, y: 0.0, width: 1.0, height: 1.0))",
    );
    let text = std::fs::read_to_string(dir.join("acc.bench")).expect("read");
    // a pixel shader that takes a second `f32`: no slot type allows it, so the checker refuses before any lowering
    let bad = text.replace("(uv) =>", "(uv, k2) =>");
    std::fs::write(dir.join("acc.bench"), bad).expect("write");
    let o = wb(&dir, &["bench", "check", "acc.bench"]);
    assert_eq!(code(&o), 1, "{}", out(&o));
}

#[test]
fn the_pixel_debugger_says_it_has_no_pass_index_for_an_accumulating_surface() {
    let dir = setup(
        "pixel",
        &format!("accumulate({SHADER}, .(x: 0.0, y: 0.0, width: 1.0, height: 1.0, passes: 2))"),
    );
    let o = wb(&dir, &["gpu", "acc.bench", "--grid", "2", "--pixel", "0,0"]);
    assert_eq!(code(&o), 2, "{}{}", out(&o), err(&o));
    assert!(err(&o).contains("no pass index"), "{}", err(&o));
}

#[test]
fn passes_on_a_plain_surface_is_refused_with_a_pixel_too() {
    let dir = setup(
        "plain-pixel",
        "surface((uv) => vec4f(uv.x, uv.y, 0.5, 1.0), .(x: 0.0, y: 0.0, width: 1.0, height: 1.0))",
    );
    let o = wb(
        &dir,
        &["gpu", "acc.bench", "--grid", "2", "--pixel", "0,0", "--passes", "4"],
    );
    assert_eq!(code(&o), 2, "{}{}", out(&o), err(&o));
    assert!(err(&o).contains("does not accumulate"), "{}", err(&o));
}

#[test]
fn a_surface_whose_passes_is_w020_is_refused_not_summed_as_something_else() {
    for bad in ["0", "-3", "1000001"] {
        let dir = setup(
            "w020",
            &format!("accumulate({SHADER}, .(x: 0.0, y: 0.0, width: 1.0, height: 1.0, passes: {bad}))"),
        );
        for more in [&["--json"][..], &[][..]] {
            let mut args = vec!["gpu", "acc.bench", "--grid", "2"];
            args.extend_from_slice(more);
            let o = wb(&dir, &args);
            assert_ne!(code(&o), 0, "{bad}: {}", out(&o));
            assert!(
                err(&o).contains("W020") && err(&o).contains(bad),
                "{bad}: {}{}",
                out(&o),
                err(&o)
            );
        }
        // the verb's own count is a way out for a look at the shader
        let o = wb(&dir, &["gpu", "acc.bench", "--grid", "2", "--passes", "2", "--json"]);
        assert_eq!(code(&o), 0, "{bad}: {}{}", out(&o), err(&o));
    }
}
