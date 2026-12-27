//! `wb run`: a workbench opened on the headless page (`wb_core::headless`) and driven by commands read from stdin.
//! The page decides everything (what a command does, the batch rule, the text and JSON forms); this file gathers the
//! files as `wb bundle` does, reads stdin and picks the exit code.

use crate::book_run;
use bench_child::CEngine;
use bench_lir::session::Backend;
use std::io::{BufRead, IsTerminal, Read, Write};
use wb_commands::{Exit, Gathered, Host, check_gathered, gather};
use wb_core::headless::{
    Batch, Block, LiveReads, MOST_LIVE_REQUESTS, Page, Row, Status, batch_json, batch_text, block_json, block_text,
    codes, refused_block,
};
use wb_core::texts::{Doc, Open, PackageDoc};
use wb_verbs::{Command, Surface, Verb, VerbError, parse_line};

const USAGE: &str = "usage: wb run <file> [--json] [--layouts] [--size <w>x<h>]... [--diagnostics] [--book] [--package <folder>]... [--deny <capability>]... [--now <instant>] [--store <file>] [--responses <file>] [--policy <file>] [--live <origin>|models|server:<name>]... [--live-most <n>] [--settings <file>] [--out <dir>] [--engine tree|c] See `wb run --help`.\n";

/// What the command line asked for.
struct Args<'a> {
    file: &'a str,
    json: bool,
    layouts: bool,
    sizes: Vec<&'a str>,
    diagnostics: bool,
    book: bool,
    packages: Vec<&'a str>,
    host: wb_host::Settings,
    /// `--engine c`: the hooks on the C engine.
    c: bool,
    /// `--store`'s file.
    store: Option<&'a str>,
    /// `--out`'s folder.
    out: Option<&'a str>,
    /// `--responses`' file.
    responses: Option<&'a str>,
    /// `--policy`'s file.
    policy: Option<&'a str>,
    /// `--live`'s origins.
    live: Vec<&'a str>,
    /// `--live models`.
    live_models: bool,
    /// `--live server:<name>`'s names, each once.
    live_servers: Vec<&'a str>,
    /// `--live-most`'s number.
    live_most: Option<u32>,
    /// `--settings`' file.
    settings: Option<&'a str>,
}

