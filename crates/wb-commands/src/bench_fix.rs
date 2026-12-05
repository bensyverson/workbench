//! `wb bench fix`: applies the checker's fix-its, through `bench_check::fix`, and writes the files.

use crate::bench::{findings_text, unreadable};
use crate::help;
use crate::{Exit, Host, Output};
use bench_check::{FixOptions, Fixed, SourceProvider, Stop, fix};
use wb_base::Applicability;

/// The host as the fixes leave it: a changed file reads as its fixed text even when (under
/// `--dry-run`) the disk still holds the old one, so what remains is placed by the text it is in.
struct AfterFixes<'a> {
    host: &'a dyn Host,
    fixed: &'a Fixed,
}

impl SourceProvider for AfterFixes<'_> {
    fn file(&self, path: &str) -> Option<String> {
        match self.fixed.files.iter().find(|f| f.path == path) {
            Some(f) => Some(f.after.clone()),
            None => self.host.file(path),
        }
    }
    fn package(&self, name: &str) -> Option<String> {
        self.host.package(name)
    }
    fn package_paths(&self, name: &str) -> Option<Vec<String>> {
        self.host.package_paths(name)
    }
    fn package_file(&self, name: &str, path: &str) -> Option<String> {
        self.host.package_file(name, path)
    }
    fn data_file(&self, package: Option<&str>, path: &str) -> Option<&[u8]> {
        self.host.data_file(package, path)
    }
    fn data_glob(&self, package: Option<&str>, pattern: &str) -> Option<Vec<String>> {
        self.host.data_glob(package, pattern)
    }
    fn package_notes(&self, name: &str) -> Vec<bench_check::PackageNote> {
        self.host.package_notes(name)
    }
}

impl Host for AfterFixes<'_> {
    fn read_entry(&self, path: &str) -> Result<String, String> {
        self.host.read_entry(path)
    }
    fn read_bytes(&self, path: &str) -> Result<Vec<u8>, String> {
        self.host.read_bytes(path)
    }
    fn write_file(&self, path: &str, bytes: &[u8]) -> Result<(), String> {
        self.host.write_file(path, bytes)
    }
}

struct Args<'a> {
    file: &'a str,
    suggested: bool,
    dry_run: bool,
}

fn parse_args<'a>(args: &[&'a str]) -> Result<Option<Args<'a>>, Output> {
    let (mut words, mut suggested, mut dry_run) = (Vec::new(), false, false);
    for &a in args {
        match a {
            "--help" | "-h" => return Ok(None),
            "--suggested" => suggested = true,
            "--dry-run" => dry_run = true,
            f if f.starts_with("--") && f.len() > 2 => {
                return Err(Output::usage(format!(
                    "`{f}` is not a flag of `wb bench fix`. See `wb bench fix --help`.\n"
                )));
            }
            w => words.push(w),
        }
    }
    match words.as_slice() {
        [file] => Ok(Some(Args {
            file,
            suggested,
            dry_run,
        })),
        _ => Err(Output::usage(
            "usage: wb bench fix <file> [--suggested] [--dry-run]. See `wb bench fix --help`.\n",
        )),
    }
}

fn plural(n: usize, word: &str) -> String {
    format!("{n} {word}{}", if n == 1 { "" } else { "s" })
}

fn passes(n: usize) -> String {
    format!("{n} {}", if n == 1 { "pass" } else { "passes" })
}

