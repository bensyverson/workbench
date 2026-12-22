#![doc = include_str!("../README.md")]

mod bench;
mod bench_at;
mod bench_build;
mod bench_engines;
mod bench_fix;
mod bench_format;
mod bench_play;
mod bench_stages;
#[cfg(feature = "trace")]
mod bench_trace;
mod book_check;
pub use book_check::{BookFiles, World as BookWorld, book_dir, read_book, with_book_world};
mod bundle;
pub mod debugger;
#[cfg(feature = "gpu")]
mod gpu;
#[cfg(feature = "gpu")]
mod gpu_args;
mod gpu_check;
#[cfg(feature = "gpu")]
mod gpu_cost;
#[cfg(feature = "gpu")]
mod gpu_pixel;
#[cfg(feature = "gpu")]
mod gpu_reference;
mod help;
mod help_codes;
mod help_package;
mod help_pages;
mod lowering_check;
mod package_add;
mod package_hash;
mod package_notices;
mod packages;
mod play_args;
mod play_print;
mod preview;
mod preview_args;
mod preview_view;
mod record_files;
mod target_check;
mod view_call;
mod wb_args;
mod wb_check;
mod wb_file;
mod wb_play;
mod wb_play_rows;
mod wb_show;
mod wb_views;

pub use bundle::{Gathered, PackageFile, check_gathered, gather};
pub use gpu_check::gpu_findings;
pub use package_hash::{hashed_manifest, hashed_manifest_all, hashed_manifest_all_missing_kept};
pub use packages::{Package, PackageProblem, PackageReport, load_package};
pub use preview_view::view_rows;
pub use target_check::profile_report;
pub use wb_views::{RenderCheck, part_findings, text_hash};

use bench_check::SourceProvider;

/// The house exit codes (`project/agents/cli-design.md`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exit {
    /// Success, or the asserted condition holds.
    Ok = 0,
    /// A clean negative: the check ran and the answer is no.
    No = 1,
    /// The invocation was malformed.
    Usage = 2,
    /// A budget ran out.
    Conflict = 3,
    /// The file could not be loaded.
    Target = 4,
    /// Missing or wrong setup.
    Env = 5,
}

/// What a command answers: text for stdout and stderr, and an exit code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Output {
    pub stdout: String,
    pub stderr: String,
    pub exit: Exit,
}

impl Output {
    pub(crate) fn ok(stdout: impl Into<String>) -> Output {
        Output {
            stdout: stdout.into(),
            stderr: String::new(),
            exit: Exit::Ok,
        }
    }
    pub(crate) fn fail(exit: Exit, stderr: impl Into<String>) -> Output {
        Output {
            stdout: String::new(),
            stderr: stderr.into(),
            exit,
        }
    }
    pub(crate) fn usage(stderr: impl Into<String>) -> Output {
        Output::fail(Exit::Usage, stderr)
    }
}

/// The page's wasm core as a host holds it: the bytes and the build they came from (`release`, `wasm-dev`, `custom`).
#[derive(Clone, Copy, Debug)]
pub struct CoreWasm<'a> {
    pub bytes: &'a [u8],
    pub build: &'a str,
}

/// What stands at a path, links not followed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathKind {
    Absent,
    EmptyDir,
    Dir,
    File,
    Link,
    /// A part of the path before its end is a file.
    UnderFile,
}

/// A link under a package folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    /// Relative to the folder, `/`-separated.
    pub path: String,
    /// Whether it leads to a folder. A broken or looping link does not.
    pub folder: bool,
}

