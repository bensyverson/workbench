//! `wb package add` and `wb package mine`: a package arriving from elsewhere, its origin recorded, and a person
//! taking the last record off. The rules are `wb-package`'s; this is the folders.

use crate::package_notices::warning_lines;
use crate::{Exit, Host, Output, PathKind, help};
use std::path::Path;
use wb_package::{
    Files, MANIFEST_PATH, PackageDiagnostic, folder_source, is_local_path, is_source, link_hides_license, notices_of,
    origin_line, record_arrival, remove_last_origin, visible,
};

struct Add<'a> {
    from: &'a str,
    to: &'a str,
    source: Option<&'a str>,
}

fn parse_add<'a>(args: &[&'a str], home: Option<&str>) -> Result<Add<'a>, String> {
    let (mut words, mut source) = (Vec::new(), None);
    let mut it = args.iter().copied();
    while let Some(a) = it.next() {
        match a {
            "--source" => {
                let text = it
                    .next()
                    .ok_or("`--source` takes a line saying where the package is from")?;
                if source.replace(text).is_some() {
                    return Err("`--source` is given twice".to_string());
                }
            }
            f if f.starts_with("--") => return Err(format!("`{f}` is not a flag of `wb package add`")),
            w => words.push(w),
        }
    }
    let [from, to] = words.as_slice() else {
        return Err("give the folder to copy and where to".to_string());
    };
    if from.is_empty() || to.is_empty() {
        return Err("a folder is given as an empty string".to_string());
    }
    if let Some(text) = source {
        if !is_source(text) {
            return Err("`--source` takes one line that says where the package is from".to_string());
        }
        if is_local_path(text, home) {
            return Err(
                "`--source` is a path of this machine, which a package must not carry: give a URL or a name for where it came from, or leave --source out to record the folder's name"
                    .to_string(),
            );
        }
    }
    Ok(Add { from, to, source })
}

/// A path without its trailing separators, so a link named with one is still seen as a link.
fn trimmed(path: &str) -> &str {
    let t = path.trim_end_matches('/');
    if t.is_empty() { path } else { t }
}

fn found(ds: &[PackageDiagnostic]) -> String {
    ds.iter()
        .map(|d| {
            let file = d.file.as_ref().map_or(String::new(), |f| format!(" ({f})"));
            visible(&format!("{} {}{file}", d.code, d.message)) + "\n  fix: " + &visible(&d.fix) + "\n"
        })
        .collect()
}

/// Whether `to` goes up from a folder that is not there: the system would call the whole path absent, and making the
/// folders would then write wherever it leads.
fn climbs_from_nothing(host: &dyn Host, to: &str) -> bool {
    to.match_indices("..")
        .filter(|(i, _)| {
            (*i == 0 || to[..*i].ends_with('/')) && (to[i + 2..].is_empty() || to[i + 2..].starts_with('/'))
        })
        .any(|(i, _)| i > 0 && host.path_kind(trimmed(&to[..i])) == Ok(PathKind::Absent))
}

/// Temporary folders tried beside a destination before giving up: each left over from a run that was killed.
const STAGING_TRIES: u32 = 100;

/// Writes `copy` at `to` (`real`, resolved) through a temporary folder beside it, so a failure leaves no partial
/// package: what this run made is removed, and nothing else. The error says what failed.
fn write_copy(host: &dyn Host, to: &str, real: &str, copy: &Files) -> Result<(), String> {
    // the folders above `to` that are not there yet, the nearest first
    let missing: Vec<String> = Path::new(real)
        .ancestors()
        .skip(1)
        .map(|p| p.to_string_lossy().into_owned())
        .take_while(|p| host.path_kind(p) == Ok(PathKind::Absent))
        .collect();
    let mut made = Vec::new();
    let done = missing
        .iter()
        .rev()
        .try_for_each(|folder| {
            host.create_dir(folder)
                .map_err(|e| format!("cannot make the folder `{folder}`: {e}"))?;
            made.push(folder);
            Ok(())
        })
        .and_then(|()| stage(host, to, real, copy));
    if done.is_err() {
        for folder in made.iter().rev() {
            // only if empty, so nothing another hand put there goes
            let _ = host.remove_dir(folder);
        }
    }
    done
}