fn parse_args<'a>(args: &'a [String]) -> Result<Args<'a>, String> {
    let mut file = None;
    let mut a = Args {
        file: "",
        json: false,
        layouts: false,
        sizes: Vec::new(),
        diagnostics: false,
        book: false,
        packages: Vec::new(),
        host: wb_host::Settings::default(),
        c: false,
        store: None,
        out: None,
        responses: None,
        policy: None,
        live: Vec::new(),
        live_models: false,
        live_servers: Vec::new(),
        live_most: None,
        settings: None,
    };
    let mut now_given = false;
    let mut it = args.iter().map(String::as_str);
    while let Some(w) = it.next() {
        match w {
            "--json" => a.json = true,
            "--layouts" => a.layouts = true,
            "--diagnostics" => a.diagnostics = true,
            "--book" => a.book = true,
            "--engine" => match it.next() {
                Some("tree") => a.c = false,
                Some("c") => a.c = true,
                _ => return Err(format!("`--engine` takes `tree` or `c`. {USAGE}")),
            },
            "--now" => match it.next() {
                Some(at) => {
                    a.host.set_now(at).map_err(|e| format!("`--now`: {e} {USAGE}"))?;
                    now_given = true;
                }
                None => return Err(format!("`--now` needs an instant. {USAGE}")),
            },
            "--store" => match it.next() {
                Some(f) => a.store = Some(f),
                None => return Err(format!("`--store` needs a file. {USAGE}")),
            },
            "--responses" => match it.next() {
                Some(f) => a.responses = Some(f),
                None => return Err(format!("`--responses` needs a file. {USAGE}")),
            },
            "--policy" => match it.next() {
                Some(f) => a.policy = Some(f),
                None => return Err(format!("`--policy` needs a file. {USAGE}")),
            },
            "--live" => match it.next() {
                Some("models") => a.live_models = true,
                Some(word) if word.starts_with("server:") => {
                    let name = &word["server:".len()..];
                    if let Some(why) = wb_host::tool::server_name_problem(name) {
                        return Err(format!("`--live server:<name>`: {why}. {USAGE}"));
                    }
                    if !a.live_servers.contains(&name) {
                        a.live_servers.push(name);
                    }
                }
                Some(origin) => match wb_host::origin_problem(origin) {
                    None => a.live.push(origin),
                    Some(why) => {
                        return Err(format!(
                            "`--live` takes an origin, `models` or `server:<name>`: {why}. {USAGE}"
                        ));
                    }
                },
                None => {
                    return Err(format!(
                        "`--live` needs an origin, `models` or `server:<name>`. {USAGE}"
                    ));
                }
            },
            "--live-most" => match it.next().and_then(|n| n.parse().ok()).filter(|n| *n > 0) {
                Some(n) => a.live_most = Some(n),
                None => return Err(format!("`--live-most` needs a number, 1 or more. {USAGE}")),
            },
            "--settings" => match it.next() {
                Some(f) => a.settings = Some(f),
                None => return Err(format!("`--settings` needs a file. {USAGE}")),
            },
            "--out" => match it.next() {
                Some(d) => a.out = Some(d),
                None => return Err(format!("`--out` needs a folder. {USAGE}")),
            },
            "--deny" => match it.next() {
                Some(name) => a.host.deny(name).map_err(|e| format!("`--deny`: {e} {USAGE}"))?,
                None => return Err(format!("`--deny` needs a capability. {USAGE}")),
            },
            "--package" => match it.next() {
                Some(dir) => a.packages.push(dir),
                None => return Err(format!("`--package` needs a folder. {USAGE}")),
            },
            "--size" => match it.next() {
                Some(s) if is_size(s) => a.sizes.push(s),
                Some(s) => return Err(format!("`--size {s}` is not <w>x<h> in whole pixels. {USAGE}")),
                None => return Err(format!("`--size` needs <w>x<h>. {USAGE}")),
            },
            f if f.starts_with("--") => return Err(format!("`{f}` is not a flag of `wb run`. {USAGE}")),
            w if file.is_none() => file = Some(w),
            w => return Err(format!("`wb run` takes one file; `{w}` is a second. {USAGE}")),
        }
    }
    a.file = file.ok_or_else(|| format!("`wb run` needs a file. {USAGE}"))?;
    if !a.sizes.is_empty() && !a.layouts {
        return Err(format!("`--size` goes with `--layouts`. {USAGE}"));
    }
    let live = a.is_live();
    if a.settings.is_some() && !live {
        return Err(format!("`--settings` goes with `--live`. {USAGE}"));
    }
    if a.live_most.is_some() && !live {
        return Err(format!("`--live-most` goes with `--live`. {USAGE}"));
    }
    // a live call is made now, not on the simulator's fixed day
    if live && !now_given {
        let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        a.host.now_epoch_ms = since.map_or(a.host.now_epoch_ms, |d| d.as_millis() as i64);
        a.host.now_offset_minutes = 0;
    }
    Ok(a)
}

impl Args<'_> {
    /// Whether `--live` names anything.
    fn is_live(&self) -> bool {
        self.live_models || !self.live.is_empty() || !self.live_servers.is_empty()
    }
}

fn is_size(s: &str) -> bool {
    let whole = |n: &str| n.parse::<u32>().is_ok_and(|n| n > 0);
    s.split_once('x').is_some_and(|(w, h)| whole(w) && whole(h))
}

/// The files the page opens: the first Program and each package's files, grouped by label.
fn open_of(g: &Gathered) -> Open {
    let mut packages: Vec<PackageDoc> = Vec::new();
    for (label, path, bytes) in g.packages.iter().cloned() {
        let doc = Doc { path, bytes };
        match packages.iter_mut().find(|p| p.label == label) {
            Some(p) => p.files.push(doc),
            None => packages.push(PackageDoc {
                label,
                files: vec![doc],
            }),
        }
    }
    Open {
        book: Vec::new(),
        program: g.texts.first().cloned(),
        packages,
    }
}