/// Where a command's files come from. The one place a disk is touched is whatever implements
/// this (the `wb` binary's disk host, an in-memory host in tests).
pub trait Host: SourceProvider {
    /// The text of the file the user named.
    fn read_entry(&self, path: &str) -> Result<String, String>;
    /// The bytes of a binary file (the core's wasm, for `wb bundle`).
    fn read_bytes(&self, path: &str) -> Result<Vec<u8>, String>;
    /// Every file under a folder, by `/`-separated path relative to it (links not followed), for the
    /// verbs that work on a package folder. A host with no folders says so.
    fn read_folder(&self, _dir: &str) -> Result<wb_package::Files, String> {
        Err("this host holds no folders".to_string())
    }
    /// The folder `use <name>` finds from the entry file `read_entry` last read (`packages/<name>/` in its folder or
    /// the first folder above it that has one), for the verbs that carry packages along (`wb bundle`). A host that
    /// searches no folders says none.
    fn package_dir(&self, _name: &str) -> Option<String> {
        None
    }
    /// Whether `read_folder` answers for the folders beside an entry file (a disk does): a workbench with no `book/`
    /// folder then lacks a Quick Start, where a host with no folders says nothing about one.
    fn lists_folders(&self) -> bool {
        false
    }
    /// Writes a file; the only verbs that call it are the ones that say they write.
    fn write_file(&self, path: &str, bytes: &[u8]) -> Result<(), String>;
    /// What stands at `path`, for the verbs that must not write over anything.
    fn path_kind(&self, _path: &str) -> Result<PathKind, String> {
        Err("this host holds no folders".to_string())
    }
    /// `path` made absolute, its links followed as far as it exists.
    fn real_path(&self, _path: &str) -> Result<String, String> {
        Err("this host holds no folders".to_string())
    }
    /// Writes a new file and the folders it needs; fails if anything is there already.
    fn create_new(&self, _path: &str, _bytes: &[u8]) -> Result<(), String> {
        Err("this host holds no folders".to_string())
    }
    /// Makes one folder, its parent being there; fails if anything is there already.
    fn create_dir(&self, _path: &str) -> Result<(), String> {
        Err("this host holds no folders".to_string())
    }
    /// Moves a file or folder to a path where nothing is, or a folder onto an empty one.
    fn rename(&self, _from: &str, _to: &str) -> Result<(), String> {
        Err("this host holds no folders".to_string())
    }
    /// Removes a folder, only if it is empty.
    fn remove_dir(&self, _path: &str) -> Result<(), String> {
        Err("this host holds no folders".to_string())
    }
    /// Removes a file, or a folder with all it holds: for what a command made itself and must take back.
    fn remove_tree(&self, _path: &str) -> Result<(), String> {
        Err("this host holds no folders".to_string())
    }
    /// The links under a folder, by path relative to it, dotfiles aside: what `read_folder` does not read.
    fn links_in(&self, _dir: &str) -> Vec<Link> {
        Vec::new()
    }
    /// The home folder, whose path and name no package or report may carry.
    fn home_dir(&self) -> Option<String> {
        None
    }
    /// The page's wasm core, when this host carries one (the `wb` binary embeds it, so `wb bundle` needs no `--wasm`).
    fn embedded_core(&self) -> Option<CoreWasm<'_>> {
        None
    }
    /// The host's compiled-code engine, when it can instantiate wasm (the page's core and the wasm
    /// runner do; a native host says none and `--engine wasm` answers so).
    fn compiler(&self) -> Option<&std::cell::RefCell<bench_wasm::engine::Compiler>> {
        None
    }
    /// The host's C engine (`--engine c`): the hooks built by a C compiler and run as a child process. The error
    /// says why there is none: no compiler found (and how to get one), or a host that runs no processes.
    fn c_engine(&self) -> Result<&dyn bench_lir::session::Backend, String> {
        Err("this host cannot run a child process; use the `wb` binary".to_string())
    }
}

/// The C engine's backend when `engine` asks for it, or the answer to give when the host has none.
pub(crate) fn c_backend(
    host: &dyn Host,
    engine: wb_run::EngineKind,
) -> Result<Option<&dyn bench_lir::session::Backend>, Output> {
    if engine != wb_run::EngineKind::C {
        return Ok(None);
    }
    host.c_engine()
        .map(Some)
        .map_err(|why| Output::fail(Exit::Env, format!("`--engine c`: {why}\n")))
}