/// [`write_copy`] once the folders above are there. A `to` that is an empty folder keeps being that folder (a shell
/// may stand in it): the copy moves into it, the manifest last; otherwise the temporary folder becomes `to`.
fn stage(host: &dyn Host, to: &str, real: &str, copy: &Files) -> Result<(), String> {
    let beside = Path::new(real).parent().unwrap_or(Path::new("."));
    let mut tries = 0..STAGING_TRIES;
    let staging = loop {
        let n = tries.next().unwrap_or(STAGING_TRIES);
        let path = beside.join(format!(".wb-add-{n}")).to_string_lossy().into_owned();
        match host.create_dir(&path) {
            Ok(()) => break path,
            Err(_) if n < STAGING_TRIES && host.path_kind(&path) != Ok(PathKind::Absent) => {}
            Err(e) => return Err(format!("cannot make the temporary folder `{path}` beside `{to}`: {e}")),
        }
    };
    let manifest_last = |p: &str| (p == MANIFEST_PATH, p.encode_utf16().collect::<Vec<_>>());
    let mut paths: Vec<&String> = copy.keys().collect();
    paths.sort_by_key(|p| manifest_last(p));
    let written = paths.iter().try_for_each(|p| {
        let bytes = copy.get(p.as_str()).expect("listed");
        host.create_new(&format!("{staging}/{p}"), bytes)
            .map_err(|e| format!("cannot write `{to}/{p}`: {e}"))
    });
    let moved = written.and_then(|()| {
        if host.path_kind(real) != Ok(PathKind::EmptyDir) {
            return host
                .rename(&staging, real)
                .map_err(|e| format!("cannot move the copy to `{to}`: {e}"));
        }
        let mut tops: Vec<&str> = paths.iter().map(|p| p.split('/').next().unwrap_or(p)).collect();
        tops.dedup();
        for (i, top) in tops.iter().enumerate() {
            if let Err(e) = host.rename(&format!("{staging}/{top}"), &format!("{real}/{top}")) {
                for back in &tops[..i] {
                    let _ = host.remove_tree(&format!("{real}/{back}"));
                }
                return Err(format!("cannot move `{top}` into `{to}`: {e}"));
            }
        }
        let _ = host.remove_dir(&staging);
        Ok(())
    });
    if moved.is_err() {
        let _ = host.remove_tree(&staging);
    }
    moved
}

pub(crate) fn add(args: &[&str], host: &dyn Host) -> Output {
    if args.iter().any(|a| matches!(*a, "--help" | "-h")) {
        return Output::ok(help::PACKAGE_ADD_HELP);
    }
    let home = host.home_dir();
    let Add { from, to, source } = match parse_add(args, home.as_deref()) {
        Ok(a) => a,
        Err(why) => return Output::usage(format!("{why}. See `wb package add --help`.\n")),
    };
    let (from, to) = (trimmed(from), trimmed(to));
    let fail = |exit, text: String| Output::fail(exit, visible(&text) + "\n");
    if climbs_from_nothing(host, to) {
        return fail(
            Exit::Usage,
            format!("`{to}` goes up from a folder that does not exist. Give the folder's own path."),
        );
    }
    let what = match host.path_kind(to) {
        Ok(PathKind::Absent | PathKind::EmptyDir) => None,
        Ok(PathKind::Dir) => Some("a folder with files in it"),
        Ok(PathKind::File) => Some("a file"),
        Ok(PathKind::Link) => Some("a link"),
        Ok(PathKind::UnderFile) => Some("under a file"),
        Err(e) => return fail(Exit::Env, format!("cannot look at `{to}`: {e}.")),
    };
    if let Some(what) = what {
        return fail(
            Exit::Conflict,
            format!(
                "`{to}` is {what}, and `wb package add` writes over nothing. Give a folder that does not exist, or an empty one."
            ),
        );
    }
    let (real_from, real_to) = match (host.real_path(from), host.real_path(to)) {
        (Ok(f), Ok(t)) => (f, t),
        (Err(e), _) | (_, Err(e)) => return fail(Exit::Target, format!("cannot resolve `{from}` and `{to}`: {e}.")),
    };
    if Path::new(&real_to).starts_with(&real_from) {
        return fail(
            Exit::Usage,
            format!(
                "`{to}` is inside `{from}`, so the copy would become part of the package it copies. Give a folder outside it."
            ),
        );
    }
    let files = match host.read_folder(from) {
        Ok(f) => f,
        Err(e) => {
            return fail(
                Exit::Target,
                format!(
                    "cannot read `{from}`, and nothing was written: {e}. Give a package's folder, its files readable."
                ),
            );
        }
    };
    let links = host.links_in(from);
    if let Some(l) = links.iter().find(|l| link_hides_license(&l.path, l.folder)) {
        let p = &l.path;
        return fail(
            Exit::Target,
            format!(
                "`{from}/{p}` is a link, which is not read, so the copy would lose the license text. Put the files themselves in the folder, then run this again."
            ),
        );
    }
    let source = source.map_or_else(|| folder_source(&real_from, home.as_deref()), str::to_owned);
    let arrival = record_arrival(&files, &source);
    let (Some(copy), Some(manifest)) = (arrival.files, arrival.manifest) else {
        return Output::fail(
            Exit::Target,
            format!(
                "{} was not copied: its manifest does not describe its files, so no origin could say what arrived\n{}",
                visible(from),
                found(&arrival.errors)
            ),
        );
    };
    if let Err(why) = write_copy(host, to, &real_to, &copy) {
        return fail(
            Exit::Env,
            format!("{why}. Nothing this run wrote is left; fix that, then run this again."),
        );
    }
    let mut lines = vec![format!(
        "{to}: copied {} {}, {} files",
        manifest.name,
        manifest.version,
        copy.len()
    )];
    let last = manifest.origin.last().expect("an arrival leaves an origin");
    if arrival.appended.is_some() {
        lines.push(format!("origin: appended {}", origin_line(last)));
    } else {
        lines.push(format!(
            "origin: unchanged, as the package already matches its last origin entry: {}",
            origin_line(last)
        ));
        if args.contains(&"--source") {
            lines.push("--source was not recorded, since no entry was appended".to_string());
        }
    }
    lines.extend(
        links
            .iter()
            .map(|l| format!("skipped {}: a link, which is not read", l.path)),
    );
    lines.extend(
        arrival
            .warnings
            .iter()
            .map(|d| format!("warning: {} {}", d.code, d.message)),
    );
    lines.extend(warning_lines(&notices_of(&[(manifest.name.clone(), copy)])));
    let folder = host.real_path(to).unwrap_or_default();
    if Path::new(&folder)
        .file_name()
        .is_some_and(|n| n != manifest.name.as_str())
    {
        lines.push(format!(
            "note: `use {name}` finds `packages/{name}/`; name the folder that to use it",
            name = manifest.name
        ));
    }
    lines.push("next: wb package notices <entry.bench>".to_string());
    Output::ok(lines.iter().map(|l| visible(l) + "\n").collect::<String>())
}

