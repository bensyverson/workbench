//! What the book's verbs ask of the page's texts: the resolver's world fed from them (the same names and refusals a book
//! link gets), the snapshots the `edit` rows are made from, the text edit a commit makes, and the events a verb sends to the
//! nodes the page drew.

use super::Row;
use super::Status;
use super::codes::{NO_RUN, UNRESOLVED};
use super::host::Host;
use crate::sources::sources_of;
use crate::texts::Role;
use bench_check::{Checked, MemorySources, SourceProvider};
use wb_abi::{Commit, Event};
use wb_book::names::Names;
use wb_book::{Finding, check_command};
use wb_commands::{BookWorld, Host as FileHost, with_book_world};
use wb_verbs::Command;

/// The page's texts as a command-line host: the entry's name and text and each package's files, which is what the
/// resolver's world reads of the workbench.
struct PageHost {
    sources: MemorySources,
    entry: (String, String),
    /// Each package's label and its manifest.
    manifests: Vec<(String, String)>,
}

impl SourceProvider for PageHost {
    fn file(&self, path: &str) -> Option<String> {
        (path == self.entry.0).then(|| self.entry.1.clone())
    }
    fn package(&self, name: &str) -> Option<String> {
        self.sources.package(name)
    }
    fn package_paths(&self, name: &str) -> Option<Vec<String>> {
        self.sources.package_paths(name)
    }
    fn package_file(&self, name: &str, path: &str) -> Option<String> {
        self.sources.package_file(name, path)
    }
    fn data_file(&self, package: Option<&str>, path: &str) -> Option<&[u8]> {
        self.sources.data_file(package, path)
    }
    fn data_glob(&self, package: Option<&str>, pattern: &str) -> Option<Vec<String>> {
        self.sources.data_glob(package, pattern)
    }
    fn package_notes(&self, name: &str) -> Vec<bench_check::PackageNote> {
        self.sources.package_notes(name)
    }
}

impl FileHost for PageHost {
    fn read_entry(&self, path: &str) -> Result<String, String> {
        if path == self.entry.0 {
            return Ok(self.entry.1.clone());
        }
        self.manifests
            .iter()
            .find(|(label, _)| path == format!("{}/{}", package_dir(label), wb_package::MANIFEST_PATH))
            .map(|(_, text)| text.clone())
            .ok_or_else(|| format!("no file {path}"))
    }
    fn read_bytes(&self, path: &str) -> Result<Vec<u8>, String> {
        self.read_entry(path).map(String::into_bytes)
    }
    fn package_dir(&self, name: &str) -> Option<String> {
        self.manifests
            .iter()
            .any(|(label, _)| label == name)
            .then(|| package_dir(name))
    }
    fn write_file(&self, _path: &str, _bytes: &[u8]) -> Result<(), String> {
        Err("the headless page writes no files".into())
    }
}

fn package_dir(label: &str) -> String {
    format!("package:{label}")
}

/// What a finding of the resolver is as a command's failure.
fn refused(findings: &[Finding]) -> Option<Status> {
    findings
        .first()
        .map(|f| Status::error(f.code, f.message.clone(), f.fix.clone()))
}

/// Why the resolver's world could not be made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NoWorld {
    /// The page holds no Program.
    NoProgram,
    /// The Program does not build, so its names cannot be resolved.
    DoesNotBuild,
}

impl NoWorld {
    /// The refusal a link or a command gets, in words.
    pub(crate) fn why(self) -> (&'static str, &'static str) {
        match self {
            NoWorld::NoProgram => ("the page holds no Program", "open a file with a Program"),
            NoWorld::DoesNotBuild => (
                "the Program does not build, so its names cannot be resolved",
                "run `diagnostics` to see why",
            ),
        }
    }
}

/// `texts` checked, and the resolver's world over them: `f` asks it. Both the headless page and the page's Book pane ask the
/// world through here, so a command and a link are refused by one set of rules.
pub(crate) fn world_over<R>(
    texts: &crate::texts::Texts,
    f: impl FnOnce(&Checked, &BookWorld, &Names) -> R,
) -> Result<R, NoWorld> {
    let Some(entry) = texts.entry() else {
        return Err(NoWorld::NoProgram);
    };
    let manifests = (0..texts.len())
        .filter_map(|i| {
            let t = texts.get(i)?;
            (t.role == Role::Manifest).then(|| {
                (
                    t.package.clone().unwrap_or_default(),
                    String::from_utf8_lossy(&texts.bytes(i)).into_owned(),
                )
            })
        })
        .collect();
    let page = PageHost {
        sources: sources_of(&texts.run_files()),
        entry: (entry.path.clone(), entry.model.text.clone()),
        manifests,
    };
    let ck = bench_check::check(&page.entry.0, &page.entry.1, &page);
    with_book_world(&page.entry.0, &ck, &page, |w| {
        let names = w.names();
        f(&ck, w, &names)
    })
    .ok_or(NoWorld::DoesNotBuild)
}