/// A shorthand's block, run ahead of the script: a verb the page does not run yet is a note, never a failure.
fn shorthand(page: &mut Page, verb: Verb, args: &[(&str, &str)]) -> Result<Block, VerbError> {
    let mut block = page.exec_ahead(&Command::new(verb, args)?);
    if let Status::Error { code, message, .. } = &block.status
        && code == codes::NOT_BUILT
    {
        block.status = Status::Note(message.clone());
    }
    Ok(block)
}

struct Out {
    json: bool,
}

impl Out {
    fn block(&self, b: &Block) -> String {
        if self.json {
            format!("{}\n", block_json(b))
        } else {
            block_text(b)
        }
    }
    fn batch(&self, b: &Batch) -> String {
        if self.json { batch_json(b) } else { batch_text(b) }
    }
}

fn say(text: &str) {
    let mut o = std::io::stdout().lock();
    let _ = o.write_all(text.as_bytes());
    let _ = o.flush();
}

/// Writes the files a command made (`record`, `shot`): the page's library writes none. With `--out`'s folder a file
/// lands inside it (its folders made; an absolute path stays itself), and the block then names it where it landed.
/// A command whose file could not be written is made a failed block (its stdout must not say `wrote`), and the answer is false.
fn write_files(blocks: &mut [Block], out: Option<&std::path::Path>) -> bool {
    let mut all = true;
    for b in blocks {
        let mut why = None;
        for row in &mut b.rows {
            let Row::File { path, bytes } = row else { continue };
            let to = match out {
                Some(dir) => dir.join(std::mem::take(path)),
                None => std::path::PathBuf::from(path.as_str()),
            };
            let failed = match out {
                Some(_) => to
                    .parent()
                    .map(std::fs::create_dir_all)
                    .unwrap_or(Ok(()))
                    .and_then(|()| std::fs::write(&to, bytes))
                    .err(),
                None => std::fs::write(&to, bytes).err(),
            };
            if let Some(e) = failed {
                complain(&format!(
                    "cannot write `{}`: {e}. Name a file in a folder that exists.\n",
                    to.display()
                ));
                why.get_or_insert(format!("cannot write `{}`: {e}", to.display()));
            } else {
                *path = to.to_string_lossy().into_owned();
            }
        }
        if let Some(message) = why {
            b.rows.retain(|r| !matches!(r, Row::File { .. }));
            b.status = Status::Error {
                code: codes::UNRESOLVED.to_owned(),
                message,
                tip: "name a file in a folder that exists".to_owned(),
            };
            all = false;
        }
    }
    all
}

fn complain(text: &str) {
    let _ = std::io::stderr().write_all(text.as_bytes());
}

fn refusal(why: &VerbError, line: usize) -> String {
    let tip = if why.tip.is_empty() {
        String::new()
    } else {
        format!(" (tip: {})", why.tip)
    };
    format!("line {line}: {} {}{tip}\n", why.code, why.message)
}

/// Writes a `Save`'s file into `--out`'s folder, made if it is not there: beside it first, then in its place. The name
/// has no folder (the host checked it). A second save of one name within this run lands numbered
/// (`report-2.csv`, then `report-3.csv`), so a run's own output is never lost; a file from before the run is
/// replaced by the first save of its name. A numbered save is recorded in `landed`, so the run's output can name
/// the file actually written: the effect rows name what the Program asked for.
fn save_into(dir: &std::path::Path, name: &str, bytes: &[u8], taken: &Numbered, landed: &Landed) -> Result<(), String> {
    let numbered = numbered(name, taken);
    let to = dir.join(&numbered);
    let wrote = std::fs::create_dir_all(dir)
        .and_then(|()| write_beside(dir, bytes))
        .and_then(|beside| {
            std::fs::rename(&beside, &to).inspect_err(|_| {
                let _ = std::fs::remove_file(&beside);
            })
        })
        .map_err(|e| format!("cannot write `{}`: {e}", to.display()));
    if wrote.is_ok() && numbered != name {
        landed.borrow_mut().push((name.to_owned(), to, bytes.len()));
    }
    wrote
}

/// The numbered saves written so far: the name the Program asked for, where the file landed and its size.
type Landed = std::rc::Rc<std::cell::RefCell<Vec<(String, std::path::PathBuf, usize)>>>;

