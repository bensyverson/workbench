//! `wb export c`: a Program or a composed workbench as a folder of C. The library (`bench_export::export`, and
//! `bench_export::esp32` for the chip) decides what the folder holds; this file reads the file, finds the target,
//! runs the platform's profile check, writes the folder atomically and builds it on request.
//! It is in `wb` and not in `wb-commands` because the page's core, which links `wb-commands`, is built for wasm and
//! must not reach the C export.

use crate::DiskHost;
use bench_c::Budgets;
use bench_child::CEngine;
use bench_eval::{Budget, Program};
use bench_export::esp32::{PROFILE, export_esp32};
use bench_export::export::{FLAGS, Folder, Target, export_c};
use bench_export::macos::{PLATFORM as MACOS, export_macos};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use wb_commands::{Exit, run_cli};

const USAGE: &str = "usage: wb export c <file.bench> [--program <name> | --workbench <name>] [--out <dir>] [--budgets keep|strip] [--platform cli|esp32-c3|macos] [--build]. See `wb export c --help`.\n";

/// What the folder is built for, named by its profile (`cli`: the command-line host of this machine).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Platform {
    Cli,
    Esp32C3,
    Macos,
}

struct Args<'a> {
    file: &'a str,
    program: Option<&'a str>,
    workbench: Option<&'a str>,
    out: Option<&'a str>,
    budgets: Budgets,
    build: bool,
    platform: Platform,
}

fn parse(args: &[String]) -> Result<Args<'_>, String> {
    let mut a = Args {
        file: "",
        program: None,
        workbench: None,
        out: None,
        budgets: Budgets::Keep,
        build: false,
        platform: Platform::Cli,
    };
    let mut file = None;
    let mut it = args.iter().map(String::as_str);
    while let Some(w) = it.next() {
        let mut value = |flag: &str, what: &str| it.next().ok_or_else(|| format!("`{flag}` needs {what}. {USAGE}"));
        match w {
            "--build" => a.build = true,
            "--program" => a.program = Some(value(w, "a Program name")?),
            "--workbench" => a.workbench = Some(value(w, "a workbench name")?),
            "--out" => a.out = Some(value(w, "a folder")?),
            "--budgets" => {
                a.budgets = match value(w, "`keep` or `strip`")? {
                    "keep" => Budgets::Keep,
                    "strip" => Budgets::Strip,
                    other => return Err(format!("`--budgets {other}` is not `keep` or `strip`. {USAGE}")),
                }
            }
            "--platform" => {
                a.platform = match value(w, "`cli`, `esp32-c3` or `macos`")? {
                    "cli" => Platform::Cli,
                    PROFILE => Platform::Esp32C3,
                    MACOS => Platform::Macos,
                    other => {
                        return Err(format!(
                            "`--platform {other}` is not a platform of this export: `cli`, `esp32-c3` and `macos` exist. {USAGE}"
                        ));
                    }
                }
            }
            f if f.starts_with("--") => return Err(format!("`{f}` is not a flag of `wb export c`. {USAGE}")),
            f if file.is_none() => file = Some(f),
            f => return Err(format!("`wb export c` takes one file; `{f}` is a second. {USAGE}")),
        }
    }
    if a.program.is_some() && a.workbench.is_some() {
        return Err(format!(
            "`--program` and `--workbench` name one target each: give one. {USAGE}"
        ));
    }
    if a.platform == Platform::Esp32C3 {
        if a.workbench.is_some() {
            return Err(format!(
                "`--platform esp32-c3` exports one Program, not a workbench: name it with `--program`. {USAGE}"
            ));
        }
        if a.build {
            return Err(format!(
                "`--build` compiles with this machine's C compiler; an esp32-c3 folder builds and runs with its own `./run.sh`. {USAGE}"
            ));
        }
    }
    if a.platform == Platform::Macos {
        if a.workbench.is_some() {
            return Err(format!(
                "`--platform macos` exports one Program, not a workbench: name it with `--program`. {USAGE}"
            ));
        }
        if a.build {
            return Err(format!(
                "`--build` compiles each source to an object with the C compiler `wb run --engine c` finds; a macos folder builds with its own printed line (it has an Objective-C file and frameworks). {USAGE}"
            ));
        }
    }
    a.file = file.ok_or_else(|| format!("`wb export c` needs a file. {USAGE}"))?;
    Ok(a)
}

