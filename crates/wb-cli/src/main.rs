//! The `wb` binary: reads files from disk, hands the arguments to `wb-commands`, prints the answer.

use bench_check::SourceProvider;
use std::io::Write;
use std::path::Path;
use wb_commands::{Host, run_cli};

/// The disk behind a command: the only file I/O in the workspace's commands.
struct DiskHost;

impl SourceProvider for DiskHost {
    fn file(&self, path: &str) -> Option<String> {
        std::fs::read_to_string(Path::new(path)).ok()
    }
    fn package(&self, _name: &str) -> Option<String> {
        None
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
        std::fs::write(Path::new(path), bytes).map_err(|e| e.to_string())
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = run_cli(&args, &DiskHost);
    let _ = std::io::stdout().write_all(out.stdout.as_bytes());
    let _ = std::io::stderr().write_all(out.stderr.as_bytes());
    std::process::exit(out.exit as i32);
}
