//! `wb export c --platform macos`: a Program as a Mac app that opens a window, runs on a thread of its own at its
//! clock's pace, records, and can be driven without a screen ([the design](../../../project/2026-12-15-stage-6-native-macos-design.md)).
//! The folder is the CLI export's (the unit, the header, the CLI platform's files and blobs, the picture codecs) plus
//! the platform (`c/macos/`: the window in Objective-C, the run in C11), `wb_app.h` (the facts it needs of the
//! Program) and a README. It holds **no `main.c`**: the person writes one, to draw and to give input, and the folder
//! builds and opens a window without it.

mod controls;

use crate::export::{ExportError, Folder, Target, check_name, export_with_session};
use crate::header::port_label;
use crate::platform;
use crate::session::{Session, file_accept_entries, is_host};
use bench_c::Budgets;
use bench_check::Checked;
use bench_eval::Program as EvalProgram;
use std::fmt::Write;
use wb_run::{PortEffect, PortKind, language_of};

/// The name `--platform` takes.
pub const PLATFORM: &str = "macos";

const PLATFORM_M: &str = include_str!("../c/macos/platform_macos.m");
const PLATFORM_RUN_C: &str = include_str!("../c/macos/platform_macos_run.c");
const PLATFORM_H: &str = include_str!("../c/macos/platform_macos.h");
const SEAM_H: &str = include_str!("../c/macos/wb_macos.h");
const CONTROLS_C: &str = include_str!("../c/macos/platform_macos_controls.c");
const CONTROLS_H: &str = include_str!("../c/macos/platform_macos_controls.h");
const PANEL_M: &str = include_str!("../c/macos/platform_macos_panel.m");

/// What the folder's own file names are, beyond the CLI export's: a Program called one would overwrite it.
const OWN: [&str; 6] = [
    "wb_app",
    "wb_macos",
    "platform_macos",
    "platform_macos_run",
    "platform_macos_controls",
    "platform_macos_panel",
];

/// Cocoa and QuartzCore are system frameworks: nothing is downloaded or vendored. UniformTypeIdentifiers types the
/// open panel's filter.
const FRAMEWORKS: [&str; 3] = ["Cocoa", "QuartzCore", "UniformTypeIdentifiers"];

/// The build's flags: the CLI export's, and ARC for the Objective-C file.
const FLAGS: [&str; 4] = ["-std=c11", "-O1", "-ffp-contract=off", "-fobjc-arc"];

/// A `File` input the Program takes: what the platform's Open menu, drop and `--open` give it.
struct FilePort {
    port: String,
    label: String,
    accept: Vec<String>,
    give: String,
}

/// The export of the Program `program` for macOS. One Program, not a workbench.
pub fn export_macos(
    ck: &Checked,
    eval: &mut EvalProgram<'_>,
    program: &str,
    budgets: Budgets,
) -> Result<Folder, ExportError> {
    check_name("the Program", program)?;
    if OWN.contains(&program) {
        return Err(ExportError(format!(
            "the Program `{program}` is the name of one of the export's own files: rename the `let`"
        )));
    }
    let (mut folder, session) = export_with_session(ck, eval, Target::Program(program), budgets)?;
    let session = session.ok_or_else(|| ExportError(format!("`{program}` has no session")))?;
    let files = file_ports(ck, eval, program, &session)?;
    let facts = facts_header(program, &session, &files, folder.pictures);
    put(&mut folder, "wb_app.h", facts.as_bytes());
    put(&mut folder, "wb_macos.h", SEAM_H.as_bytes());
    put(&mut folder, "platform_macos.h", PLATFORM_H.as_bytes());
    put(&mut folder, "platform_macos_run.c", PLATFORM_RUN_C.as_bytes());
    put(&mut folder, "platform_macos.m", PLATFORM_M.as_bytes());
    put(&mut folder, "platform_macos_controls.h", CONTROLS_H.as_bytes());
    put(&mut folder, "platform_macos_controls.c", CONTROLS_C.as_bytes());
    put(&mut folder, "platform_macos_panel.m", PANEL_M.as_bytes());
    let panel = controls::panel(ck, eval, program, &session, &files);
    let adjusting = Adjusting {
        any: session.header.adjustable().next().is_some(),
        has_step: language_of(ck, eval, program).is_some_and(|l| l.step.is_some()),
    };
    let controls_file = format!("controls_{program}.c");
    put(&mut folder, &controls_file, panel.source.as_bytes());
    if !folder.pictures {
        // --shot writes a PNG: the encoder is the picture platform's, in the folder whatever the Program asks for
        put(&mut folder, "platform_pictures.h", platform::PICTURES_H.as_bytes());
        put(
            &mut folder,
            "platform_pictures_stb.c",
            platform::PICTURES_STB_C.as_bytes(),
        );
        for (path, bytes) in platform::VENDOR {
            if path.contains("stb") || path.contains("LICENSE") {
                put(&mut folder, path, bytes);
            }
        }
    }
    folder.files.retain(|(n, _)| n != "README");
    folder.sources.retain(|s| s != "platform_pictures_stb.c");
    folder.sources.push("platform_pictures_stb.c".to_string());
    folder.sources.extend(
        [
            "platform_macos_run.c",
            "platform_macos_controls.c",
            controls_file.as_str(),
            "platform_macos.m",
            "platform_macos_panel.m",
        ]
        .map(String::from),
    );
    folder.cc = cc_line(program, &folder.sources);
    let mut readme = readme(program, &session, &files, &folder, &panel, adjusting)
        + &crate::export::not_adjustable_doc(&folder.notes);
    if !folder.notes.is_empty() {
        readme.push_str("\nWhat is not adjustable is fixed for good at the value the Program was exported with.\n");
    }
    folder.files.push(("README".to_string(), readme.into_bytes()));
    Ok(folder)
}