fn say(out: &str, err: &str) {
    let _ = std::io::stdout().write_all(out.as_bytes());
    let _ = std::io::stderr().write_all(err.as_bytes());
}

fn refuse(code: Exit, why: String) -> i32 {
    say("", &why);
    code as i32
}

/// What the target is, once the source is built.
enum Chosen {
    Program(String),
    Workbench(String),
}

/// The target `--program`, `--workbench` or the file's only Program (or only workbench) names.
fn choose(a: &Args<'_>, ck: &bench_check::Checked, built: &Program<'_>) -> Result<Chosen, String> {
    let workbenches = wb_workbench::workbenches(ck, built);
    let programs: Vec<String> = built
        .programs()
        .into_iter()
        .filter(|p| !workbenches.contains(p) && wb_run::language_of(ck, built, p).is_some())
        .collect();
    let list = |names: &[String]| {
        if names.is_empty() {
            "none".to_string()
        } else {
            names.iter().map(|n| format!("`{n}`")).collect::<Vec<_>>().join(", ")
        }
    };
    if let Some(p) = a.program {
        return if programs.iter().any(|n| n == p) {
            Ok(Chosen::Program(p.to_string()))
        } else {
            Err(format!(
                "`{p}` is no Program of `{}`. Its Programs: {}.\n",
                a.file,
                list(&programs)
            ))
        };
    }
    if let Some(w) = a.workbench {
        return if workbenches.iter().any(|n| n == w) {
            Ok(Chosen::Workbench(w.to_string()))
        } else {
            Err(format!(
                "`{w}` is no workbench of `{}`. Its workbenches: {}.\n",
                a.file,
                list(&workbenches)
            ))
        };
    }
    match (programs.as_slice(), workbenches.as_slice()) {
        ([p], []) => Ok(Chosen::Program(p.clone())),
        ([], [w]) => Ok(Chosen::Workbench(w.clone())),
        ([], []) => Err(format!("`{}` has no Program and no workbench to export.\n", a.file)),
        _ => Err(format!(
            "`{}` has more than one target. Its Programs: {}; its workbenches: {}. Name one with `--program <name>` or `--workbench <name>`.\n",
            a.file,
            list(&programs),
            list(&workbenches)
        )),
    }
}

/// The ESP32 export: the Program held to the `esp32-c3` profile first, then the project written.
fn run_esp32(
    a: &Args<'_>,
    ck: &bench_check::Checked,
    built: &mut Program<'_>,
    chosen: &Chosen,
    host: &DiskHost,
    text: &str,
) -> i32 {
    let Chosen::Program(program) = chosen else {
        return refuse(
            Exit::Usage,
            format!("`--platform esp32-c3` exports one Program, not a workbench: name it with `--program`. {USAGE}"),
        );
    };
    let Some((rows, errors)) = wb_commands::profile_report(ck, host, text, program, PROFILE) else {
        return refuse(Exit::Env, format!("there is no profile `{PROFILE}`\n"));
    };
    if errors {
        say(
            &rows,
            &format!(
                "`{program}` cannot run on the {PROFILE}: the profile check refuses it (`wb bench check {} --target {PROFILE}`).\n",
                a.file
            ),
        );
        return Exit::No as i32;
    }
    say(&rows, "");
    let folder = match export_esp32(ck, built, program, a.budgets) {
        Ok(f) => f,
        Err(e) => return refuse(Exit::No, format!("{e}\n")),
    };
    let dir: PathBuf = a
        .out
        .map_or_else(|| PathBuf::from(format!("{program}-{PROFILE}")), PathBuf::from);
    if let Err(why) = write_folder(&folder, &dir) {
        return refuse(Exit::Env, why);
    }
    say(
        &format!(
            "wrote {} files to {}\n{}write {}/main/main.c to give the Program's inputs (the folder builds without it), then, from inside {}:\n  {}\n",
            folder.files.len(),
            dir.display(),
            notes(&folder),
            dir.display(),
            dir.display(),
            folder.cc
        ),
        "",
    );
    0
}

