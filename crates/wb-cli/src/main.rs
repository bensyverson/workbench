//! The `wb` binary: reads files from disk, hands the arguments to `wb-commands`, prints the answer.

use bench_check::{PackageNote, SourceProvider};
use bench_child::CEngine;
use bench_lir::session::Backend;
use bench_wasm::engine::Compiler;
use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::io::Write;
use std::path::Path;
use wb_commands::{CoreWasm, Host, Link, PathKind, run_cli};

mod book_run;
mod export;
mod live;
mod pictures;
mod run;

mod disk_packages;
use disk_packages::DiskPackages;

/// The disk behind a command: the only file I/O in the workspace's commands.
#[derive(Default)]
struct DiskHost {
    /// Data files already read. `data_file` lends bytes for as long as the host lives, so each is
    /// leaked once: the process runs one command and exits.
    disk: RefCell<HashMap<String, Option<&'static [u8]>>>,
    /// The `packages/<name>/` folders `use <name>` found.
    packages: DiskPackages,
    /// The compiled-code engine (`--engine wasm`): wasmi, made on first use so a command that never asks for it
    /// pays nothing.
    compiler: OnceCell<RefCell<Compiler>>,
    /// The C engine (`--engine c`), looked for on first use.
    c_engine: OnceCell<Result<CEngine, String>>,
}

impl DiskHost {
    /// A file of the disk, read once and leaked (one command per process).
    fn disk_bytes(&self, path: &str) -> Option<&'static [u8]> {
        *self.disk.borrow_mut().entry(path.to_string()).or_insert_with(|| {
            if !self.packages.holds(Path::new(path)) {
                return None;
            }
            std::fs::read(Path::new(path))
                .ok()
                .map(|b| &*Box::leak(b.into_boxed_slice()))
        })
    }
}

impl SourceProvider for DiskHost {
    fn file(&self, path: &str) -> Option<String> {
        std::fs::read_to_string(Path::new(path)).ok()
    }
    fn package(&self, _name: &str) -> Option<String> {
        None
    }
    fn package_paths(&self, name: &str) -> Option<Vec<String>> {
        self.packages.get(name).map(|p| p.modules.clone())
    }
    fn package_file(&self, name: &str, path: &str) -> Option<String> {
        self.packages.get(name)?.module(path)
    }
    fn package_notes(&self, name: &str) -> Vec<PackageNote> {
        self.packages.notes(name)
    }
    /// A package's data is the package's own file; the entry program's is the disk's, under the
    /// entry file's folder.
    fn data_file(&self, package: Option<&str>, path: &str) -> Option<&[u8]> {
        match package {
            Some(name) => self.packages.get(name)?.file(path),
            None => self.disk_bytes(path),
        }
    }
    /// The files in the pattern's folder with its extension: a package's own, or the disk's
    /// (`None` when the folder cannot be read).
    fn data_glob(&self, package: Option<&str>, pattern: &str) -> Option<Vec<String>> {
        if let Some(name) = package {
            let mut found: Vec<String> = self
                .packages
                .get(name)?
                .paths()
                .filter(|p| bench_check::glob_stem(pattern, p).is_some())
                .map(String::from)
                .collect();
            found.sort();
            return Some(found);
        }
        let dir = pattern.rfind('/').map_or("", |i| &pattern[..i]);
        let folder = Path::new(if dir.is_empty() { "." } else { dir });
        // A folder that is a link out of the package is not listed, nor are links to files outside.
        let mut found: Vec<String> = std::fs::read_dir(folder)
            .ok()
            .filter(|_| self.packages.holds(folder))
            .map(|rd| {
                rd.filter_map(|e| e.ok())
                    .filter(|e| e.path().is_file() && self.packages.holds(&e.path()))
                    .filter_map(|e| e.file_name().into_string().ok())
                    .map(|n| if dir.is_empty() { n } else { format!("{dir}/{n}") })
                    .collect()
            })?;
        found.retain(|p| bench_check::glob_stem(pattern, p).is_some());
        found.sort();
        Some(found)
    }
}

