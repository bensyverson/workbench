//! The `gpu` slot check in the commands: `wb bench check` and `wb check` list each refusal of a function
//! value in a `gpu` place, with its code and the cause's place, and leave a clean one alone. The check is
//! `bench_ir::check_gpu_slots` (its own tests hold each code); these hold that the commands join it.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use wb_package::hash_bytes;

const WB: &str = env!("CARGO_BIN_EXE_wb");

fn wb(dir: &Path, args: &[&str]) -> Output {
    Command::new(WB).current_dir(dir).args(args).output().expect("run wb")
}
fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}
fn code(o: &Output) -> i32 {
    o.status.code().expect("exit code")
}
fn here(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(rel)
}

/// A scratch folder for one test.
fn dir(test: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-gpu-check").join(test);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("mkdir");
    d
}

fn fields() -> String {
    std::fs::read_to_string(here("../../examples/fields-live/fields.bench")).expect("read fields.bench")
}

#[test]
fn the_fields_example_with_its_swirl_in_a_gpu_slot_checks_clean() {
    let d = dir("fields-ok");
    std::fs::write(d.join("fields.bench"), fields()).expect("write");
    let o = wb(&d, &["bench", "check", "fields.bench"]);
    assert_eq!((code(&o), out(&o)), (0, "ok fields.bench\n".to_string()));
}