/// The macOS export: one Program, written as a folder that builds into a window app (no profile check: the Mac has the
/// memory and the compiler).
fn run_macos(a: &Args<'_>, ck: &bench_check::Checked, built: &mut Program<'_>, chosen: &Chosen) -> i32 {
    let Chosen::Program(program) = chosen else {
        return refuse(
            Exit::Usage,
            format!("`--platform macos` exports one Program, not a workbench: name it with `--program`. {USAGE}"),
        );
    };
    let folder = match export_macos(ck, built, program, a.budgets) {
        Ok(f) => f,
        Err(e) => return refuse(Exit::No, format!("{e}\n")),
    };
    let dir: PathBuf = a
        .out
        .map_or_else(|| PathBuf::from(format!("{program}-{MACOS}")), PathBuf::from);
    if let Err(why) = write_folder(&folder, &dir) {
        return refuse(Exit::Env, why);
    }
    say(
        &format!(
            "wrote {} files to {}\n{}write {}/main.c to draw the Program's state and give its input (the folder builds without it), then, from inside {}:\n  {}\n",
            folder.files.len(),
            dir.display(),
            notes(&folder),
            dir.display(),
            dir.display(),
            folder.cc
        ),
        "",
    );
    0
}

/// Writes `bytes` to `path` through a new temp file beside it and a rename, so a crash leaves the old file or the whole
/// new one, and a link planted at the path is replaced, never written through.
fn write_file(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    if std::fs::symlink_metadata(path).is_ok_and(|m| m.is_dir()) {
        return Err(std::io::Error::other("it is a folder"));
    }
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut n = 0u32;
    let (temp, mut file) = loop {
        let temp = path.with_file_name(format!(".{name}.wb-tmp-{}-{n}", std::process::id()));
        match std::fs::File::create_new(&temp) {
            Ok(f) => break (temp, f),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => n += 1,
            Err(e) => return Err(e),
        }
    };
    let done = file.write_all(bytes).and_then(|()| std::fs::rename(&temp, path));
    if done.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    done
}

/// A script of the folder runs as it is.
fn make_executable(path: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    if path.extension().is_some_and(|e| e == "sh") {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))?;
    }
    Ok(())
}

/// The export's lines on what it left out, each on a line of its own.
fn notes(folder: &Folder) -> String {
    folder.notes.iter().map(|n| format!("{n}\n")).collect()
}

fn write_folder(folder: &Folder, dir: &Path) -> Result<(), String> {
    for (name, bytes) in &folder.files {
        let to = dir.join(name);
        write_file(&to, bytes)
            .and_then(|()| make_executable(&to))
            .map_err(|e| {
                format!(
                    "cannot write `{}`: {e}. Name a folder you can write with `--out`.\n",
                    to.display()
                )
            })?;
    }
    Ok(())
}

/// Compiles each source of the folder to an object in `<dir>/obj/` with the compiler `wb run --engine c` finds, after its
/// conformance check. A compiler's own warnings are shown; a failure is the exit code.
fn build(folder: &Folder, dir: &Path) -> i32 {
    let engine = match CEngine::discover() {
        Ok(e) => e,
        Err(why) => return refuse(Exit::Env, format!("`--build`: {why}\n")),
    };
    let command = engine.compiler();
    let mut words = command.split_whitespace();
    let Some(exe) = words.next() else {
        return refuse(Exit::Env, "`--build`: the compiler's command is empty.\n".to_owned());
    };
    let rest: Vec<&str> = words.collect();
    if let Err(e) = std::fs::create_dir_all(dir.join("obj")) {
        return refuse(Exit::Env, format!("cannot make `{}`: {e}\n", dir.join("obj").display()));
    }
    for source in &folder.sources {
        let object = format!("obj/{source}.o");
        let run = Command::new(exe)
            .args(&rest)
            .args(FLAGS)
            .args(["-c", source, "-o", &object])
            .current_dir(dir)
            .output();
        let run = match run {
            Ok(r) => r,
            Err(e) => return refuse(Exit::Env, format!("`{exe}` did not run: {e}\n")),
        };
        say("", &String::from_utf8_lossy(&run.stderr));
        if !run.status.success() {
            return refuse(
                Exit::No,
                format!("`{command}` cannot compile `{source}` (the export is wrong, not your file: report it).\n"),
            );
        }
    }
    say(
        &format!(
            "built {} objects in {} with `{command}`\n",
            folder.sources.len(),
            dir.join("obj").display()
        ),
        "",
    );
    0
}