/// Says where each numbered save landed, after the block that made it (`wrote files/report-2.csv for
/// "report.csv"`); with `--json` to stderr, as stdout there is JSON lines only.
fn say_landed(json: bool, landed: &Landed) {
    for (asked, to, bytes) in landed.borrow_mut().drain(..) {
        let line = format!("  wrote {} for {asked:?} ({bytes} bytes)\n", to.display());
        if json {
            complain(&line);
        } else {
            say(&line);
        }
    }
}

/// The names this run has written, so `numbered` can tell them from a file of an earlier run or a person's.
type Numbered = std::cell::RefCell<std::collections::HashSet<String>>;

/// The name `name` is written under: itself the first time this run writes it, `stem-2.ext`, `stem-3.ext`, …
/// after, skipping any name this run has already written (a number the Program's own saves took too).
fn numbered(name: &str, taken: &Numbered) -> String {
    // names are compared without case: a folder that folds it holds one file for both
    let mut taken = taken.borrow_mut();
    if taken.insert(name.to_lowercase()) {
        return name.to_owned();
    }
    let path = std::path::Path::new(name);
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| name.to_owned());
    let ext = path
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    let mut n = 2;
    loop {
        let candidate = format!("{stem}-{n}{ext}");
        if taken.insert(candidate.to_lowercase()) {
            return candidate;
        }
        n += 1;
    }
}

/// `bytes` in a new file of `dir`: one that was there, a person's file or a link out of the folder, is not written.
fn write_beside(dir: &std::path::Path, bytes: &[u8]) -> std::io::Result<std::path::PathBuf> {
    let mut n = 0u32;
    loop {
        let path = dir.join(format!(".wb-save-{}-{n}", std::process::id()));
        match std::fs::File::create_new(&path) {
            Ok(mut file) => {
                return match std::io::Write::write_all(&mut file, bytes) {
                    Ok(()) => Ok(path),
                    Err(e) => {
                        let _ = std::fs::remove_file(&path);
                        Err(e)
                    }
                };
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => n += 1,
            Err(e) => return Err(e),
        }
    }
}

/// `--store`'s file and the text it holds.
struct Store {
    path: String,
    text: String,
    /// Whether the file is on the disk, as far as this run has to do with it.
    synced: bool,
}

impl Store {
    /// What the file holds, an empty object for a file that is not there.
    fn read(path: &str) -> Result<Store, String> {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => "{}".to_owned(),
            Err(e) => return Err(format!("cannot be read: {e}")),
        };
        Ok(Store {
            path: path.to_owned(),
            text,
            synced: true,
        })
    }

    /// Writes `now`, when it is not what the file holds: beside the file first, then in its place. The message when it
    /// cannot.
    fn write(&mut self, now: &str) -> Result<(), String> {
        self.replace(now, None)
    }

    /// [`Store::write`], with `sync` to put the file on the disk before it takes the old one's place: a file that
    /// holds `now` and was not synced is written again.
    fn replace(&mut self, now: &str, sync: Option<&SyncFile>) -> Result<(), String> {
        if now == self.text && (sync.is_none() || self.synced) {
            return Ok(());
        }
        let beside = format!("{}.part", self.path);
        let written = write_store_temp(&beside, now, sync).and_then(|()| std::fs::rename(&beside, &self.path));
        if let Err(e) = written {
            return Err(if e.kind() == std::io::ErrorKind::AlreadyExists {
                // A symlink, FIFO or other non-regular file is planted at the temp's name: the write is
                // refused rather than written through a link or hung on a pipe, and the store is left alone.
                format!(
                    "cannot write `{}`: the temp `{beside}` is not a regular file, so the store was not written. Remove it, then run `wb run` again.\n",
                    self.path
                )
            } else {
                format!(
                    "cannot write `{}`: {e}. Name a file in a folder that exists.\n",
                    self.path
                )
            });
        }
        self.text = now.to_owned();
        self.synced = sync.is_some();
        Ok(())
    }
}

/// `--store`'s file, shared with what writes it before a live write leaves.
type Shared = Option<std::rc::Rc<std::cell::RefCell<Store>>>;

/// Puts a file's bytes on the disk, not only in the system's memory of them.
type SyncFile = dyn Fn(&std::fs::File) -> std::io::Result<()>;