/// The fields sketches `use shade`, built in like `view`: no `packages/` folder above the file.
#[test]
fn use_shade_checks_in_a_folder_with_no_packages_folder() {
    let d = dir("shade-builtin");
    std::fs::write(
        d.join("bulge.bench"),
        std::fs::read_to_string(here("../../examples/fields-live/bulge.bench")).expect("read"),
    )
    .expect("write");
    let o = wb(&d, &["bench", "check", "bulge.bench"]);
    assert_eq!(
        (code(&o), out(&o)),
        (0, "ok bulge.bench\n".to_string()),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
}

/// A held `shade` with other text is refused as `workbench` and `units` are (A078); the kit's own text is used.
#[test]
fn a_held_shade_package_with_other_text_is_refused() {
    let d = dir("shade-other");
    std::fs::write(
        d.join("bulge.bench"),
        std::fs::read_to_string(here("../../examples/fields-live/bulge.bench")).expect("read"),
    )
    .expect("write");
    let p = d.join("packages").join("shade");
    std::fs::create_dir_all(&p).expect("mkdir");
    let text = "bench 1\nexport fn smoothstep(a: f32, b: f32, x: f32) -> f32 {\n  return x\n}\n";
    std::fs::write(p.join("shade.bench"), text).expect("write");
    let manifest = format!(
        "{{\"name\":\"shade\",\"version\":\"0.1.0\",\"description\":\"x\",\"modules\":[\"shade.bench\"],\"files\":{{\"shade.bench\":\"{}\"}}}}",
        hash_bytes(text.as_bytes())
    );
    std::fs::write(p.join("wb-package.json"), manifest).expect("write");
    let o = wb(&d, &["bench", "check", "bulge.bench"]);
    assert_eq!(code(&o), 1, "{}", out(&o));
    assert!(out(&o).contains("A078"), "{}", out(&o));
}

#[test]
fn a_swirl_that_uses_an_f64_and_a_trapping_conversion_is_listed_with_its_codes() {
    let d = dir("fields-bad");
    let text = fields().replace(
        "let dist = length(d)",
        "let dist = length(d) + f32(f64(1.0) * 2.0) + f32(int(uv.x) + 1)",
    );
    std::fs::write(d.join("fields.bench"), text).expect("write");
    let o = wb(&d, &["bench", "check", "fields.bench"]);
    let text = out(&o);
    assert_eq!(code(&o), 1, "{text}");
    assert!(text.contains("fields.bench:") && text.contains(" R001 "), "{text}");
    assert!(text.contains(" R007 "), "{text}");
    assert!(text.contains("through `swirled`"), "{text}");
    // The same findings as JSON, each with its code.
    let j = out(&wb(&d, &["bench", "check", "fields.bench", "--json"]));
    assert!(j.contains("\"R001\"") && j.contains("\"R007\""), "{j}");
}

#[test]
fn every_trapping_operation_is_listed_in_one_run() {
    let d = dir("fields-traps");
    let text = fields().replace(
        "let dist = length(d)",
        "let dist = length(d) + f32(int(uv.x) + 1) + f32(int(uv.y) * 2)",
    );
    std::fs::write(d.join("fields.bench"), text).expect("write");
    let text = out(&wb(&d, &["bench", "check", "fields.bench"]));
    let traps = text.lines().filter(|l| l.contains(" R007 ")).count();
    assert!(
        traps >= 4,
        "two conversions and two operations, one finding each: {text}"
    );
    assert!(
        text.contains("[gpu.whole]"),
        "a conversion's tip names the way out: {text}"
    );
}

/// `voice.bench` beside `packages/fm/`, with `extra` appended to the workbench file.
fn workbench(test: &str, extra: &str) -> PathBuf {
    let d = dir(test);
    let pkg = d.join("packages/fm");
    std::fs::create_dir_all(&pkg).expect("mkdir");
    let voice = std::fs::read_to_string(here("tests/fixtures/check/voice.bench")).expect("read");
    std::fs::write(d.join("voice.bench"), format!("{voice}\n{extra}\n")).expect("write");
    let text = std::fs::read_to_string(here("tests/fixtures/check/fm.bench")).expect("read");
    std::fs::write(pkg.join("fm.bench"), &text).expect("write");
    let manifest = format!(
        "{{\"name\": \"fm\", \"version\": \"1.0.0\", \"modules\": [\"fm.bench\"], \"files\": {{\"fm.bench\": \"{}\"}}}}",
        hash_bytes(text.as_bytes())
    );
    std::fs::write(pkg.join("wb-package.json"), manifest).expect("write");
    d
}

const GPU_FUNCTIONS: &str = "fn run(f: gpu (vec2f) -> vec4f) -> vec4f { return f(vec2f(0.0, 0.0)) }\n";

#[test]
fn wb_check_lists_a_gpu_refusal_of_the_workbench_file_and_a_clean_one_is_quiet() {
    let clean = workbench(
        "check-ok",
        &format!("{GPU_FUNCTIONS}fn a() -> vec4f {{ return run((uv) => vec4f(uv.x, uv.y, 0.0, 1.0)) }}"),
    );
    // The fixture's own views have findings (render_check.rs's); the gpu check adds none.
    let text = out(&wb(&clean, &["check", "voice.bench"]));
    assert!(!text.contains(" R0"), "{text}");
    let bad = workbench(
        "check-bad",
        &format!("{GPU_FUNCTIONS}fn a() -> vec4f {{ return run((uv) => vec4f(f32(f64(uv.x)), 0.0, 0.0, 1.0)) }}"),
    );
    let o = wb(&bad, &["check", "voice.bench"]);
    let text = out(&o);
    assert_eq!(code(&o), 1, "{text}");
    assert!(text.contains("voice.bench:") && text.contains(" R001 "), "{text}");
}

/// A shader that captures a record holding a list: `max` is how many items it may hold, each a row of the page's
/// uniforms. (A list captured on its own past the limit moves into a data texture; one inside a record cannot.)
fn captures_list(max: u32) -> String {
    format!(
        "{GPU_FUNCTIONS}record Big {{ xs: [vec4f max {max}] }}\nfn a(big: Big) -> vec4f {{ return run((uv) => vec4f(f32(big.xs.count), uv.y, 0.0, 1.0)) }}"
    )
}

#[test]
fn a_shader_the_page_refuses_for_its_uniforms_fails_bench_check_and_check() {
    // 300 rows is past the 224 a fragment shader is promised: the page refuses the surface (R008), and so does the check
    let d = dir("uniform-rows-bench");
    std::fs::write(d.join("a.bench"), format!("bench 1\n{}", captures_list(300))).expect("write");
    let o = wb(&d, &["bench", "check", "a.bench"]);
    assert_eq!(code(&o), 1, "{}", out(&o));
    assert!(out(&o).contains(" R008 "), "{}", out(&o));
    // the same file with a list that fits is clean
    std::fs::write(d.join("a.bench"), format!("bench 1\n{}", captures_list(20))).expect("write");
    let o = wb(&d, &["bench", "check", "a.bench"]);
    assert_eq!((code(&o), out(&o)), (0, "ok a.bench\n".to_string()));
    // and a workbench file's check lists it too
    let w = workbench("uniform-rows-check", &captures_list(300));
    let o = wb(&w, &["check", "voice.bench"]);
    assert_eq!(code(&o), 1, "{}", out(&o));
    assert!(out(&o).contains(" R008 "), "{}", out(&o));
}

/// A workbench whose part's view returns a `surface` (`SHADE_SURFACE`) or a plain view (`SHADE_PLAIN`): a
/// workbench pane asks the GPU for no program, so a surface in a workbench view draws nothing, and `wb check`
/// says so (W017) — the same view in a Program run alone does draw it. The clean control is the plain view.
const PIX_HEAD: &str = "bench 1\nuse view { Node, View, el, text, surface }\n\nexport builder Pix { }\n\nrecord State { n: int }\n\npub language Pix {\n  fn clock(p: Pix) -> Clock {\n    return .demand\n  }\n  fn init(p: Pix) -> State {\n    return State(n: 0)\n  }\n  fn step(st: inout State, p: Pix) {\n    st.n += 1\n  }\n  fn text(st: State, p: Pix) -> String {\n    return \"shade {st.n}\"\n  }\n}\n\npub ui Pix {\n  fn pic(st: State, p: Pix, v: View) -> Node {\n";

fn pix_surface() -> String {
    format!(
        "{PIX_HEAD}    return el(.div, .(), [\n      surface((uv) => vec4f(uv.x, uv.y, 0.0, 1.0), .(x: 0.0, y: 0.0, width: 1.0, height: 1.0)),\n    ])\n  }}\n}}\n"
    )
}

fn pix_plain() -> String {
    format!("{PIX_HEAD}    return el(.div, .(), [el(.span, .(), [text(\"shade\")])])\n  }}\n}}\n")
}

/// The workbench file over a `packages/pix/` whose `pic` view is `pic`.
fn surface_workbench(test: &str, pic: &str) -> PathBuf {
    let d = dir(test);
    let pkg = d.join("packages/pix");
    std::fs::create_dir_all(&pkg).expect("mkdir");
    std::fs::write(pkg.join("pix.bench"), pic).expect("write");
    let manifest = format!(
        "{{\"name\": \"pix\", \"version\": \"1.0.0\", \"modules\": [\"pix.bench\"], \"files\": {{\"pix.bench\": \"{}\"}}}}",
        hash_bytes(pic.as_bytes())
    );
    std::fs::write(pkg.join("wb-package.json"), manifest).expect("write");
    std::fs::write(
        d.join("pix.bench"),
        "bench 1\nuse workbench { Workbench }\nuse pix { Pix }\n\nlet thing = Pix()\n\npub let w = Workbench()\n  .part(thing)\n  .show(.row(items: [(1, thing)]))\n",
    )
    .expect("write");
    d
}

#[test]
fn a_surface_in_a_workbench_views_view_is_refused_by_check_and_a_plain_one_is_quiet() {
    let d = surface_workbench("surface-wb", &pix_surface());
    let o = wb(&d, &["check", "pix.bench"]);
    assert_eq!(code(&o), 1, "{}", out(&o));
    let text = out(&o);
    assert!(text.contains(" W017 "), "{text}");
    assert!(text.contains("image"), "the tip names the way out: {text}");
    assert!(text.contains("pic"), "the finding names the view: {text}");
    // the clean control: the same file whose view holds no surface checks quiet
    let clean = surface_workbench("surface-wb-clean", &pix_plain());
    let o = wb(&clean, &["check", "pix.bench"]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), String::from_utf8_lossy(&o.stderr));
    assert!(!out(&o).contains("W017"), "{}", out(&o));
}