/// `wb export c <file> ...`: the exit code.
pub fn run(args: &[String], host: &DiskHost) -> i32 {
    let [c, rest @ ..] = args else {
        return refuse(Exit::Usage, format!("`wb export` needs a language: `c`. {USAGE}"));
    };
    if c != "c" {
        return refuse(
            Exit::Usage,
            format!("`wb export {c}` is not an export: only `c` exists. {USAGE}"),
        );
    }
    let a = match parse(rest) {
        Ok(a) => a,
        Err(e) => return refuse(Exit::Usage, e),
    };
    let text = match wb_commands::Host::read_entry(host, a.file) {
        Ok(t) => t,
        Err(e) => {
            return refuse(
                Exit::Target,
                format!(
                    "cannot read `{}`: {e}. Check the path, then run `wb export c` again.\n",
                    a.file
                ),
            );
        }
    };
    let ck = bench_check::check(a.file, &text, host);
    // a file with a finding: the findings `wb bench build` prints, and its exit code
    let found = |ck_ok: bool| -> Option<i32> {
        if ck_ok {
            return None;
        }
        let o = run_cli(&["bench".to_owned(), "build".to_owned(), a.file.to_owned()], host);
        say(&o.stdout, &o.stderr);
        Some(if o.exit == Exit::Ok {
            Exit::No as i32
        } else {
            o.exit as i32
        })
    };
    if let Some(code) = found(ck.ok()) {
        return code;
    }
    let mut built = match Program::build(&ck, Budget::default()) {
        Ok(b) => b.program,
        Err(_) => return found(false).unwrap_or(Exit::No as i32),
    };
    let chosen = match choose(&a, &ck, &built) {
        Ok(c) => c,
        Err(why) => return refuse(Exit::Usage, why),
    };
    if a.platform == Platform::Esp32C3 {
        return run_esp32(&a, &ck, &mut built, &chosen, host, &text);
    }
    if a.platform == Platform::Macos {
        return run_macos(&a, &ck, &mut built, &chosen);
    }
    let composed;
    let (target, name) = match &chosen {
        Chosen::Program(p) => (Target::Program(p), p.as_str()),
        Chosen::Workbench(w) => {
            let c = wb_workbench::compose(&ck, &mut built, w);
            let mut why = String::new();
            for d in c
                .diagnostics
                .iter()
                .filter(|d| d.diagnostic.severity == wb_base::Severity::Error)
            {
                why.push_str(&format!("{} {}\n", d.diagnostic.code, d.diagnostic.message));
            }
            let Some(record) = c.record.filter(|_| why.is_empty()) else {
                say(
                    &why,
                    &format!(
                        "workbench `{w}` does not compose, so it is not exported. `wb check {}` shows why.\n",
                        a.file
                    ),
                );
                return Exit::No as i32;
            };
            composed = record;
            (Target::Workbench(&composed), w.as_str())
        }
    };
    let folder = match export_c(&ck, &mut built, target, a.budgets) {
        Ok(f) => f,
        Err(e) => return refuse(Exit::No, format!("{e}\n")),
    };
    let dir: PathBuf = a.out.map_or_else(|| PathBuf::from(format!("{name}-c")), PathBuf::from);
    if let Err(why) = write_folder(&folder, &dir) {
        return refuse(Exit::Env, why);
    }
    let mut said = format!("wrote {} files to {}\n", folder.files.len(), dir.display());
    said.push_str(&notes(&folder));
    if folder.pictures {
        said.push_str("pictures: the folder has the picture files (vendored Wuffs and stb_image_write)\n");
    }
    said.push_str(&format!(
        "build with a main.c beside them, from inside the folder:\n  {}\n",
        folder.cc
    ));
    say(&said, "");
    if a.build {
        return build(&folder, &dir);
    }
    0
}
