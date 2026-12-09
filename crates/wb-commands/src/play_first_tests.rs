//! `wb play` of a workbench evaluates each part's `init` once (leaf `joJ8zm`): composing the file evaluates `init` for
//! the parts whose frames declare an extent, and the run starts on those states.

use crate::{Exit, Host, run_cli};
use bench_check::{MemorySources, PackageNote, SourceProvider};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/lens-bench/");

/// Lens Bench's workbench file and its two packages, in memory.
struct Lens {
    entry: String,
    files: MemorySources,
}

impl SourceProvider for Lens {
    fn file(&self, path: &str) -> Option<String> {
        self.files.file(path)
    }
    fn package(&self, name: &str) -> Option<String> {
        self.files.package(name)
    }
    fn package_paths(&self, name: &str) -> Option<Vec<String>> {
        self.files.package_paths(name)
    }
    fn package_file(&self, name: &str, path: &str) -> Option<String> {
        self.files.package_file(name, path)
    }
    fn package_notes(&self, name: &str) -> Vec<PackageNote> {
        self.files.package_notes(name)
    }
}

impl Host for Lens {
    fn read_entry(&self, _: &str) -> Result<String, String> {
        Ok(self.entry.clone())
    }
    fn read_bytes(&self, _: &str) -> Result<Vec<u8>, String> {
        Err("no such file".to_string())
    }
    fn write_file(&self, _: &str, _: &[u8]) -> Result<(), String> {
        Ok(())
    }
}

fn lens() -> Lens {
    let mut m = MemorySources::new();
    for pkg in ["lensbench", "scene"] {
        let mut files: Vec<(String, String)> = std::fs::read_dir(format!("{ROOT}packages/{pkg}"))
            .expect("the package")
            .map(|e| e.expect("an entry").path())
            .filter(|p| p.extension().is_some_and(|x| x == "bench"))
            .map(|p| {
                let text = std::fs::read_to_string(&p).expect("a file");
                (p.file_name().expect("a name").to_string_lossy().into_owned(), text)
            })
            .collect();
        files.sort();
        let refs: Vec<(&str, &str)> = files.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
        m = m.with_package_files(pkg, &refs);
    }
    Lens {
        entry: std::fs::read_to_string(format!("{ROOT}lens-bench.bench")).expect("the workbench"),
        files: m,
    }
}

#[test]
fn playing_lens_bench_evaluates_each_part_s_init_once() {
    let host = lens();
    let args: Vec<String> = ["play", "lens-bench.bench"].iter().map(|a| (*a).to_string()).collect();
    let before = wb_run::init_evaluations();
    let o = run_cli(&args, &host);
    let evaluated = wb_run::init_evaluations() - before;
    assert_eq!(o.exit, Exit::Ok, "{}{}", o.stdout, o.stderr);
    assert_eq!(evaluated, 2, "Lens Bench has two parts, the design and the stage");
}