/// What writes `store`'s file before a live write leaves: on the disk, so that a machine that stops does not forget
/// what a write it made depended on.
fn keeper(
    store: Shared,
    sync: impl Fn(&std::fs::File) -> std::io::Result<()> + 'static,
) -> wb_core::headless::KeptWriter {
    Box::new(move |text: &str| match &store {
        Some(store) => {
            (store.borrow_mut().replace(text, Some(&sync))).map_err(|_| "the store file could not be written".into())
        }
        None => Ok(()),
    })
}

/// Opens the store's temp for writing, making it new (`create_new`, O_EXCL), so a symlink planted at
/// its name is refused and never written through, and a FIFO planted there answers at once instead of
/// blocking the write (the C platform's `cli_store_write` does the same). A regular temp left by an
/// earlier crash is unlinked and remade once — unlink never follows a link, and the remake is O_EXCL,
/// so nothing is written through either way. Anything else planted there (a link, a FIFO) is refused
/// with `AlreadyExists` and left as it is.
fn open_store_temp(beside: &str) -> std::io::Result<std::fs::File> {
    match std::fs::OpenOptions::new().write(true).create_new(true).open(beside) {
        Ok(file) => Ok(file),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            let is_regular = std::fs::symlink_metadata(beside)
                .map(|m| m.file_type().is_file())
                .unwrap_or(false);
            if !is_regular {
                return Err(e);
            }
            std::fs::remove_file(beside)?;
            std::fs::OpenOptions::new().write(true).create_new(true).open(beside)
        }
        Err(e) => Err(e),
    }
}

/// Writes what the page now keeps, when it changed.
fn keep(store: &Shared, page: &Page) -> bool {
    let (Some(store), Some(now)) = (store.as_ref(), page.store_text()) else {
        return true;
    };
    let written = store.borrow_mut().write(&now);
    written.inspect_err(|why| complain(why)).is_ok()
}

/// Writes `now` into the store's temp at `beside`, removing the temp if the write fails so a half
/// written file is never renamed over the store.
fn write_store_temp(beside: &str, now: &str, sync: Option<&SyncFile>) -> std::io::Result<()> {
    let mut file = open_store_temp(beside)?;
    if let Err(e) = file
        .write_all(now.as_bytes())
        .and_then(|()| sync.map_or(Ok(()), |sync| sync(&file)))
    {
        let _ = std::fs::remove_file(beside);
        return Err(e);
    }
    Ok(())
}

/// `page` with `file`'s answers; a row's body file is named from the folder `file` is in.
fn with_responses(page: Page, file: &str, text: &str) -> Result<Page, String> {
    let folder = std::path::Path::new(file).parent().map(std::path::Path::to_path_buf);
    page.with_responses(text, move |name| {
        let path = folder.as_deref().map_or_else(|| name.into(), |f| f.join(name));
        wb_core::files::read_capped(&path.to_string_lossy())
    })
}

/// A file the command line names, read once: the page may be opened twice, and a pipe holds its text once.
struct Named<'a> {
    path: &'a str,
    text: Result<String, String>,
}

impl<'a> Named<'a> {
    fn read(path: &'a str) -> Named<'a> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("cannot be read: {e}"));
        Named { path, text }
    }
}

/// What the command line names for the page to hold to.
struct Files<'a> {
    responses: Option<Named<'a>>,
    policy: Option<Named<'a>>,
}