impl Host for DiskHost {
    fn read_entry(&self, path: &str) -> Result<String, String> {
        self.packages.set_entry(path);
        std::fs::read_to_string(Path::new(path)).map_err(|e| e.to_string())
    }
    fn package_dir(&self, name: &str) -> Option<String> {
        self.packages.dir_of(name).map(|d| {
            // Shown in findings: from the working folder when the package lies under it, as compilers print paths.
            let under = std::env::current_dir()
                .ok()
                .and_then(|cwd| d.strip_prefix(&cwd).ok().map(Path::to_path_buf))
                // the working folder is the package itself: `.`, not an empty name that makes `/<file>`
                .map(|p| if p.as_os_str().is_empty() { ".".into() } else { p });
            under.unwrap_or(d).display().to_string()
        })
    }
    fn read_folder(&self, dir: &str) -> Result<wb_package::Files, String> {
        let mut files = wb_package::Files::new();
        disk_packages::read_folder(Path::new(dir), "", &mut files).map_err(|(path, why)| format!("`{path}`: {why}"))?;
        Ok(files)
    }
    fn lists_folders(&self) -> bool {
        true
    }
    fn read_bytes(&self, path: &str) -> Result<Vec<u8>, String> {
        std::fs::read(Path::new(path)).map_err(|e| e.to_string())
    }
    fn write_file(&self, path: &str, bytes: &[u8]) -> Result<(), String> {
        write_atomically(Path::new(path), bytes).map_err(|e| e.to_string())
    }
    fn path_kind(&self, path: &str) -> Result<PathKind, String> {
        disk_packages::path_kind(Path::new(path))
    }
    fn real_path(&self, path: &str) -> Result<String, String> {
        let real = disk_packages::real_path(Path::new(path)).map_err(|e| e.to_string())?;
        real.into_os_string()
            .into_string()
            .map_err(|_| "the path is not UTF-8".to_string())
    }
    fn create_new(&self, path: &str, bytes: &[u8]) -> Result<(), String> {
        disk_packages::create_new(Path::new(path), bytes).map_err(|e| e.to_string())
    }
    fn create_dir(&self, path: &str) -> Result<(), String> {
        std::fs::create_dir(path).map_err(|e| e.to_string())
    }
    fn rename(&self, from: &str, to: &str) -> Result<(), String> {
        std::fs::rename(from, to).map_err(|e| e.to_string())
    }
    fn remove_dir(&self, path: &str) -> Result<(), String> {
        std::fs::remove_dir(path).map_err(|e| e.to_string())
    }
    fn remove_tree(&self, path: &str) -> Result<(), String> {
        disk_packages::remove_tree(Path::new(path)).map_err(|e| e.to_string())
    }
    fn links_in(&self, dir: &str) -> Vec<Link> {
        let mut links = Vec::new();
        disk_packages::links_in(Path::new(dir), "", &mut links);
        links
    }
    fn home_dir(&self) -> Option<String> {
        let home = std::env::var("HOME").ok().filter(|h| !h.is_empty())?;
        self.real_path(&home).ok()
    }
    fn embedded_core(&self) -> Option<CoreWasm<'_>> {
        embedded_core::EMBEDDED.map(|e| CoreWasm {
            bytes: e.bytes,
            build: e.build,
        })
    }
    fn compiler(&self) -> Option<&RefCell<Compiler>> {
        Some(self.compiler.get_or_init(|| RefCell::new(bench_wasmi::compiler())))
    }
    fn c_engine(&self) -> Result<&dyn Backend, String> {
        match self.c_engine.get_or_init(CEngine::discover) {
            Ok(e) => Ok(e),
            Err(why) => Err(why.clone()),
        }
    }
}

/// The wasm core `build.rs` found when this binary was built (`None` when the core was built after it).
mod embedded_core {
    /// A core and the build it came from.
    #[derive(Clone, Copy)]
    pub struct Embedded {
        pub build: &'static str,
        pub bytes: &'static [u8],
    }
    include!(concat!(env!("OUT_DIR"), "/embedded_core.rs"));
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

/// The stack the whole command runs on: the most a call reserves, and room for the host's frames on
/// top, so the interpreter runs its calls in place instead of making a thread for each (a long
/// `wb run` or `wb play` makes hundreds of thousands). Reserved, not touched.
const SESSION_STACK: usize = bench_eval::NATIVE_STACK_CAP + (64 << 20);

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // The command is made inside the thread, so nothing that is not `Send` crosses to it.
    bench_eval::run_on_stack(SESSION_STACK, move || command(args));
}

/// Runs `wb <args>` and exits the process with its status.
fn command(args: Vec<String>) {
    // `run` opens the page's cores (wb-core), which wb-commands cannot reach; its `--help` is wb-commands' page.
    if let [verb, rest @ ..] = args.as_slice()
        && verb == "run"
        && !rest.iter().any(|a| a == "--help" || a == "-h")
    {
        std::process::exit(run::run(rest, &DiskHost::default()));
    }
    // `export` links the C export, which the page's core must not reach; its `--help` is wb-commands' page.
    if let [verb, rest @ ..] = args.as_slice()
        && verb == "export"
        && !rest.iter().any(|a| a == "--help" || a == "-h")
        && !rest.is_empty()
    {
        std::process::exit(export::run(rest, &DiskHost::default()));
    }
    let out = run_cli(&args, &DiskHost::default());
    let _ = std::io::stdout().write_all(out.stdout.as_bytes());
    let _ = std::io::stderr().write_all(out.stderr.as_bytes());
    std::process::exit(out.exit as i32);
}
