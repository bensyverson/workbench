//! `wb package notices`: the report of the packages a Program is made of, the one `wb bundle` puts in its page.

use crate::bundle::{Reading, gather_as};
use crate::{Exit, Host, Output, PathKind, help};
use wb_package::{Files, MANIFEST_PATH, Notices, WarningKind, format_notices, notices_json, notices_of, visible};

/// The report's warnings, one line each, for a verb to say beside its own output.
pub(crate) fn warning_lines(notices: &Notices) -> Vec<String> {
    let mut lines = Vec::new();
    for p in &notices.packages {
        // a skipped link has its own line, with the folder it is in
        let said = p.warnings.iter().filter(|w| w.kind != WarningKind::Skipped);
        lines.extend(said.map(|w| format!("warning: {}: {}", p.name, w.message)));
        lines.extend(p.terms.iter().map(|t| {
            let terms: Vec<&str> = t.terms.iter().map(|t| t.name()).collect();
            format!(
                "warning: {}: {} has terms that bear on the use ({})",
                p.name,
                t.id,
                terms.join(", ")
            )
        }));
    }
    lines.iter().map(|l| visible(l)).collect()
}

pub(crate) fn run(args: &[&str], host: &dyn Host) -> Output {
    if args.iter().any(|a| matches!(*a, "--help" | "-h")) {
        return Output::ok(help::PACKAGE_NOTICES_HELP);
    }
    let usage = |why: &str| Output::usage(format!("{why}. See `wb package notices --help`.\n"));
    let (mut targets, mut dirs, mut json) = (Vec::new(), Vec::new(), false);
    let mut it = args.iter().copied();
    while let Some(a) = it.next() {
        match a {
            "--json" => json = true,
            "--package" => match it.next() {
                Some(dir) => dirs.push(dir),
                None => return usage("`--package` needs a folder"),
            },
            f if f.starts_with("--") => return usage(&format!("`{f}` is not a flag of `wb package notices`")),
            w => targets.push(w),
        }
    }
    if targets.is_empty() || targets.iter().chain(&dirs).any(|t| t.is_empty()) {
        return usage("give a Program file or a package's folder");
    }
    let mut files = Vec::new();
    for t in targets {
        match host.path_kind(t.trim_end_matches('/')) {
            Ok(PathKind::Absent | PathKind::UnderFile) => {
                return Output::fail(
                    Exit::Target,
                    visible(&format!(
                        "`{t}` does not exist. Give the Program file or a package's folder."
                    )) + "\n",
                );
            }
            Ok(PathKind::Dir | PathKind::EmptyDir) => dirs.push(t),
            // a link is read as what it names: a folder reads, a file does not list
            Ok(PathKind::Link) if host.read_folder(t).is_ok() => dirs.push(t),
            _ => files.push(t),
        }
    }
    let gathered = match gather_as(&files, &dirs, host, "wb package notices", Reading::Report) {
        Ok(g) => g,
        Err(o) => return o,
    };
    let mut packages: Vec<(String, Files)> = Vec::new();
    for (label, path, bytes) in gathered.packages {
        if packages.last().is_none_or(|(l, _)| *l != label) {
            packages.push((label, Files::new()));
        }
        packages.last_mut().expect("pushed").1.insert(path, bytes);
    }
    debug_assert!(packages.iter().all(|(_, f)| f.contains_key(MANIFEST_PATH)));
    let mut notices = notices_of(&packages);
    for l in &gathered.links {
        notices.skipped_link(&l.package, &l.path);
    }
    let mut out = Output::ok(if json {
        notices_json(&notices)
    } else {
        format_notices(&notices)
    });
    out.stderr = gathered.warnings.concat();
    out.stderr.extend(gathered.links.iter().map(|l| l.line()));
    out
}
