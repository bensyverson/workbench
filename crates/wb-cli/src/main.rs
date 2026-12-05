//! The `wb` binary: reads files from disk, hands the arguments to `wb-commands`, prints the answer.

use bench_check::SourceProvider;
use std::cell::RefCell;
use std::collections::HashMap;
use std::io::Write;
use std::path::Path;
use wb_commands::{Host, run_cli};

/// The disk behind a command: the only file I/O in the workspace's commands.
#[derive(Default)]
struct DiskHost {
    /// Data files already read. `data_file` lends bytes for as long as the host lives, so each is
    /// leaked once: the process runs one command and exits.
    data: RefCell<HashMap<String, Option<&'static [u8]>>>,
}

impl SourceProvider for DiskHost {
    fn file(&self, path: &str) -> Option<String> {
        std::fs::read_to_string(Path::new(path)).ok()
    }
    fn package(&self, _name: &str) -> Option<String> {
        None
    }
    fn data_file(&self, path: &str) -> Option<&[u8]> {
        *self.data.borrow_mut().entry(path.to_string()).or_insert_with(|| {
            std::fs::read(Path::new(path))
                .ok()
                .map(|b| &*Box::leak(b.into_boxed_slice()))
        })
    }
    /// The files in the pattern's folder with its extension; `None` when the folder cannot be read.
    fn data_glob(&self, pattern: &str) -> Option<Vec<String>> {
        let dir = pattern.rfind('/').map_or("", |i| &pattern[..i]);
        let rd = std::fs::read_dir(if dir.is_empty() { "." } else { dir }).ok()?;
        let mut found: Vec<String> = rd
            .filter_map(|e| e.ok())
            .filter(|e| e.path().is_file())
            .filter_map(|e| e.file_name().into_string().ok())
            .map(|n| if dir.is_empty() { n } else { format!("{dir}/{n}") })
            .filter(|p| bench_check::glob_stem(pattern, p).is_some())
            .collect();
        found.sort();
        Some(found)
    }
}

impl Host for DiskHost {
    fn read_entry(&self, path: &str) -> Result<String, String> {
        std::fs::read_to_string(Path::new(path)).map_err(|e| e.to_string())
    }
    fn read_bytes(&self, path: &str) -> Result<Vec<u8>, String> {
        std::fs::read(Path::new(path)).map_err(|e| e.to_string())
    }
    fn write_file(&self, path: &str, bytes: &[u8]) -> Result<(), String> {
        write_atomically(Path::new(path), bytes).map_err(|e| e.to_string())
    }
}

/// Writes a temp file beside `path` and renames it over, so a crash or a full disk leaves the old
/// file or the whole new one, never half of either. The file keeps its permissions.
fn write_atomically(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    // A symlink is written through, not replaced.
    let real = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let path = real.as_path();
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let temp = path.with_file_name(format!(".{name}.wb-tmp-{}", std::process::id()));
    let result = (|| {
        std::fs::write(&temp, bytes)?;
        if let Ok(meta) = std::fs::metadata(path) {
            std::fs::set_permissions(&temp, meta.permissions())?;
        }
        std::fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    result
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = run_cli(&args, &DiskHost::default());
    let _ = std::io::stdout().write_all(out.stdout.as_bytes());
    let _ = std::io::stderr().write_all(out.stderr.as_bytes());
    std::process::exit(out.exit as i32);
}