/// Adds a file to the folder, replacing one of the same name.
fn put(folder: &mut Folder, name: &str, bytes: &[u8]) {
    folder.files.retain(|(n, _)| n != name);
    folder.files.push((name.to_string(), bytes.to_vec()));
}

/// The one line that builds the folder, with the person's `main.c` first when there is one, into `<name>`.
fn cc_line(name: &str, sources: &[String]) -> String {
    format!(
        "cc {} -o {name} main.c {} {} -lm",
        FLAGS.join(" "),
        sources.join(" "),
        FRAMEWORKS.map(|f| format!("-framework {f}")).join(" ")
    )
}

/// The Program's `File` inputs, each with the header's name for its give.
fn file_ports(
    ck: &Checked,
    eval: &mut EvalProgram<'_>,
    program: &str,
    s: &Session,
) -> Result<Vec<FilePort>, ExportError> {
    let Some(lang) = language_of(ck, eval, program) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for (i, port) in lang.ports.iter().enumerate() {
        let event = matches!(port.kind, PortKind::EventIn { .. } | PortKind::EventLast { .. })
            && !matches!(port.effect, Some(PortEffect::Outcome(_)));
        if !event || !is_host(ck, port.item, "File") {
            continue;
        }
        let give = format!("{program}_give_{}", port.name);
        if !s.header.protos.iter().any(|p| p.name == give) {
            return Err(ExportError(format!(
                "`{program}` cannot be exported for macOS: the File input `{}` has no give in the header",
                port.name
            )));
        }
        let label = port_label(ck, &lang, i, port)
            .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
            .map(|l| l.trim_end_matches('.').to_string())
            .filter(|l| !l.is_empty())
            .unwrap_or_else(|| port.name.clone());
        let accept = file_accept_entries(ck, eval, program, &port.name);
        out.push(FilePort {
            port: port.name.clone(),
            label,
            accept,
            give,
        });
    }
    Ok(out)
}

/// `text` as the body of a C string literal.
fn c_string(text: &str) -> String {
    let mut s = String::new();
    for c in text.chars() {
        match c {
            '"' => s.push_str("\\\""),
            '\\' => s.push_str("\\\\"),
            '\n' => s.push_str("\\n"),
            c if c.is_ascii() && !c.is_control() => s.push(c),
            c => {
                let mut b = [0u8; 4];
                for byte in c.encode_utf8(&mut b).bytes() {
                    let _ = write!(s, "\\{byte:03o}");
                }
            }
        }
    }
    s
}

