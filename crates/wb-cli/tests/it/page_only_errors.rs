//! What the page shows only in a pane is on the command line too (leaf llif0k): a view that traps when it renders, a render
//! check's W-code, a panel's mistake and a GPU surface the page refuses each fail `wb check` (a workbench file) or
//! `wb preview` (a file with samples) with a nonzero exit and the finding in the output, so a model in a shell that sees only
//! what `wb` prints cannot ship them. Each case runs beside a clean control, so a test that cannot fail is caught. The surface
//! case is `gpu_check.rs`'s `a_shader_the_page_refuses_for_its_uniforms_...`.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const WB: &str = env!("CARGO_BIN_EXE_wb");

fn wb(args: &[&str]) -> Output {
    Command::new(WB).args(args).output().expect("run wb")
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

/// The survey workbench (the `workbench-page/survey` fixture, `crates/fixtures/`) in a temp folder, its `tally` package's text edited by `edit` and
/// rehashed. Returns the workbench file's path.
fn survey(test: &str, edit: impl Fn(&str) -> String) -> String {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("wb-page-only-errors")
        .join(test);
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(&here("../../crates/fixtures/workbench-page/survey"), &dir);
    let pkg = dir.join("packages/tally");
    let text = std::fs::read_to_string(pkg.join("tally.bench")).expect("read");
    let edited = edit(&text);
    std::fs::write(pkg.join("tally.bench"), edited).expect("write");
    let o = wb(&["package", "hash", &pkg.to_string_lossy()]);
    assert_eq!(code(&o), 0, "{}", out(&o));
    dir.join("survey.bench").to_string_lossy().into_owned()
}

/// The tally's board view with `body` as its returned node, and its `use view` line widened for a panel.
fn board(body: &str) -> impl Fn(&str) -> String + '_ {
    move |t: &str| {
        let swapped = t.replace(
            "    return el(.div, .(), [\n      el(.h3, .(), [text(p.title)]),\n      el(.p, .(), [text(\"{st.count} found, {st.points} points, {st.left} left\")]),\n    ])",
            body,
        );
        assert_ne!(swapped, t, "the survey's board changed: the test must change with it");
        swapped
    }
}

#[test]
fn a_view_that_traps_when_it_renders_fails_wb_check() {
    let clean = survey("trap-control", |t| t.to_owned());
    let o = wb(&["check", &clean]);
    assert_eq!(code(&o), 0, "the unedited survey checks clean: {}", out(&o));
    let bad = survey(
        "trap",
        board("    let xs = [1, 2]\n    let i = st.count + 5\n    return el(.div, .(), [text(\"{xs[i]}\")])"),
    );
    let o = wb(&["check", &bad]);
    assert_eq!(code(&o), 1, "{}", out(&o));
    assert!(out(&o).contains(" W001 ") && out(&o).contains("trap"), "{}", out(&o));
    assert!(out(&o).contains("view `board`"), "it names the view: {}", out(&o));
}

#[test]
fn a_render_check_finding_fails_wb_check() {
    let bad = survey(
        "w007",
        board("    return el(.div, .(), [el(.h3, .(r: 3.0), [text(p.title)])])"),
    );
    let o = wb(&["check", &bad]);
    assert_eq!(code(&o), 1, "{}", out(&o));
    assert!(out(&o).contains(" W007 ") && out(&o).contains("`r`"), "{}", out(&o));
}

#[test]
fn a_panels_mistake_fails_wb_check() {
    let bad = survey("panel", |t| {
        let wide = t.replace(
            "use view { Node, View, Extent, el, text }",
            "use view { Node, View, Box, Extent, el, text, col, meter }",
        );
        let end = wide.rfind('}').expect("the ui block's end");
        format!(
            "{}  /// Gauge\n  fn gauge(st: State, p: Tally, v: View) -> Box {{\n    return col(.(pad: 4.0), [meter(3.0, 8.0, 2.0, .(tone: .good))])\n  }}\n}}\n",
            &wide[..end]
        )
    });
    let o = wb(&["check", &bad]);
    assert_eq!(code(&o), 1, "{}", out(&o));
    assert!(
        out(&o).contains(" G003 ") && out(&o).contains("view `gauge`"),
        "{}",
        out(&o)
    );
}

/// A file with a `preview` sample and one view whose body is `body`, in a temp folder beside the kit's `view` package.
fn previewed(test: &str, body: &str) -> String {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("wb-page-only-errors")
        .join(test);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    copy_dir(&here("../../bench/packages/view"), &dir.join("packages/view"));
    let text = format!(
        "bench 1\nuse view {{ View, Node, el, text }}\n\nrecord St {{ n: int }}\npub builder Cfg {{ title: String = \"a\" }}\npub language Cfg {{\n  fn init(p: Cfg) -> St {{ return St(n: 0) }}\n  fn step(st: inout St, p: Cfg) {{}}\n}}\npub ui Cfg {{\n  /// Board\n  fn board(st: St, p: Cfg, v: View) -> Node {{\n{body}\n  }}\n  preview rest() -> (St, Cfg) {{ return (St(n: 0), Cfg()) }}\n}}\npub let cfg = Cfg()\n"
    );
    std::fs::write(dir.join("a.bench"), text).expect("write");
    dir.join("a.bench").to_string_lossy().into_owned()
}

#[test]
fn wb_preview_fails_on_a_trap_and_on_a_render_finding_and_not_on_a_clean_view() {
    let clean = previewed("preview-control", "    return el(.div, .(), [text(\"x\")])");
    let o = wb(&["preview", &clean]);
    assert_eq!(code(&o), 0, "{}", out(&o));
    let trap = previewed(
        "preview-trap",
        "    let xs = [1, 2]\n    let i = st.n + 5\n    return el(.div, .(), [text(\"{xs[i]}\")])",
    );
    let o = wb(&["preview", &trap]);
    assert_eq!(code(&o), 1, "{}{}", out(&o), String::from_utf8_lossy(&o.stderr));
    assert!(
        String::from_utf8_lossy(&o.stderr).contains("out of range") || out(&o).contains("out of range"),
        "{}{}",
        out(&o),
        String::from_utf8_lossy(&o.stderr)
    );
    let w007 = previewed("preview-w007", "    return el(.div, .(r: 3.0), [text(\"x\")])");
    let o = wb(&["preview", &w007]);
    assert_eq!(code(&o), 1, "{}", out(&o));
    assert!(out(&o).contains("W007"), "{}", out(&o));
}