/// Runs `wb <args>`: the whole command line after the program name.
pub fn run_cli(args: &[String], host: &dyn Host) -> Output {
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    match a.as_slice() {
        [] | ["--help" | "-h"] => Output::ok(help::PRIMER),
        ["--version" | "-V" | "version"] => Output::ok(help::version(host.embedded_core())),
        ["help", rest @ ..] => help_pages::run(rest, host),
        ["bench"] | ["bench", "help" | "--help" | "-h"] => Output::ok(help::BENCH_PRIMER),
        ["bench", "check", rest @ ..] => bench::check_verb(rest, host),
        ["bench", "build", rest @ ..] => bench_build::build_verb(rest, host),
        ["bench", "run", rest @ ..] => bench::run_verb(rest, host),
        #[cfg(feature = "trace")]
        ["bench", "trace", rest @ ..] => bench_trace::trace_verb(rest, host),
        #[cfg(not(feature = "trace"))]
        ["bench", "trace", ..] => Output::usage(
            "`wb bench trace` is not in this build: the page's core leaves it out to stay small. Run the `wb` binary (`cargo run -p wb-cli -- bench trace ...`).\n".to_owned(),
        ),
        ["bench", "ir", rest @ ..] => bench_stages::run(rest, host, bench_stages::Stage::Ir),
        ["bench", "lir", rest @ ..] => bench_stages::run(rest, host, bench_stages::Stage::Lir),
        ["bench", "play", rest @ ..] => bench_play::play_verb(rest, host),
        ["bench", "format", rest @ ..] => bench_format::run(rest, host),
        ["bench", "fix", rest @ ..] => bench_fix::fix_verb(rest, host),
        ["bench", "at", rest @ ..] => bench_at::at_verb(rest, host),
        ["check", rest @ ..] => wb_check::check_verb(rest, host),
        ["play", rest @ ..] => wb_play::play_verb(rest, host),
        ["show", rest @ ..] => wb_show::show_verb(rest, host),
        ["preview", rest @ ..] => preview::preview_verb(rest, host),
        #[cfg(feature = "gpu")]
        ["gpu", rest @ ..] => gpu::gpu_verb(rest, host),
        #[cfg(not(feature = "gpu"))]
        ["gpu", ..] => Output::usage(
            "`wb gpu` is not in this build: the page's core leaves it out to stay small. Run the `wb` binary (`cargo run -p wb-cli -- gpu ...`).\n"
                .to_owned(),
        ),
        ["bundle", rest @ ..] => bundle::run(rest, host),
        ["run", "--help" | "-h"] => Output::ok(help::WB_RUN_HELP),
        // `wb run` opens the page's cores (wb-core), which depends on this crate: the `wb` binary runs it.
        ["run", ..] => Output::usage(
            "`wb run` is not in this build: it needs the page's core. Run the `wb` binary (`cargo run -p wb-cli -- run ...`).\n"
                .to_owned(),
        ),
        ["export"] | ["export", "help" | "--help" | "-h"] | ["export", "c", "--help" | "-h"] => {
            Output::ok(help::EXPORT_HELP)
        }
        // `wb export` links the C export, which the page's core must not reach: the `wb` binary runs it.
        ["export", ..] => Output::usage(
            "`wb export` is not in this build: it needs the C export. Run the `wb` binary (`cargo run -p wb-cli -- export ...`).\n"
                .to_owned(),
        ),
        ["package"] | ["package", "help" | "--help" | "-h"] => Output::ok(help::package_primer()),
        ["package", "hash", rest @ ..] => package_hash::run(rest, host),
        ["package", "add", rest @ ..] => package_add::add(rest, host),
        ["package", "mine", rest @ ..] => package_add::mine(rest, host),
        ["package", "notices", rest @ ..] => package_notices::run(rest, host),
        ["package", other, ..] => Output::usage(format!(
            "`wb package {other}` is not a verb.{} Run `wb package` to list them.\n",
            help::near(other, &["add", "hash", "mine", "notices"]).map_or(String::new(), |n| format!(" Did you mean `wb package {n}`?"))
        )),
        ["bench", other, ..] => Output::usage(format!(
            "`wb bench {other}` is not a verb.{} Run `wb bench` to list them.\n",
            help::near(other, &["check", "build", "run", "ir", "lir", "play", "format", "fix", "trace", "at"])
                .map_or(String::new(), |n| format!(" Did you mean `wb bench {n}`?"))
        )),
        [other, ..] => Output::usage(format!(
            "`wb {other}` is not a command.{} Run `wb` to list them.\n",
            help::near(
                other,
                &["check", "play", "show", "preview", "gpu", "bench", "bundle", "run", "export", "package"]
            )
            .map_or(String::new(), |n| format!(" Did you mean `wb {n}`?"))
        )),
    }
}

/// `arg` as one word of a shell command: itself when nothing in it means anything to a shell, else single-quoted.
pub(crate) fn shell_word(arg: &str) -> String {
    let plain = |c: char| c.is_alphanumeric() || "_./-+=:,@%".contains(c);
    if !arg.is_empty() && arg.chars().all(plain) {
        arg.to_string()
    } else {
        format!("'{}'", arg.replace('\'', "'\\''"))
    }
}

#[cfg(test)]
mod debugger_tests;

#[cfg(test)]
mod play_edges_tests;

#[cfg(test)]
mod play_first_tests;
