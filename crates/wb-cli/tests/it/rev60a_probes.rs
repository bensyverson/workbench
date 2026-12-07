//! rev60a's probes of `wb check`'s render check: a preview that cannot run is not a view that is clean.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use wb_package::hash_bytes;

const WB: &str = env!("CARGO_BIN_EXE_wb");

fn here(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(rel)
}

fn setup(test: &str, edit: impl Fn(&str) -> String) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-rev60a").join(test);
    let _ = std::fs::remove_dir_all(&dir);
    let pkg = dir.join("packages/fm");
    std::fs::create_dir_all(&pkg).expect("mkdir");
    std::fs::copy(here("tests/fixtures/check/voice.bench"), dir.join("voice.bench")).expect("copy");
    let text = edit(&std::fs::read_to_string(here("tests/fixtures/check/fm.bench")).expect("read"));
    std::fs::write(pkg.join("fm.bench"), &text).expect("write");
    let manifest = format!(
        "{{\"name\": \"fm\", \"version\": \"1.0.0\", \"modules\": [\"fm.bench\"], \"files\": {{\"fm.bench\": \"{}\"}}}}",
        hash_bytes(text.as_bytes())
    );
    std::fs::write(pkg.join("wb-package.json"), manifest).expect("write");
    dir
}

fn wb(dir: &Path, args: &[&str]) -> Output {
    Command::new(WB).current_dir(dir).args(args).output().expect("run wb")
}

/// Only the clean view `snug` is left, and a preview whose sample traps: the check must say the preview did not run,
/// not pass the package as clean.
#[test]
fn probe_a_preview_that_traps_is_not_a_clean_check() {
    let dir = setup("trap", |t| {
        let a = t.find("  /// An attribute no div takes.").expect("stray");
        let b = t.find("  fn panel(").expect("panel");
        let t = t[..a].to_string() + &t[b..];
        t.replace(
            "  preview quiet()",
            "  preview boom() -> (Voice, Fm) { let xs: [int] = []\n    return (Voice(notes: [xs[0]], tick: 0), Fm().ratio(2.0).level(5.0)) }\n  preview quiet()",
        )
    });
    let o = wb(&dir, &["check", "voice.bench"]);
    let text = String::from_utf8_lossy(&o.stdout).into_owned();
    assert_eq!(
        o.status.code(),
        Some(1),
        "a preview that traps passed unremarked:\n{text}"
    );
    assert!(
        text.contains("W001") && text.contains("preview `boom`") && !text.contains("preview `quiet`"),
        "{text}"
    );
}