pub(crate) fn mine(args: &[&str], host: &dyn Host) -> Output {
    if args.iter().any(|a| matches!(*a, "--help" | "-h")) {
        return Output::ok(help::PACKAGE_MINE_HELP);
    }
    let [dir] = args else {
        return Output::usage("usage: wb package mine <dir>. See `wb package mine --help`.\n");
    };
    if dir.is_empty() || dir.starts_with("--") {
        return Output::usage("usage: wb package mine <dir>. See `wb package mine --help`.\n");
    }
    let path = format!("{}/{MANIFEST_PATH}", trimmed(dir));
    let fail = |exit, text: String| Output::fail(exit, visible(&text) + "\n");
    // a linked manifest is not part of a package, and writing it would change a file elsewhere
    if host.path_kind(&path) == Ok(PathKind::Link) {
        return fail(
            Exit::Target,
            format!(
                "`{path}` is a link, and was not changed. Give a package's folder with its manifest as a file in it."
            ),
        );
    }
    let bytes = match host.read_bytes(&path) {
        Ok(b) => b,
        Err(e) => {
            return fail(
                Exit::Target,
                format!("cannot read `{path}`: {e}. Give a package's folder."),
            );
        }
    };
    let Ok(text) = String::from_utf8(bytes) else {
        return fail(Exit::Target, format!("`{path}` is not UTF-8 text. Save it as UTF-8."));
    };
    let removal = match remove_last_origin(&text) {
        Ok(r) => r,
        Err(ds) => {
            return Output::fail(
                Exit::Target,
                format!("{} was not changed\n{}", visible(&path), found(&ds)),
            );
        }
    };
    let (Some(new), Some(removed)) = (removal.text, removal.removed) else {
        return fail(
            Exit::No,
            format!("`{dir}` has no origin, so there is nothing to remove: its edits are already just edits."),
        );
    };
    if let Err(e) = host.write_file(&path, new.as_bytes()) {
        return fail(
            Exit::Env,
            format!("`{path}` was not changed: {e}. Make the manifest and its folder writable, then run this again."),
        );
    }
    let mut said = visible(&format!(
        "{path}: removed the last origin entry: {}",
        origin_line(&removed)
    ));
    // the write went through the link, to a folder the argument does not name
    let folder = trimmed(trimmed(dir).trim_end_matches("/."));
    if host.path_kind(folder) == Ok(PathKind::Link) {
        let real = host.real_path(folder).unwrap_or_default();
        said.push('\n');
        said.push_str(&visible(&format!(
            "{dir} is a link: the folder it names was changed, {real}"
        )));
    }
    let rest = match removal.remaining {
        0 => "no origin is left: its edits are just edits".to_string(),
        n => format!("earlier entries that stay: {n}; running this again would remove another hand's record"),
    };
    Output::ok(format!("{said}\n{rest}\n"))
}