/// The page of `a`'s file with what the command line gives it, but what is live: `kept` is the store's text, or why
/// it could not be read, and `reads` what live servers' listings vouch for. The exit code when it cannot be opened,
/// which has been said.
fn open_page(
    a: &Args,
    gathered: &Gathered,
    c: Option<&'static dyn Backend>,
    kept: Option<&Result<String, String>>,
    files: &Files,
    reads: LiveReads,
    landed: &Landed,
) -> Result<Page, Exit> {
    // `pick` reads the disk, as `wb run` is the one place with a file system
    let page = match kept {
        Some(Ok(text)) => Page::open_live(open_of(gathered), &a.host, Some(text), c, reads),
        Some(Err(why)) => Err(why.clone()),
        None => Page::open_live(open_of(gathered), &a.host, None, c, reads),
    };
    let mut page = page
        .map_err(|why| {
            complain(&format!(
                "`--store {}`: {why}. It was not changed; fix it or name another file.\n",
                a.store.unwrap_or_default()
            ));
            Exit::Target
        })?
        .with_files(wb_core::files::read_capped)
        .with_codecs(crate::pictures::Codecs);
    if let Some(Named { path: file, text }) = &files.responses {
        let read = text.as_ref().map_err(String::clone);
        page = read.and_then(|text| with_responses(page, file, text)).map_err(|why| {
            complain(&format!(
                "`--responses {file}`: {why}. Nothing ran; fix it or name another file.\n"
            ));
            Exit::Target
        })?;
    }
    if let Some(Named { path: file, text }) = &files.policy {
        let read = text.as_ref().map_err(String::clone);
        page = read.and_then(|text| page.with_policy(text)).map_err(|why| {
            complain(&format!(
                "`--policy {file}`: {why}. Nothing ran; fix it or name another file.\n"
            ));
            Exit::Target
        })?;
    }
    if let Some(dir) = a.out {
        let dir = std::path::PathBuf::from(dir);
        // the names this run has written, so a second save of one name is numbered (see `numbered`)
        let taken = std::cell::RefCell::new(std::collections::HashSet::new());
        let written = landed.clone();
        page = page.with_writer(move |name, bytes| save_into(&dir, name, bytes, &taken, &written));
    }
    Ok(page)
}