/// A unified diff of one file: each run of changes with two lines of context is a hunk.
fn diff(path: &str, before: &str, after: &str) -> String {
    let (a, b): (Vec<&str>, Vec<&str>) = (before.lines().collect(), after.lines().collect());
    let start = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let tail = a[start..]
        .iter()
        .rev()
        .zip(b[start..].iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let (am, bm) = (&a[start..a.len() - tail], &b[start..b.len() - tail]);
    // Longest common subsequence of the changed middle, to find the lines that really differ.
    let mut lcs = vec![vec![0usize; bm.len() + 1]; am.len() + 1];
    for i in (0..am.len()).rev() {
        for j in (0..bm.len()).rev() {
            lcs[i][j] = if am[i] == bm[j] {
                lcs[i + 1][j + 1] + 1
            } else {
                lcs[i + 1][j].max(lcs[i][j + 1])
            };
        }
    }
    let mut rows: Vec<(char, &str)> = a[..start].iter().map(|l| (' ', *l)).collect();
    let (mut i, mut j) = (0, 0);
    while i < am.len() || j < bm.len() {
        if i < am.len() && j < bm.len() && am[i] == bm[j] {
            rows.push((' ', am[i]));
            i += 1;
            j += 1;
        } else if j < bm.len() && (i == am.len() || lcs[i][j + 1] > lcs[i + 1][j]) {
            rows.push(('+', bm[j]));
            j += 1;
        } else {
            rows.push(('-', am[i]));
            i += 1;
        }
    }
    rows.extend(a[a.len() - tail..].iter().map(|l| (' ', *l)));
    let mut out = format!("--- {path}\n+++ {path}\n");
    let keep: Vec<bool> = (0..rows.len())
        .map(|k| (k.saturating_sub(2)..(k + 3).min(rows.len())).any(|n| rows[n].0 != ' '))
        .collect();
    let (mut old, mut new) = (1, 1);
    let mut k = 0;
    while k < rows.len() {
        if !keep[k] {
            old += 1;
            new += 1;
            k += 1;
            continue;
        }
        let end = (k..rows.len()).find(|&n| !keep[n]).unwrap_or(rows.len());
        let old_n = rows[k..end].iter().filter(|r| r.0 != '+').count();
        let new_n = rows[k..end].iter().filter(|r| r.0 != '-').count();
        out.push_str(&format!("@@ -{old},{old_n} +{new},{new_n} @@\n"));
        for (marker, line) in &rows[k..end] {
            out.push_str(&format!("{marker}{line}\n"));
        }
        old += old_n;
        new += new_n;
        k = end;
    }
    out
}

fn report(f: &Fixed, args: &Args, host: &dyn Host, entry: &str) -> Output {
    let mut stdout = String::new();
    if args.dry_run {
        for file in &f.files {
            stdout.push_str(&diff(&file.path, &file.before, &file.after));
        }
    }
    for a in &f.applied {
        let how = match a.applicability {
            Applicability::Safe => "safe",
            Applicability::Suggested => "suggested",
        };
        stdout.push_str(&format!("{}:{} {} {how}\n", a.file, a.line, a.code));
    }
    let mut stderr = String::new();
    if f.applied.is_empty() && f.remaining.diagnostics.is_empty() {
        stdout.push_str(&format!("nothing to fix in {}\n", args.file));
    } else if !f.applied.is_empty() {
        let verb = if args.dry_run { "would fix" } else { "fixed" };
        stdout.push_str(&format!(
            "{verb} {} in {} ({}){}\n",
            plural(f.applied.len(), "finding"),
            plural(f.files.len(), "file"),
            passes(f.passes),
            if args.dry_run { "; nothing written" } else { "" }
        ));
    }
    if f.stop == Stop::PassLimit {
        stderr.push_str(&format!(
            "stopped after {}: fixes were still turning up, and what is left is below. Run `wb bench fix {}` again to go on.\n",
            passes(f.passes),
            args.file
        ));
    }
    if f.skipped_suggested > 0 {
        stderr.push_str(&format!(
            "{} not applied: suggested fixes are a likely intent, so check them, then add `--suggested`.\n",
            plural(f.skipped_suggested, "suggested fix")
        ));
    }
    if f.skipped_unwritable > 0 {
        stderr.push_str(&format!(
            "{} in a package not applied: a package is not a file.\n",
            plural(f.skipped_unwritable, "fix")
        ));
    }
    if !f.remaining.diagnostics.is_empty() {
        let text = f
            .files
            .iter()
            .find(|x| x.path == args.file)
            .map_or(entry, |x| x.after.as_str());
        let after = AfterFixes { host, fixed: f };
        stdout.push_str(&findings_text(&f.remaining, &after, text, args.file));
    }
    Output {
        stdout,
        stderr,
        exit: if f.remaining.ok() { Exit::Ok } else { Exit::No },
    }
}

pub(crate) fn fix_verb(args: &[&str], host: &dyn Host) -> Output {
    let args = match parse_args(args) {
        Ok(Some(a)) => a,
        Ok(None) => return Output::ok(help::FIX_HELP),
        Err(o) => return o,
    };
    let text = match host.read_entry(args.file) {
        Ok(t) => t,
        Err(e) => return unreadable(args.file, &e, "fix"),
    };
    let opts = FixOptions {
        up_to: if args.suggested {
            Applicability::Suggested
        } else {
            Applicability::Safe
        },
        ..FixOptions::default()
    };
    let fixed = fix(args.file, &text, host, &opts);
    if !args.dry_run {
        for file in &fixed.files {
            if let Err(e) = host.write_file(&file.path, file.after.as_bytes()) {
                return Output::fail(
                    Exit::Target,
                    format!(
                        "cannot write `{}`: {e}. Check the folder is writable, then run `wb bench fix {}` again.\n",
                        file.path, args.file
                    ),
                );
            }
        }
    }
    report(&fixed, &args, host, &text)
}

#[cfg(test)]
mod tests {
    use super::diff;

    #[test]
    fn a_diff_shows_only_the_changed_line_with_context() {
        let d = diff("a", "1\n2\n3\n4\n5\n6\n7\n", "1\n2\n3\nFOUR\n5\n6\n7\n");
        assert_eq!(d, "--- a\n+++ a\n@@ -2,5 +2,5 @@\n 2\n 3\n-4\n+FOUR\n 5\n 6\n");
    }

    #[test]
    fn two_far_apart_changes_make_two_hunks() {
        let before: String = (1..=12).map(|n| format!("{n}\n")).collect();
        let after = before.replace("2\n", "two\n").replace("11\n", "eleven\n");
        let d = diff("a", &before, &after);
        assert_eq!(d.matches("@@").count(), 4, "{d}");
    }

    #[test]
    fn a_deleted_line_is_a_minus() {
        let d = diff("a", "x\ny\nz\n", "x\nz\n");
        assert!(
            d.contains("-y\n") && d.lines().skip(2).all(|l| !l.starts_with('+')),
            "{d}"
        );
    }

    #[test]
    fn equal_texts_have_no_hunks() {
        assert_eq!(diff("a", "x\n", "x\n"), "--- a\n+++ a\n");
    }
}