fn facts_header(program: &str, s: &Session, files: &[FilePort], pictures: bool) -> String {
    let upper = program.to_ascii_uppercase();
    let f = &s.facts;
    let (tick, n, d) = f.tick.map_or((0, 1, 1000), |(n, d)| (1, n, d));
    let mut h = format!(
        "/* wb_app.h: what the platform and main.c need of the Program `{program}`. Generated by `wb export c`; do not
 * edit. */
#ifndef WB_APP_H
#define WB_APP_H

#include \"{program}.h\"
#include \"wb_cli.h\"

typedef {run} wb_app_run;

#define WB_APP_NAME \"{name}\"
#define WB_APP_MEMORY_MIN {upper}_MEMORY_MIN
#define WB_APP_TICK {tick} /* 1: a clock of period N/D seconds; 0: demand, stepped when something was given */
#define WB_APP_PERIOD_N {n}ull
#define WB_APP_PERIOD_D {d}ull
#define WB_APP_HAS_STEP {step}
#define WB_APP_HAS_TEXT {text}
#define WB_APP_WALL {wall}
#define WB_APP_PICTURES {pictures}
#define wb_app_open {program}_open
#define wb_app_step {program}_step
#define wb_app_text {program}_text
#define wb_app_close {program}_close
#define wb_app_trap {program}_trap

/* A File input of the Program: what the Open menu, a drop and --open give it. `accept` is the Control's list (a
 * `.` entry is a name's suffix, another a media type or `type/<any>`); none: any file. */
typedef struct wb_app_file {{
  const char *port;
  const char *label;
  const char *const *accept;
  int n_accept;
  wb_status (*give)(wb_app_run *run, const char *name, const char *media, const wb_Blob *blob);
}} wb_app_file;

",
        run = s.header.run_ty,
        name = c_string(program),
        step = u8::from(f.step),
        text = u8::from(f.text),
        wall = u8::from(f.wall),
        pictures = u8::from(pictures),
    );
    h.push_str("static inline int wb_app_file_count(void) { return ");
    let _ = writeln!(h, "{}; }}\n", files.len());
    h.push_str("static inline const wb_app_file *wb_app_file_at(int index) {\n");
    if files.is_empty() {
        h.push_str("  (void)index;\n  return NULL;\n}\n");
    } else {
        for (i, f) in files.iter().enumerate() {
            let list = f
                .accept
                .iter()
                .map(|a| format!("\"{}\"", c_string(a)))
                .collect::<Vec<_>>()
                .join(", ");
            let _ = writeln!(
                h,
                "  static const char *const accept{i}[] = {{{}}};",
                if list.is_empty() { "NULL".to_string() } else { list }
            );
        }
        h.push_str("  static const wb_app_file files[] = {\n");
        for (i, f) in files.iter().enumerate() {
            let _ = writeln!(
                h,
                "      {{\"{}\", \"{}\", accept{i}, {}, {}}},",
                c_string(&f.port),
                c_string(&f.label),
                f.accept.len(),
                f.give
            );
        }
        h.push_str(
            "  };\n  return index >= 0 && index < (int)(sizeof files / sizeof files[0]) ? &files[index] : NULL;\n}\n",
        );
    }
    h.push_str("\n#endif\n");
    h
}

/// What the README says of the `to:` Controls' clock.
#[derive(Clone, Copy)]
struct Adjusting {
    /// A target of the Program has an adjust function.
    any: bool,
    /// The Program has a `step` hook (else its only instants are an adjust's).
    has_step: bool,
}