/// The headless page's texts checked, and the resolver's world over them: `f` asks it. A refusal when the page holds no
/// Program, or the Program does not build.
pub(crate) fn with_world<R>(host: &Host, f: impl FnOnce(&Checked, &BookWorld, &Names) -> R) -> Result<R, Status> {
    world_over(host.editor.texts(), f).map_err(|e| {
        let (message, fix) = e.why();
        Status::error(NO_RUN, message, fix)
    })
}

/// Asks the resolver about `cmd`: `Ok(())` when a link of it would work.
pub(crate) fn resolve(host: &Host, cmd: &Command) -> Result<(), Status> {
    let findings = with_world(host, |_, w, names| check_command(&host.book, cmd, names, w))?;
    match refused(&findings) {
        Some(why) => Err(why),
        None => Ok(()),
    }
}

/// Every text the page holds, by the name a command gives it: the entry by its own, a package's `<label>/<path>`.
pub(crate) fn snapshot(host: &Host) -> Vec<(String, String)> {
    let texts = host.editor.texts();
    (0..texts.len())
        .filter_map(|i| {
            let t = texts.get(i)?;
            let name = match &t.package {
                Some(label) => format!("{label}/{}", t.path),
                None => t.path.clone(),
            };
            Some((name, t.model.text.clone()))
        })
        .collect()
}

/// The `edit` rows of what changed between two snapshots: each changed line, as it was and as it is.
pub(crate) fn edit_rows(before: &[(String, String)], after: &[(String, String)], rows: &mut Vec<Row>) {
    for (name, new) in after {
        let Some((_, old)) = before.iter().find(|(n, _)| n == name) else {
            continue;
        };
        if old == new {
            continue;
        }
        let (a, b): (Vec<&str>, Vec<&str>) = (old.lines().collect(), new.lines().collect());
        let head = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
        let tail = a[head..]
            .iter()
            .rev()
            .zip(b[head..].iter().rev())
            .take_while(|(x, y)| x == y)
            .count();
        let (old_lines, new_lines) = (&a[head..a.len() - tail], &b[head..b.len() - tail]);
        for k in 0..old_lines.len().max(new_lines.len()) {
            rows.push(Row::Edit {
                file: name.clone(),
                line: head + k + 1,
                old: old_lines.get(k).copied().unwrap_or("").to_owned(),
                new: new_lines.get(k).copied().unwrap_or("").to_owned(),
            });
        }
    }
}

/// An event on a node the run worker or the editor core drew.
pub(crate) fn ev(node: u32, kind: u32, value: &str) -> Event {
    crate::session_run::book::node_event(node, kind, value)
}

/// Sends an event to the run worker as the page does, and carries what comes back.
pub(crate) fn send(host: &mut Host, ev: &Event) {
    let f = host.live_event(ev);
    host.carry_run(f);
}

/// The one commit that turns `old` into `new`: what differs between the common head and the common tail, as a Control's
/// release or a Grip's writes it (`file` is `None` for the Program, else a package file's run path).
pub(crate) fn diff_commit(old: &str, new: &str, file: Option<String>) -> Commit {
    let (old16, new16): (Vec<u16>, Vec<u16>) = (old.encode_utf16().collect(), new.encode_utf16().collect());
    let head = old16.iter().zip(&new16).take_while(|(a, b)| a == b).count();
    let tail = old16[head..]
        .iter()
        .rev()
        .zip(new16[head..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    Commit {
        file,
        start: head as u32,
        del: (old16.len() - head - tail) as u32,
        text: new16[head..new16.len() - tail].to_vec(),
        base_hash: wb_abi::text_hash(old16.iter().copied()),
    }
}

/// The one edit of `file`'s text into `new`: a commit as a Control's release or a Grip's makes it, so it is one undo step
/// the run takes in place at its T.
pub(crate) fn write_text(host: &mut Host, file: &str, new: &str) -> Result<(), Status> {
    let texts = host.editor.texts();
    let (index, run_path) = match texts.entry().filter(|e| e.path == file) {
        Some(_) => (0, None),
        None => match texts.run_file_index(file) {
            Some(i) => (i, Some(file.to_owned())),
            None => {
                return Err(Status::error(
                    UNRESOLVED,
                    format!("`{file}` is not a text the editor can edit"),
                    "an example opened alone, a manifest and a data file are read only here",
                ));
            }
        },
    };
    let old = &texts.get(index).expect("an index the texts gave").model.text;
    let commit = diff_commit(old, new, run_path);
    host.commit_edit(&[commit]);
    if host.editor.texts().get(index).map(|t| t.model.text.as_str()) != Some(new) {
        return Err(Status::error(
            NO_RUN,
            format!("the editor did not take the edit of `{file}`"),
            "run `diagnostics`: the text it holds may not have settled",
        ));
    }
    Ok(())
}