/// Runs `wb run <args>` and answers the exit code.
pub fn run(args: &[String], host: &dyn Host) -> i32 {
    let a = match parse_args(args) {
        Ok(a) => a,
        Err(why) => {
            complain(&why);
            return Exit::Usage as i32;
        }
    };
    let gathered = match gather(&[a.file], &a.packages, host, "wb run") {
        Ok(g) => g,
        Err(o) => {
            complain(&o.stderr);
            return o.exit as i32;
        }
    };
    match check_gathered(&[a.file], &gathered, host) {
        // a warning is text; with `--json` stdout is JSON lines only, so it goes to stderr
        Ok(warnings) if a.json => complain(&warnings),
        Ok(warnings) => say(&warnings),
        Err(o) => {
            say(&o.stdout);
            complain(&format!(
                "`{}` did not check, so nothing ran. Fix the findings above, then run `wb run` again.\n",
                a.file
            ));
            return o.exit as i32;
        }
    }
    // looked for before anything runs: a run that would fall back is not what was asked for
    let c = match a.c.then(CEngine::discover) {
        // lent to the page's run for as long as the process lives, which is this one command
        Some(Ok(engine)) => Some(&*Box::leak(Box::new(engine)) as &'static dyn Backend),
        Some(Err(why)) => {
            complain(&format!("`--engine c`: {why}\n"));
            return Exit::Env as i32;
        }
        None => None,
    };
    // a store that cannot be read is refused before anything runs, and is not written over
    let store = a.store.map(Store::read);
    // as it is now: the page may be opened again
    let kept = store
        .as_ref()
        .map(|s| s.as_ref().map(|s| s.text.clone()).map_err(String::clone));
    // where the numbered saves land, for the output to name them (see `say_landed`)
    let landed: Landed = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let files = Files {
        responses: a.responses.map(Named::read),
        policy: a.policy.map(Named::read),
    };
    let open = |reads| open_page(&a, &gathered, c, kept.as_ref(), &files, reads, &landed);
    let mut page = match open(LiveReads::default()) {
        Ok(page) => page,
        Err(exit) => return exit as i32,
    };
    let out_dir = a.out.map(std::path::PathBuf::from);
    let mut store = store.and_then(Result::ok);
    // the file is written when what the page keeps differs from what the file held, not from what the page holds
    // now: a run's first instant may have kept a value as it opened
    if let Some(s) = store.as_mut() {
        s.text = wb_base::parse(&s.text).map_or_else(|_| s.text.clone(), |v| format!("{}\n", wb_base::canonical(&v)));
    }
    let store: Shared = store.map(|s| std::rc::Rc::new(std::cell::RefCell::new(s)));
    // looked for before anything runs: what `--live` needs and lacks
    if a.is_live() {
        let writer = keeper(store.clone(), std::fs::File::sync_all);
        let asked = crate::live::Asked {
            origins: &a.live,
            models: a.live_models,
            models_denied: a.host.denied().any(|c| c == wb_host::Capability::Model),
            servers: &a.live_servers,
            tools_denied: a.host.denied().any(|c| c == wb_host::Capability::Tool),
            settings: a.settings,
            most: a.live_most.unwrap_or(MOST_LIVE_REQUESTS),
        };
        page = match crate::live::live_of(&page, &asked, writer) {
            Ok((live, notes)) => {
                for note in notes {
                    complain(&format!("note: {note}\n"));
                }
                // the run judges a server's tools from its opening on, and only now are they listed
                let reads = live.reads();
                if !reads.0.is_empty() {
                    page = match open(reads) {
                        Ok(page) => page,
                        Err(exit) => return exit as i32,
                    };
                }
                page.with_live(live)
            }
            Err((exit, why)) => {
                complain(&format!("{why}. Nothing ran.\n"));
                return exit as i32;
            }
        };
    }
    let out = Out { json: a.json };
    // said before anything is performed: what the opening asked for waits for the first command
    if let Some(uses) = page.uses_note() {
        complain(&format!("note: {uses}\n"));
    }

    let mut failed = false;
    let mut pre = Vec::new();
    let names = page.exec(&Command::new(Verb::Names, &[]).expect("`names` takes no argument"));
    failed |= names.status.failed();
    say(&out.block(&names));
    let mut shorthands: Vec<Result<Block, VerbError>> = Vec::new();
    if a.diagnostics {
        shorthands.push(shorthand(&mut page, Verb::Diagnostics, &[]));
    }
    if a.layouts {
        if a.sizes.is_empty() {
            shorthands.push(shorthand(&mut page, Verb::Layouts, &[]));
        }
        for s in &a.sizes {
            shorthands.push(shorthand(&mut page, Verb::Layouts, &[("size", s)]));
        }
    }
    for s in shorthands {
        match s {
            Ok(b) => pre.push(b),
            Err(e) => {
                complain(&format!("{} {}\n", e.code, e.message));
                return Exit::Usage as i32;
            }
        }
    }
    // a build the engine asked for cannot run is said once, when first seen: at the start or after an edit
    let mut noted = std::collections::BTreeSet::new();
    let mut note_engines = |page: &Page| {
        for note in page.engine_notes() {
            if noted.insert(note.clone()) {
                // with `--json` stdout is JSON lines only
                if a.json {
                    complain(&format!("{note}\n"));
                } else {
                    say(&format!("{note}\n"));
                }
            }
        }
    };
    note_engines(&page);
    let mut book_failed = false;
    if a.book {
        match wb_commands::read_book(host, &wb_commands::book_dir(a.file)) {
            Some(book) => {
                let files = book.files;
                let failures = book_run::run_pages(&files, &|| open_of(&gathered), c, a.json, &say);
                for f in &failures {
                    complain(&f.text());
                }
                book_failed = !failures.is_empty();
            }
            None => {
                complain(
                    "`--book` found no `book/` folder beside the file. Write the book's pages there, then run `wb run` again.\n",
                );
                return Exit::Target as i32;
            }
        }
    }

    let stdin = std::io::stdin();
    let (mut unparsed, mut unwritten, mut failed_any) = (
        false,
        false,
        failed || book_failed || pre.iter().any(|b| b.status.failed()),
    );
    if stdin.is_terminal() {
        for b in &pre {
            say(&out.block(b));
        }
        for (i, raw) in stdin.lock().lines().map_while(Result::ok).enumerate() {
            match parse_line(&raw, Surface::Headless) {
                Ok(None) => {}
                Ok(Some(cmd)) => {
                    let mut b = page.exec(&cmd);
                    failed_any |= b.status.failed();
                    unwritten |= !write_files(std::slice::from_mut(&mut b), out_dir.as_deref());
                    unwritten |= !keep(&store, &page);
                    say(&out.block(&b));
                    say_landed(a.json, &landed);
                    note_engines(&page);
                }
                // an `expect` refused for its arguments is an assertion that failed: a block, exit 1, no usage error
                Err(e) if e.is_assertion_refusal() => {
                    failed_any = true;
                    say(&out.block(&refused_block(i + 1, &raw, &e)));
                }
                Err(e) => {
                    unparsed = true;
                    complain(&refusal(&e, i + 1));
                }
            }
        }
        if let Some(mut b) = page.finish() {
            failed_any |= b.status.failed();
            unwritten |= !write_files(std::slice::from_mut(&mut b), out_dir.as_deref());
            unwritten |= !keep(&store, &page);
            say(&out.block(&b));
            say_landed(a.json, &landed);
        }
    } else {
        let mut script = String::new();
        if let Err(e) = stdin.lock().read_to_string(&mut script) {
            complain(&format!("cannot read stdin: {e}. Send the script as UTF-8 text.\n"));
            return Exit::Target as i32;
        }
        for (i, raw) in script.lines().enumerate() {
            if let Err(e) = parse_line(raw, Surface::Headless)
                && !e.is_assertion_refusal()
            {
                unparsed = true;
                complain(&refusal(&e, i + 1));
            }
        }
        let mut batch = page.run_script(&script);
        let mut blocks = pre;
        blocks.append(&mut batch.blocks);
        blocks.extend(page.finish());
        let mut batch = Batch { blocks };
        failed_any |= batch.failed();
        unwritten |= !write_files(&mut batch.blocks, out_dir.as_deref());
        unwritten |= !keep(&store, &page);
        say(&out.batch(&batch));
        say_landed(a.json, &landed);
    }
    // a request no row answered fails the run: a script that expected one must not pass without it
    if !page.unmatched_requests().is_empty() {
        failed_any = true;
        complain("no row of the response file answered:\n");
        for request in page.unmatched_requests() {
            complain(&format!("  {request}\n"));
        }
    }
    if unparsed {
        Exit::Usage as i32
    } else if unwritten {
        Exit::Target as i32
    } else if failed_any {
        Exit::No as i32
    } else {
        Exit::Ok as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[test]
    fn a_run_that_asks_models_reads_the_real_clock_and_takes_the_live_flags() {
        let args: Vec<String> = [
            "a.bench",
            "--live",
            "models",
            "--settings",
            "s.json",
            "--live-most",
            "2",
        ]
        .map(String::from)
        .to_vec();
        let a = parse_args(&args).expect("arguments");
        assert!(a.live_models && a.live.is_empty());
        assert_ne!(a.host.now_epoch_ms, wb_host::DEFAULT_NOW_EPOCH_MS);
    }

    #[test]
    fn the_file_is_on_the_disk_before_it_takes_the_stores_place_for_a_live_write() {
        let dir = std::env::temp_dir().join(format!("wb-run-sync-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        let path = dir.join("store.json");
        let read = |p: &std::path::Path| std::fs::read_to_string(p).unwrap_or_default();
        let at = path.to_string_lossy().into_owned();
        let store: Shared = Some(Rc::new(RefCell::new(Store::read(&at).expect("read"))));
        // what the new file and the store held at each sync
        let synced: Rc<RefCell<Vec<(String, String)>>> = Rc::default();
        let (into, part, old) = (synced.clone(), dir.join("store.json.part"), path.clone());
        let mut live = keeper(store.clone(), move |_| {
            into.borrow_mut().push((read(&part), read(&old)));
            Ok(())
        });
        live("1").expect("written");
        assert_eq!(*synced.borrow(), [("1".to_string(), String::new())]);
        // unchanged and already on the disk: nothing to do
        live("1").expect("written");
        assert_eq!(synced.borrow().len(), 1);
        // written after a command, with no sync: a live write that depends on it syncs it
        store.as_ref().expect("store").borrow_mut().write("2").expect("written");
        assert_eq!(synced.borrow().len(), 1);
        live("2").expect("written");
        assert_eq!(synced.borrow().last(), Some(&("2".to_string(), "2".to_string())));
        let mut failing = keeper(store, |_| Err(std::io::Error::other("no disk")));
        assert!(failing("3").is_err());
        assert_eq!(read(&path), "2");
        assert!(!dir.join("store.json.part").exists());
        std::fs::remove_dir_all(&dir).expect("remove");
    }
}
