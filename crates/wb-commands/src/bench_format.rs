//! `wb bench format`.

use crate::help;
use crate::{Exit, Host, Output};
use bench_syntax::format::format;
use wb_base::OffsetMap;

pub(crate) fn run(args: &[&str], host: &dyn Host) -> Output {
    let (mut check, mut words) = (false, Vec::new());
    for a in args {
        match *a {
            "--help" | "-h" => return Output::ok(help::FORMAT_HELP),
            "--check" => check = true,
            f if f.starts_with("--") && f.len() > 2 => {
                return Output::usage(format!(
                    "`{f}` is not a flag of `wb bench format`. See `wb bench format --help`.\n"
                ));
            }
            w => words.push(w),
        }
    }
    let [file] = words.as_slice() else {
        return Output::usage("usage: wb bench format <file> [--check]. See `wb bench format --help`.\n");
    };
    let text = match host.read_entry(file) {
        Ok(t) => t,
        Err(e) => {
            return Output::fail(
                Exit::Target,
                format!("cannot read `{file}`: {e}. Check the path, then run `wb bench format <file>` again.\n"),
            );
        }
    };
    let formatted = match format(&text) {
        Ok(f) => f,
        Err(diagnostics) => return refused(file, &text, &diagnostics),
    };
    let changed = formatted != text;
    if check {
        return Output {
            stdout: String::new(),
            stderr: String::new(),
            exit: if changed { Exit::No } else { Exit::Ok },
        };
    }
    if !changed {
        return Output::ok(format!("unchanged {file}\n"));
    }
    match host.write_file(file, formatted.as_bytes()) {
        Ok(()) => Output::ok(format!("formatted {file}\n")),
        Err(e) => Output::fail(
            Exit::Target,
            format!(
                "cannot write `{file}`: {e}. Check that it is writable, then run `wb bench format {file}` again.\n"
            ),
        ),
    }
}

/// The parse diagnostics as `wb bench check` prints them, and exit 1; the file is not touched.
fn refused(file: &str, text: &str, diagnostics: &[wb_base::Diagnostic]) -> Output {
    let map = OffsetMap::new(text);
    let mut s = String::new();
    for d in diagnostics {
        let at = map
            .position(d.range.start)
            .map_or(format!("{file}:@{}", d.range.start), |p| {
                format!("{file}:{}:{}", p.line, p.column + 1)
            });
        s.push_str(&format!("{at} {} {}\n", d.code, d.message));
        if !d.tip.is_empty() {
            s.push_str(&format!("  tip: {}\n", d.tip));
        }
    }
    Output {
        stdout: s,
        stderr: format!(
            "`{file}` does not parse, so it is not formatted and was left as it was. Fix the findings above, then run `wb bench format {file}` again.\n"
        ),
        exit: Exit::No,
    }
}