fn readme(
    program: &str,
    s: &Session,
    files: &[FilePort],
    folder: &Folder,
    panel: &controls::Panel,
    adjusting: Adjusting,
) -> String {
    let mut r = String::new();
    let _ = writeln!(
        r,
        "This folder is the Program `{program}` as a Mac app, written by `wb export c --platform macos`. Edit nothing here
but the one file you write, `main.c`: export again instead (main.c is never written, and a second export leaves it alone).

## Build and run

From inside this folder, with Apple's command line tools (`clang`; nothing is downloaded or vendored):

  {cc}
  ./{program}

The folder builds and opens a window with no main.c: `cc` the same line without it. The window shows a picture (the
canvas, black until main.c draws) and, beside it, room for a panel of controls. `./{program} --help` says the flags.
`-ffp-contract=off` is required (a fused multiply-add changes a float result and the state's hash). The build is
warning-free under `-Wall -Wextra -Werror` with Apple clang 21.

## Write main.c

main.c includes `wb_macos.h` (which includes the Program's header) and defines the seams it wants, all optional:

  void wb_macos_setup(wb_macos_config *config);               /* the title, the canvas's size, how it scales */
  void wb_macos_draw(wb_app_run *run, wb_canvas *canvas);     /* fill the canvas from the state, after steps */
  wb_status wb_macos_key(wb_app_run *run, const wb_key *key); /* a key down or up, and the give it makes */
  wb_status wb_macos_pointer(wb_app_run *run, const wb_pointer *p); /* the pointer in canvas pixels */

`wb_app_run` is your Program's `{program}_run`: pass `run` to the header's functions as it is, with no cast. A seam
may call `{program}_adjust_*` and `{program}_builder`, and never `{program}_step`: the platform runs the instants.

`wb_macos.h` says what each is given and when. The platform calls every seam on the run's thread between steps:
main.c never sees a thread, and reads the state through the Program's header (`{program}.h`, whose comments are the
Program's own). `wb_canvas_resize` changes the canvas's size (a decoded photograph is not 256 pixels square).

A handle or pointer the header's accessors give (a list's items, a text) is valid only until the next call that runs the Program (a step, `text` or close): copy what
you keep. The canvas is raw RGBA with no font, line or fill helper: drawing a line, a label or the Program's `text` is
main.c's own job.
",
        cc = folder.cc
    );
    r.push_str("## The clock\n\n");
    if s.facts.step {
        match s.facts.tick {
            Some((n, d)) => {
                let _ = writeln!(
                    r,
                    "`{program}` has a clock of {n}/{d} s. The run steps every instant whose time has passed on the wall clock, at most 1/15 s
behind: when a step takes longer than its period the app runs slow and does not skip. The record's time is the clock's
grid, not the wall's, so it replays on any machine and any engine. A step that overruns its period is counted in
`--report`."
                );
            }
            None if !adjusting.has_step => {
                let _ = writeln!(
                    r,
                    "`{program}` is on a demand clock and has no step: an adjust makes an instant, in which `init` runs again on the
new values (`keep` and `persist` fields are carried). Nothing else makes one. Instants are a millisecond apart, the
first at 1/1000."
                );
            }
            None => {
                let _ = writeln!(
                    r,
                    "`{program}` is on a demand clock: it runs an instant when something was given (a key, the pointer, a file){} and
has nothing to do otherwise. Instants are a millisecond apart, the first at 1/1000.",
                    if adjusting.any {
                        " or adjusted (`init` then runs again on the new values)"
                    } else {
                        ""
                    }
                );
            }
        }
    } else {
        let _ = writeln!(
            r,
            "`{program}` has no step: its picture is drawn once, when the run opens."
        );
    }
    r.push_str(
        "\nA `--headless` run ends only by `--frames <n>`, after `n` instants (a demand clock's run ends sooner when nothing
is left to give it): without `--frames` it runs until a signal. A demand Program that has nothing to step ends after 0
steps under `--frames 1`; `--do 0:<control>=<value>` is the way to make its first instant (`--do 1:` is refused: the
run \"did not reach step 1\"), for example `--do 0:<a Control's name>=<a value in its range>`.\n\n",
    );
    if !files.is_empty() {
        r.push_str("## Files in\n\n");
        for f in files {
            let accept = if f.accept.is_empty() {
                "any file".to_string()
            } else {
                f.accept.join(", ")
            };
            let _ = writeln!(
                r,
                "  {label}: the input `{port}` ({accept}): the File menu, a file dropped on the window, or `--open <path>`.",
                label = f.label,
                port = f.port
            );
        }
        r.push('\n');
    }
    r.push_str("## The panel and the keys\n\n");
    if panel.shown.is_empty() {
        r.push_str("The Program's `ui` block declares no Control the panel draws, so the window has no panel.\n\n");
    } else {
        let _ = writeln!(
            r,
            "The panel beside the picture is drawn from the Program's own Controls ({}), each by its kind: a number a slider
and a value field (a whole-number range steps in whole numbers, `curve: .log` travels a log curve), a toggle a checkbox,
a choice a pop-up, a record a button (no field) or a small form with a button, buttons and triggers held buttons, a file
an Open button. Each Control's `///` title is its label. What a widget shows follows the run: an input's Control reads
its `shows:` in the state after every step, so a Reset moves the sliders back; a widget in a person's hand is left
alone. A Control with `keys:` is on the keyboard with the page's hold rules: a key down sends once, a repeat sends
nothing, a place held by several keys is one hold, every down has exactly one up, and a key held when the window loses
the keyboard is let up.
",
            panel.shown.join(", ")
        );
        if !panel.keys.is_empty() {
            r.push_str(
                "The keys the Controls bind, by `KeyboardEvent.code`. A bound key never reaches main.c's `wb_macos_key`; every
other key does.\n\n",
            );
            for k in &panel.keys {
                let _ = writeln!(r, "  {k}");
            }
            r.push('\n');
        }
    }
    if adjusting.any {
        let _ = writeln!(
            r,
            "A Control with `to:` adjusts a value of the Program's builder. Moving it calls `{program}_adjust_<control>`, which
changes `{program}_builder` at once and the run at the next instant (a clocked Program keeps its state and its next step
reads the value; a demand Program runs `init` again); the record logs it as a `target` entry. Its widget shows the value
in force, whoever moved it: the panel, a key or main.c. A number with a range is a slider; one with none is a number
field with a stepper. A value that may be `none` has an \"auto\" checkbox: checked, the Program picks (the widget shows
its pick when the Control has `shows:`).
"
        );
    }
    if adjusting.any {
        let _ = writeln!(
            r,
            "A whole record (`--record`) of a run with one adjust, on one line in the file (`<p>` is `{program}`):

  {{\"catchUp\":\"1/15\",\"format\":\"wb-run-record\",\"hashEvery\":\"checkpoints\",\"init\":\"<hash>\",\"pacing\":\"nominal\",
   \"rebuildInits\":[],\"hashes\":[{{\"T\":\"<instant>\",\"hash\":\"<hash>\",\"inputs\":[0]}}],
   \"log\":{{\"format\":\"wb-run-log\",\"inputs\":[{{\"T\":\"<instant>\",\"kind\":\"target\",\"name\":\"<field>\",\"value\":<value>}}],
   \"program\":\"<p>\",\"seed\":0}},\"stopped\":null,\"T\":\"<last instant>\"}}

`<instant>` is exact seconds (`\"1/1000\"`), `<field>` the place in the builder the Control's `to:` names, and `<value>`
`null` for auto.
"
        );
    }
    if !panel.undrawn.is_empty() {
        r.push_str("Adjustable, not drawn:\n\n");
        for o in &panel.undrawn {
            let _ = writeln!(r, "  {}: {}", o.name, o.why);
        }
        r.push('\n');
    }
    if !panel.omitted.is_empty() {
        r.push_str("Controls the panel does not draw:\n\n");
        for o in &panel.omitted {
            let _ = writeln!(r, "  {}: {}", o.name, o.why);
        }
        r.push('\n');
    }
    r.push_str(
        "## Flags, for a person and for an agent

  --headless          no window and no window server: the run, the record and --shot still work (a test in a session
                      with no login uses it; without it the app exits 3 and says there is no window server)
  --frames <n>        end after n steps (instants run): the run is closed, the record whole, the shot written, a timing
                      line printed (--headless on a demand clock, which steps only when given or adjusted: it ends when
                      nothing is left to give; a `--do` at step n or later is refused at startup, exit 2)
  --fast              with --frames: step as fast as the Program runs, not at its clock
  --record <path>     the run's record: `wb bench play <file>.bench --replay <path>` replays it on the tree, wasm and c
  --shot <path>       the last canvas as a PNG, when the run ends
  --report            print the timing line (steps, steps a second, slowest step, overruns) when the run ends
  --memory <bytes>    the run's buffer (64m, 2g): 1g by default, of which only the pages the run touches cost
  --seed <n>          the Program's Rng seed
  --saves <folder>    saves are written there with no save panel (without it: a save panel as a sheet; cancel is a
                      refusal the Program sees)
  --store <file>      the Program's kept values (persist fields), as `wb run --store` keeps them
  --open <path>       a file for the Program's File input, given once the run is open (a path alone does the same)
  --do <n>:<action>   an action of a Control, made after n steps have run (0: before the first), in the form
                      `--do <n>:<control>=<value>` (`none` puts an optional `to:` value on auto; points and vectors
                      are not spelled here: main.c calls their adjust): `brightness=40`, `gray=true`, `reset`, `save`,
                      `choose=3`, `command=step` (a record's fields in order, comma separated), a file Control `rom=<path>`,
                      `keys[5]=down`, `nudge.zoomIn=up` (hold or let go a place), `+KeyA` and `-KeyA` (a key down, up:
                      KeyboardEvent.code), `release` (a lost focus). Repeatable; no window is needed. The give is stamped
                      by the step that takes it, as any give is, so the record replays on every engine
  --do <n>:pointer=<down|move|up>,<x>,<y>[,<button>]
                      main.c's `wb_macos_pointer`, in canvas pixels, button 0 (left, the default), 1 or 2: a move
                      with a button down is a drag, and `release` lets the buttons up (prove paint code with --shot)
  --shown             print what the Controls show when the run ends: `<name>: shown brightness=40 gray=false ...`,
                      each value as the record writes it (a number plain, a member by name, a text as a JSON string,
                      auto as `none`)

Exit: 0 the run ended, 1 the Program trapped (kind, file, line, column and function are on stderr, the record is whole
and replays to the same trap), 2 a flag or the platform failed, 3 no window server, 128 + n a signal (SIGINT, SIGTERM:
the run ends as a quit does, the record whole and the shot written).

A trap in a window shows an alert and leaves the last picture on the canvas; with --frames the run ends there.

## Not here yet

Audio, Metal, signing and a `.app` bundle; a workbench (one Program per app); the `.vector`, `.color`, `.pick` and
`.points` widgets.

Files:

",
    );
    for (f, _) in &folder.files {
        let _ = writeln!(r, "  {f}");
    }
    r.push_str("  main.c (yours)\n");
    r
}