#[test]
fn a_surface_that_calls_a_cpu_only_kit_function_says_so_once_in_wb_gpu() {
    let d = dir("kit-surface");
    let text = "bench 1
use view { Node, View, el, surface }
use roots { solveQuartic }

pub builder Bands {
  shown: bool = true,
}

record State { shown: bool = true }

pub language Bands {
  fn init(p: Bands) -> State {
    return State()
  }
}

fn shade(uv: vec2f) -> vec4f {
  let r = solveQuartic(1.0, 0.0, -1.0, 0.0, 0.0)
  return vec4f(f32(r.count), uv.y, 0.0, 1.0)
}

pub let bands = Bands()

pub ui Bands {
  /// Bands
  fn picture(st: State, p: Bands, v: View) -> Node {
    return el(.svg, .(), [surface((uv) => shade(uv), .(x: 0.0, y: 0.0, width: 1.0, height: 1.0))])
  }
}
";
    std::fs::write(d.join("kit.bench"), text).expect("write");
    let o = wb(&d, &["gpu", "kit.bench", "--grid", "4"]);
    let said = out(&o) + &String::from_utf8_lossy(&o.stderr);
    assert_eq!(code(&o), 1, "{said}");
    assert!(said.contains("`solveQuartic` of the kit package `roots`"), "{said}");
    assert!(said.len() < 2000, "one finding, not {} bytes", said.len());
}
