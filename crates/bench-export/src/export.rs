//! `wb export c`'s folder as data: [`export_c`] takes a checked, built source and a target (one Program, or a
//! composed workbench) and answers the files to write, the `cc` line that builds them and the README that says so.
//! The command (`wb-cli`) reads the file, picks the target and writes the folder; every decision about what the
//! folder holds is here ([the design](../../../project/2026-12-12-c-export-design.md), "The folder").
//!
//! The folder holds the Program's own files (`<name>.h`, `<name>.c`, and a part's pair for each part of a
//! workbench), the shared header `wb.h`, the CLI platform (`wb_cli.h`, `platform_cli.*`) with the JSON codec and the
//! hash it reads with (`json.*`, `hash.*`), bench-math when the unit calls it, and the picture files (with
//! `vendor/`) **only** when a Program asks for `Decode` or `Encode`. It has no `main.c`: the person writes it.

use crate::compose::compose;
use crate::header::Header;
use crate::platform;
use crate::session::{Session, session};
use bench_c::Budgets;
use bench_check::Checked;
use bench_eval::Program as EvalProgram;
use std::fmt::{self, Write};
use wb_run::composed::Composed;
use wb_run::{PortEffect, language_of};

/// What an export is of.
#[derive(Clone, Copy, Debug)]
pub enum Target<'a> {
    /// A Program, by its `let` name.
    Program(&'a str),
    /// A composed workbench (`wb_workbench::compose`'s record).
    Workbench(&'a Composed),
}

/// Why there is no folder, in words that name the cause.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExportError(pub String);

impl fmt::Display for ExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ExportError {}

/// The folder: each file by its path inside it (`/` separated), and the build.
#[derive(Clone, Debug)]
pub struct Folder {
    /// The Program's or workbench's name (the prefix of its files).
    pub name: String,
    /// Every file, README last.
    pub files: Vec<(String, Vec<u8>)>,
    /// The `.c` files of the build, in the order of the `cc` line, without the person's `main.c`.
    pub sources: Vec<String>,
    /// The line that builds them with a `main.c` beside them, run from inside the folder.
    pub cc: String,
    /// Whether the picture files are in it.
    pub pictures: bool,
    /// One line for each `to:` Control with no adjust function, saying why: the export's to print.
    pub notes: Vec<String>,
}

/// The flags of the build: `-ffp-contract=off` is required (a contracted multiply-add changes a float result, and the
/// hashes with it: bench-c's README).
pub const FLAGS: [&str; 3] = ["-std=c11", "-O1", "-ffp-contract=off"];

/// Files the folder holds under fixed names: a Program called one of these would overwrite one.
const FIXED: [&str; 13] = [
    "wb",
    "wb_cli",
    "hash",
    "json",
    "platform_cli",
    "platform_pictures",
    "platform_pictures_wuffs",
    "platform_pictures_stb",
    "bench_math",
    "vendor",
    "README",
    "main",
    "obj",
];

fn fail<T>(why: impl Into<String>) -> Result<T, ExportError> {
    Err(ExportError(why.into()))
}

/// `name` is a name of a file of the folder's own.
pub(crate) fn check_name(what: &str, name: &str) -> Result<(), ExportError> {
    if FIXED.contains(&name) {
        return fail(format!(
            "{what} `{name}` is the name of one of the export's own files (`{name}.c` or `{name}.h`): rename the `let`"
        ));
    }
    Ok(())
}

/// Whether a Program of the source asks for `Decode` or `Encode`, so needs the picture files.
fn asks_for_pictures(ck: &Checked, eval: &EvalProgram<'_>, program: &str) -> bool {
    language_of(ck, eval, program).is_some_and(|lang| {
        lang.ports
            .iter()
            .any(|p| matches!(p.effect, Some(PortEffect::Request(e)) if e.request == "Decode" || e.request == "Encode"))
    })
}

/// The export of `target` as a folder. `budgets` is what the build does with the step and cell budgets.
pub fn export_c(
    ck: &Checked,
    eval: &mut EvalProgram<'_>,
    target: Target<'_>,
    budgets: Budgets,
) -> Result<Folder, ExportError> {
    export_with_session(ck, eval, target, budgets).map(|(folder, _)| folder)
}

/// [`export_c`], and the Program's [`Session`] when the target is one (a platform that adds to the folder reads its
/// facts and header from it instead of building it twice).
pub(crate) fn export_with_session(
    ck: &Checked,
    eval: &mut EvalProgram<'_>,
    target: Target<'_>,
    budgets: Budgets,
) -> Result<(Folder, Option<Session>), ExportError> {
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    let mut sources: Vec<String> = Vec::new();
    let put = |files: &mut Vec<(String, Vec<u8>)>, name: &str, bytes: &[u8]| {
        files.push((name.to_string(), bytes.to_vec()));
    };
    let mut kept: Option<Session> = None;
    let mut notes: Vec<String> = Vec::new();
    let (name, math, programs): (String, bool, Vec<String>) = match target {
        Target::Program(program) => {
            check_name("the Program", program)?;
            let s = session(ck, eval, program, budgets)
                .map_err(|e| ExportError(format!("`{program}` cannot be exported: {e}")))?;
            put(&mut files, &format!("{program}.h"), s.header.text.as_bytes());
            put(&mut files, &format!("{program}.c"), s.c.as_bytes());
            sources.push(format!("{program}.c"));
            let math = !s.math.is_empty();
            notes = notes_of(&s.header);
            kept = Some(s);
            (program.to_string(), math, vec![program.to_string()])
        }
        Target::Workbench(composed) => {
            let w = &composed.workbench;
            check_name("the workbench", w)?;
            for p in &composed.parts {
                check_name(&format!("the part of workbench `{w}`:"), &p.name)?;
                if p.name == *w {
                    return fail(format!(
                        "the part `{w}` has the name of its workbench: its files would be one"
                    ));
                }
            }
            let c = compose(ck, eval, composed, budgets)
                .map_err(|e| ExportError(format!("workbench `{w}` cannot be exported: {e}")))?;
            put(&mut files, &format!("{w}.h"), c.header.as_bytes());
            put(&mut files, &format!("{w}.c"), c.c.as_bytes());
            sources.push(format!("{w}.c"));
            for p in &c.parts {
                put(&mut files, &format!("{}.h", p.name), p.header.as_bytes());
                put(&mut files, &format!("{}.c", p.name), p.c.as_bytes());
                sources.push(format!("{}.c", p.name));
            }
            let programs = c.parts.iter().map(|p| p.name.clone()).collect();
            (w.clone(), !c.math.is_empty(), programs)
        }
    };
    let pictures = programs.iter().any(|p| asks_for_pictures(ck, eval, p));

    put(&mut files, "wb.h", crate::header::WB_H.as_bytes());
    put(&mut files, "wb_cli.h", crate::header::WB_CLI_H.as_bytes());
    put(&mut files, "platform_cli.h", platform::CLI_H.as_bytes());
    put(&mut files, "platform_cli.c", platform::CLI_C.as_bytes());
    put(&mut files, "hash.h", crate::HASH_H.as_bytes());
    put(&mut files, "hash.c", crate::HASH_C.as_bytes());
    put(&mut files, "json.h", crate::json::JSON_H.as_bytes());
    put(&mut files, "json.c", crate::json::JSON_C.as_bytes());
    sources.extend(["hash.c", "json.c", "platform_cli.c"].map(String::from));
    if math {
        put(&mut files, "bench_math.h", bench_c::MATH_H.as_bytes());
        put(&mut files, "bench_math.c", bench_c::MATH_C.as_bytes());
        sources.push("bench_math.c".to_string());
    }
    if pictures {
        put(&mut files, "platform_pictures.h", platform::PICTURES_H.as_bytes());
        put(&mut files, "platform_pictures.c", platform::PICTURES_C.as_bytes());
        put(
            &mut files,
            "platform_pictures_wuffs.c",
            platform::PICTURES_WUFFS_C.as_bytes(),
        );
        put(
            &mut files,
            "platform_pictures_stb.c",
            platform::PICTURES_STB_C.as_bytes(),
        );
        for (path, bytes) in platform::VENDOR {
            put(&mut files, path, bytes);
        }
        sources.extend(
            [
                "platform_pictures.c",
                "platform_pictures_wuffs.c",
                "platform_pictures_stb.c",
            ]
            .map(String::from),
        );
    }

    let cc = cc_line(&name, &sources);
    let mut readme = readme(&name, &target, &files, &cc, pictures, budgets);
    readme.push_str(&not_adjustable_doc(&notes));
    put(&mut files, "README", readme.as_bytes());
    Ok((
        Folder {
            name,
            files,
            sources,
            cc,
            pictures,
            notes,
        },
        kept,
    ))
}

/// One line for each `to:` Control of the header's Program with no adjust function.
pub(crate) fn notes_of(header: &Header) -> Vec<String> {
    header
        .not_adjustable()
        .iter()
        .map(|(control, why)| format!("`{control}` is not live in the app: {why}"))
        .collect()
}

/// The README's part on them; empty when there are none.
pub(crate) fn not_adjustable_doc(notes: &[String]) -> String {
    let mut s = String::new();
    if !notes.is_empty() {
        s.push_str("\nNot adjustable (these `to:` Controls have no `_adjust_` function):\n\n");
        for line in notes {
            s.push_str(&format!("  {line}\n"));
        }
    }
    s
}

/// The one line that builds the folder with the person's `main.c` into `<name>`.
fn cc_line(name: &str, sources: &[String]) -> String {
    format!("cc {} -o {name} main.c {} -lm", FLAGS.join(" "), sources.join(" "))
}

fn readme(
    name: &str,
    target: &Target<'_>,
    files: &[(String, Vec<u8>)],
    cc: &str,
    pictures: bool,
    budgets: Budgets,
) -> String {
    let upper = name.to_ascii_uppercase();
    let what = match target {
        Target::Program(_) => format!("the Program `{name}`"),
        Target::Workbench(c) => format!(
            "the workbench `{name}` (parts: {})",
            c.parts
                .iter()
                .map(|p| format!("`{}`", p.name))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    };
    let mut s = String::new();
    let _ = writeln!(
        s,
        "This folder is {what} as C, written by `wb export c`. Edit nothing here: export again instead.\n"
    );
    s.push_str("You write one file, `main.c`, and the build below turns it and these files into a program.\n\n");
    let _ = writeln!(
        s,
        "  #include \"{name}.h\"        /* the Program's API: read it first */"
    );
    s.push_str("  #include \"wb_cli.h\"          /* a host for a command-line tool: files, the clock, a store file, saves */\n\n");
    let _ = writeln!(
        s,
        "Give `{name}_open` a buffer of at least {upper}_MEMORY_MIN bytes (a number in `{name}.h`, with what to add for the data you\nfeed it), the table `wb_cli_host(wb_cli_new(store_or_NULL, out_dir_or_NULL))` (or NULL to offer nothing), then step\nand read. `wb.h` has the status codes, the host table and the rule for how long a read stays valid.\n"
    );
    let _ = writeln!(
        s,
        "The `-o {name}` below names the built program after the Program (its `let`, or the one `--program` picked), not after any name in a request: change it to call the tool something else.\n"
    );
    s.push_str("Build (from inside this folder; no `-I` is needed):\n\n  ");
    s.push_str(cc);
    s.push_str("\n\n");
    s.push_str("`-ffp-contract=off` is required: a compiler that fuses a multiply and an add changes a float result, and with it the state's hash.\n");
    s.push_str(
        "`-O1` is as fast as `-O2` on this code and builds sooner. Compilers run: Apple clang 21 (arm64, and x86-64 under Rosetta), warning-free under `-Wall -Wextra -Werror`. A GNU gcc has not been run (`gcc` on macOS is Apple clang); other C11 compilers are untried.\n\n",
    );
    if matches!(budgets, Budgets::Strip) {
        s.push_str("Built with `--budgets strip`: the step and cell budgets are not counted, so a run goes on past where `wb run` would stop it with a `steps` or `cells` trap (traps for a bad index, a division by zero or memory stay).\n\n");
    }
    s.push_str("Files:\n\n");
    let note = |f: &str| -> &'static str {
        match f {
            "wb.h" => "the status codes, the host table, the options: shared by every export",
            "wb_cli.h" => "the CLI platform's functions",
            "platform_cli.c" | "platform_cli.h" => "the CLI platform",
            "hash.c" | "hash.h" => "the state hash (sha256) the record and the platform use",
            "json.c" | "json.h" => "the JSON codec the store and the record use",
            "bench_math.c" | "bench_math.h" => "sin, cos, pow and the rest, the same results as `wb`",
            "platform_pictures.c" | "platform_pictures.h" => {
                "the host's `decode` and `encode` slots: `host.decode = wbp_decode; host.encode = wbp_encode;`"
            }
            "platform_pictures_wuffs.c" => "PNG and JPEG decode (Wuffs, vendored)",
            "platform_pictures_stb.c" => "PNG and JPEG encode (stb_image_write, vendored)",
            "README" => "this file",
            _ if f.starts_with("vendor/LICENSE") => "the vendored code's license",
            _ if f.starts_with("vendor/") => "vendored code, never edited",
            _ if f.ends_with(".h") => "the API: types, functions, what each does",
            _ => "the generated code",
        }
    };
    for (f, _) in files {
        let _ = writeln!(s, "  {f:<28} {}", note(f));
    }
    let _ = writeln!(s, "  {:<28} yours", "main.c");
    if pictures {
        s.push_str("\nThe Program decodes or encodes pictures, so the picture files are here and the build line has them. The CLI host does not fill the `decode` and `encode` slots: copy `*wb_cli_host(cli)` into a `wb_host` of yours and set the two, as `platform_pictures.h` says.\n");
    } else {
        s.push_str("\nThe Program makes no picture request, so the picture files are not here.\n");
    }
    s
}
