//! `wb bundle`: the single-file page.

use crate::{Exit, Host, Output, shell_word};
use bench_check::{PackageNote, SourceProvider};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;
use wb_bundle::Doc;

pub(crate) const HELP: &str = "\
wb bundle <file.bench>... [--package <folder>]... --out <page.html> [--wasm <core.wasm>]

Writes the single-file page: the page's code, the core (the wasm, gzipped, as base64) and the named
Bench files, in one HTML file that opens from disk (file://) and in a published artifact.
The first file is the one the page opens. Writes only --out. The core is the one this wb holds
(`wb --version` says which); no --wasm is needed.

It checks first, as `wb bench check` does (`wb check` for a file that uses \"workbench\"), over every
file it bundles and the packages they use. An error refuses: the findings are printed, the exit is 1
and nothing is written. Warnings are printed and do not refuse.

--wasm <core.wasm>  use this core instead of the one this wb holds (a wb built without one needs it).

--title <text>      the page's title (the browser tab). Without it, the first file's name without its extension.

--loader            write the CDN loader instead of the single file: --out names an existing folder, and `loader.html`
                    (a short page: each file inline as plain text in its own <script type=\"text/plain\" data-wb-doc=\"path\">
                    element, no escaping; a file holding a carriage return or a NUL rides it as base64 instead, one holding `</script` or `<!--` is refused; two <script src> tags pinned to this release's version of the npm
                    package @bensyverson/wb) goes into it beside the package's files (package.json, page.js, core.js: the
                    page's code and the core as a base64 script). The package must be published at that exact
                    version for the loader to run; `npm publish` in the folder does it.

--allow-errors      skip the check and write the page anyway; it shows its own diagnostics.

--book <folder>     the book to carry: its .md pages and .json logs, as `book/<file>` in the page. Without it the
                    `book/` folder beside the first file is carried, when there is one. The book is checked
                    with the files (every link resolved; see `wb help codes M`): a book error refuses.

--package <folder>  a package the first file uses: its wb-package.json and every file it lists,
                    opened beside the Program (a workbench file's parts). Repeat for each.
                    A package a file uses and no --package names is found as `wb check` finds it:
                    `packages/<name>/` in the first file's folder or the first folder above it with
                    one; the kit's own (view, units, workbench, shade, host) need none. One that is not
                    found is refused, with where it looked.

A core of your own is built with `cargo build --release --target wasm32-unknown-unknown -p wb-wasm`;
the file is target/wasm32-unknown-unknown/release/wb_wasm.wasm.

example
  wb bundle optics.bench --out page.html
";

/// The first bytes of every wasm module: a core without them (empty, truncated to nothing, some other file) is no page's core.
const WASM_MAGIC: &[u8] = b"\0asm";

/// What a `wb` built before the core says when `wb bundle` has no `--wasm`: the build order, and the way out.
pub(crate) const NO_CORE: &str = "this `wb` was built without the wasm core, and no --wasm was given. Build the core first: `cargo build --release --target wasm32-unknown-unknown -p wb-wasm`, then rebuild `wb` (`cargo build --release -p wb-cli`), or pass --wasm <core.wasm>.\n";

pub(crate) const USAGE: &str =
    "usage: wb bundle <file.bench>... --out <page.html> [--wasm <core.wasm>]. See `wb bundle --help`.\n";

pub(crate) fn run(args: &[&str], host: &dyn Host) -> Output {
    let mut files: Vec<&str> = Vec::new();
    let mut packages: Vec<&str> = Vec::new();
    let (mut allow_errors, mut loader) = (false, false);
    let (mut wasm, mut out_path, mut title, mut book_folder) = (None, None, None, None);
    let mut it = args.iter().copied();
    while let Some(a) = it.next() {
        match a {
            "--help" | "-h" => return Output::ok(HELP),
            "--allow-errors" => allow_errors = true,
            "--loader" => loader = true,
            "--wasm" => match it.next() {
                Some(w) => wasm = Some(w),
                None => return Output::usage(format!("`--wasm` needs a file. {USAGE}")),
            },
            "--out" => out_path = it.next(),
            "--title" => match it.next() {
                Some(t) => title = Some(t),
                None => return Output::usage(format!("`--title` needs the text of the page's title. {USAGE}")),
            },
            "--book" => match it.next() {
                Some(dir) => book_folder = Some(dir),
                None => return Output::usage(format!("`--book` needs a folder. {USAGE}")),
            },
            "--package" => match it.next() {
                Some(dir) => packages.push(dir),
                None => return Output::usage(format!("`--package` needs a folder. {USAGE}")),
            },
            f if f.starts_with("--") => {
                return Output::usage(format!("`{f}` is not a flag of `wb bundle`. See `wb bundle --help`.\n"));
            }
            w => files.push(w),
        }
    }
    let Some(out_path) = out_path else {
        return Output::usage(format!("`wb bundle` needs --out. {USAGE}"));
    };
    if files.is_empty() {
        return Output::usage(USAGE);
    }
    let bytes: Vec<u8> = match wasm {
        Some(wasm) => match host.read_bytes(wasm) {
            Ok(b) => b,
            Err(e) => {
                return Output::fail(
                    Exit::Target,
                    format!(
                        "cannot read `{wasm}`: {e}. Build it with `cargo build --release --target wasm32-unknown-unknown -p wb-wasm`, or leave --wasm out to use the core this wb holds.\n"
                    ),
                );
            }
        },
        None => match host.embedded_core() {
            Some(core) => core.bytes.to_vec(),
            None => return Output::fail(Exit::Env, NO_CORE.to_owned()),
        },
    };
    if !bytes.starts_with(WASM_MAGIC) {
        let what = wasm.map_or("the core this wb holds".to_owned(), |w| format!("`{w}`"));
        return Output::fail(
            Exit::Target,
            format!(
                "{what} is not a wasm module ({} bytes, no `\\0asm` header), so the page would not start. Nothing was written. Build the core with `cargo build --release --target wasm32-unknown-unknown -p wb-wasm`.\n",
                bytes.len()
            ),
        );
    }
    let Gathered {
        texts,
        packages: package_files,
        warnings: skipped,
        links,
    } = match gather(&files, &packages, host, "wb bundle") {
        Ok(g) => g,
        Err(o) => return o,
    };
    // The book: the named folder, else `book/` beside the first file; a named one must be there.
    let entry_book_dir = crate::book_check::book_dir(files[0]);
    let book_dir = book_folder.map_or_else(|| entry_book_dir.clone(), str::to_owned);
    let book_files = match (crate::book_check::read_book(host, &book_dir), book_folder) {
        (Some(f), _) => f,
        (None, Some(dir)) => {
            return Output::fail(
                Exit::Target,
                format!("cannot read the book folder `{dir}`. Check the path, then run `wb bundle` again.\n"),
            );
        }
        (None, None) => crate::book_check::BookFiles {
            files: Vec::new(),
            unreadable: Vec::new(),
        },
    };
    let mut notes = Output::ok("");
    // What the Program uses of its place, which an artifact host must be told (`[host.by-use]`).
    // `None`: not known, so no declaration is printed (a short one would leave a capability out)
    let uses: Option<Uses>;
    if allow_errors {
        notes.stderr = "--allow-errors: the files were not checked; the page shows its own diagnostics.\n".to_owned();
        // checked here only for what they use: a file with errors says nothing sure of that
        let book = book_folder.map(|dir| (entry_book_dir.as_str(), dir));
        match check_all(&files, &package_files, book, host) {
            Ok((_, found)) => uses = Some(found),
            Err(_) => {
                uses = None;
                notes.stderr.push_str(
                    "--allow-errors: a file does not check, so there is no artifact declaration: what the page uses is not known. Fix the findings (`wb check`) and bundle again before publishing it.\n",
                );
            }
        }
        for f in book_files.findings() {
            notes
                .stderr
                .push_str(&format!("{} {} {}: {}\n", f.path, f.code, f.message, f.fix));
        }
    } else {
        // `--book` stands in for the `book/` beside the first file, so the check reads (and only reads) the one carried
        let book = book_folder.map(|dir| (entry_book_dir.as_str(), dir));
        match check_all(&files, &package_files, book, host) {
            Ok((printed, found)) => {
                notes.stdout = printed;
                uses = Some(found);
            }
            Err(o) => return o,
        }
    }
    notes.stdout.push_str(&skipped.concat());
    let mut docs: Vec<Doc> = texts
        .iter()
        .map(|(name, text)| Doc::of_text(name, text, None))
        .collect();
    docs.extend(package_files.iter().map(|(label, name, bytes)| Doc {
        name,
        bytes,
        package: Some(label),
    }));
    let book: Vec<Doc> = book_files
        .files
        .iter()
        .map(|(name, text)| Doc::of_text(name, text, None))
        .collect();
    notes.stderr.extend(links.iter().map(SkippedLink::line));
    let skipped_links: Vec<(String, String)> = links.iter().map(|l| (l.package.clone(), l.path.clone())).collect();
    let notices = wb_bundle::notices_of_docs(&docs, &skipped_links);
    if notices.belongs_in_a_page() {
        for line in crate::package_notices::warning_lines(&notices) {
            notes.stderr.push_str(&line);
            notes.stderr.push('\n');
        }
        notes.stdout.push_str(&format!(
            "the page carries the notices of its packages (`{}` prints them)\n",
            wb_package::visible(&notices_command(&files, &packages))
        ));
    }
    if loader {
        let mut o = write_loader(out_path, &bytes, &docs, &book, title, &skipped_links, notes, host);
        if o.exit == Exit::Ok {
            o.stdout.push_str(&declaration_line(uses.as_ref()));
        }
        return o;
    }
    let page = wb_bundle::build_skipping(&bytes, &docs, &book, title, &skipped_links);
    match host.write_file(out_path, page.as_bytes()) {
        Ok(()) => {
            notes.stdout.push_str(&format!(
                "wrote {out_path} ({} bytes: core {} bytes, {} file{}{})\n",
                page.len(),
                bytes.len(),
                docs.len(),
                if docs.len() == 1 { "" } else { "s" },
                if book.is_empty() {
                    String::new()
                } else {
                    format!(", {} in the book", book.len())
                }
            ));
            notes.stdout.push_str(&size_warning(page.len(), false));
            notes.stdout.push_str(&declaration_line(uses.as_ref()));
            notes
        }
        Err(e) => Output::fail(
            Exit::Target,
            format!("cannot write `{out_path}`: {e}. Check the folder exists and is writable.\n"),
        ),
    }
}

/// The `wb package notices` call that reports what this bundle's page holds, to paste in a shell.
fn notices_command(files: &[&str], packages: &[&str]) -> String {
    let mut words = vec!["wb package notices".to_string()];
    words.extend(files.iter().map(|f| shell_word(f)));
    words.extend(packages.iter().map(|p| format!("--package {}", shell_word(p))));
    words.join(" ")
}

/// The K027 warning, when a page is over the cap a published artifact holds: the page is still written, but the publish
/// would refuse it. "" when the page fits.
fn size_warning(page_len: usize, loader: bool) -> String {
    if page_len <= wb_bundle::ARTIFACT_CAP {
        return String::new();
    }
    let way_out = if loader {
        "Cut the package's files or the book"
    } else {
        "Cut the core or the package's files, or write the loader page (`--loader`), which fetches the core instead of holding it"
    };
    format!(
        "the page is {page_len} bytes, over the 16 MiB a published artifact holds: it is written, but a publish refuses it. {way_out} (K027, `wb help K027`)\n"
    )
}

/// What the Programs of the bundled files use of their place.
#[derive(Default)]
struct Uses {
    set: wb_host::CapabilitySet,
    /// A `Model` constant asks for web search, which an artifact host must be told beside `sample`.
    searches: bool,
    /// The destinations of the built files, for what a `Model` is refused in.
    destinations: Vec<wb_base::Value>,
    /// The tools an artifact host must be told the page calls: each server's, by name.
    tools: BTreeMap<String, BTreeSet<String>>,
    /// The tools a page's caller always refuses, `server name` each: none is declared.
    undeclared: BTreeSet<String>,
}

impl Uses {
    fn add(&mut self, ck: &bench_check::Checked) {
        let found = wb_host::uses_of_entry(ck);
        // the constants are built only where a Program asks: a file that does not build searches nothing
        let (asks, calls) = (
            found.contains(wb_host::Capability::Model),
            found.contains(wb_host::Capability::Tool),
        );
        if (asks || calls)
            && let Ok(built) = bench_eval::Program::build(ck, Default::default())
        {
            let destinations = wb_run::destinations(ck, &built.program);
            self.searches |= wb_host::ask::model_scopes(&destinations).iter().any(|m| m.search);
            if calls {
                for tool in wb_host::tool::tool_scopes(&destinations) {
                    if wb_host::caller::refuses(wb_host::Place::Artifact, &tool.server, &tool.name) {
                        let named = format!("{} {}", tool.server, tool.name);
                        self.undeclared.insert(wb_host::line(&named));
                    } else {
                        self.tools.entry(tool.server).or_default().insert(tool.name);
                    }
                }
            }
            self.destinations.extend(destinations);
        }
        self.set.extend(&found);
    }
}

/// What the places a page runs in refuse of `uses`, then the `artifact declaration:` line: the JSON an artifact host's `declare_capabilities` needs for a page whose Programs
/// use `uses` (bench/HOST.md `[host.by-use]`).
fn declaration_line(uses: Option<&Uses>) -> String {
    let Some(uses) = uses else {
        return String::new();
    };
    let undeclared = uses.undeclared.iter();
    let undeclared: String = undeclared
        .map(|tool| format!("not declared, as no page may call it: {tool}\n"))
        .collect();
    let refused: String = wb_host::places(&uses.set, &uses.destinations)
        .page_lines()
        .iter()
        .map(|line| format!("{line}\n"))
        .collect();
    format!(
        "{refused}{undeclared}artifact declaration: {}\n",
        wb_host::json_escaped(&wb_bundle::declaration_with_tools(
            &wb_bundle::capabilities(&uses.set, uses.searches),
            &uses.tools
        ))
    )
}

/// The page `--loader` writes, in the `--out` folder beside the package's files.
const LOADER_FILE: &str = "loader.html";

/// `wb bundle --loader`: the loader page and the npm package's files, flat in the `--out` folder (it must exist, as every
/// `--out` folder must). The package's `files` list keeps `loader.html` out of an `npm publish` run in that folder.
#[allow(clippy::too_many_arguments)]
fn write_loader(
    dir: &str,
    wasm: &[u8],
    docs: &[Doc],
    book: &[Doc],
    title: Option<&str>,
    skipped: &[(String, String)],
    mut notes: Output,
    host: &dyn Host,
) -> Output {
    use wb_bundle::loader;
    let dir = dir.trim_end_matches('/');
    let page = match loader::page_skipping(docs, book, title, skipped) {
        Ok(p) => p,
        Err(why) => return Output::fail(Exit::No, format!("refusing to write the loader: {why}")),
    };
    let mut files = vec![(LOADER_FILE, page.clone().into_bytes())];
    files.extend(loader::package(wasm).into_iter().map(|f| (f.name, f.text.into_bytes())));
    for (name, bytes) in &files {
        let path = format!("{dir}/{name}");
        if let Err(e) = host.write_file(&path, bytes) {
            return Output::fail(
                Exit::Target,
                format!("cannot write `{path}`: {e}. Check that --out names a folder that exists and is writable.\n"),
            );
        }
    }
    let spec = format!("{}@{}", loader::PACKAGE_NAME, loader::PACKAGE_VERSION);
    notes.stdout.push_str(&format!(
        "wrote {dir}/{LOADER_FILE} ({} bytes, {} file{}{}), pinned to {spec}\n",
        page.len(),
        docs.len(),
        if docs.len() == 1 { "" } else { "s" },
        if book.is_empty() {
            String::new()
        } else {
            format!(", {} in the book", book.len())
        }
    ));
    notes.stdout.push_str(&format!(
        "wrote the package {spec} in {dir}: {} (core {} bytes). The page works once that exact version is published to npm (`npm publish` in {dir}).\n",
        files[1..].iter().map(|(n, _)| *n).collect::<Vec<_>>().join(", "),
        wasm.len()
    ));
    notes.stdout.push_str(&size_warning(page.len(), true));
    notes
}

/// A file of a package: its label, its path in the package and its bytes (a module is UTF-8 text; a picture the manifest
/// lists is not).
pub type PackageFile = (String, String, Vec<u8>);

/// The files a page carries: the Program files by name and text, and each package's files as (label, path, bytes),
/// plus a line per package file the commands skipped (a non-text file the manifest does not list, K024).
pub struct Gathered {
    pub texts: Vec<(String, String)>,
    pub packages: Vec<PackageFile>,
    pub warnings: Vec<String>,
    pub links: Vec<SkippedLink>,
}

/// A link in a package folder, which was read past.
pub struct SkippedLink {
    pub package: String,
    /// The folder as the command found it.
    pub dir: String,
    /// The link, relative to the folder.
    pub path: String,
}

impl SkippedLink {
    /// The line a verb says of it on stderr.
    pub(crate) fn line(&self) -> String {
        let at = wb_package::visible(&format!("{}/{}", self.dir, self.path));
        format!("skipped {at}: a link, which is not read, so nothing behind it is in the page or its notices\n")
    }
}

/// What reading package folders has to say besides their documents.
#[derive(Default)]
struct Said {
    warnings: Vec<String>,
    links: Vec<SkippedLink>,
}

/// Reads `files` and the packages they use (the named `package_dirs`, then every `packages/<name>/` found as `wb check`
/// finds them), exactly as `wb bundle` carries them; `wb run` opens the same set. An unreadable file or a package not
/// found is a refusal (exit 4) whose advice says to run `command` again. A package file that is not UTF-8 text and that
/// the manifest does not list is skipped with a line in `Gathered::warnings` (K024); one it lists travels as bytes.
pub fn gather(files: &[&str], package_dirs: &[&str], host: &dyn Host, command: &str) -> Result<Gathered, Output> {
    gather_as(files, package_dirs, host, command, Reading::Carry)
}

/// What the packages are read for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reading {
    /// To carry in a page: each manifest rehashed and valid.
    Carry,
    /// To report on: whole or nothing, so anything that could hide a package or a license text stops the read; a
    /// manifest the report can warn about is read all the same.
    Report,
}

pub(crate) fn gather_as(
    files: &[&str],
    package_dirs: &[&str],
    host: &dyn Host,
    command: &str,
    reading: Reading,
) -> Result<Gathered, Output> {
    let mut texts = Vec::new();
    for f in files {
        match host.read_entry(f) {
            Ok(t) => texts.push((file_name(f), t)),
            Err(e) => {
                return Err(Output::fail(
                    Exit::Target,
                    format!("cannot read `{f}`: {e}. Check the path, then run `{command}` again.\n"),
                ));
            }
        }
    }
    let mut packages: Vec<PackageFile> = Vec::new();
    let mut said = Said::default();
    for dir in package_dirs {
        let found = read_package(dir, host, command, reading, &mut said)?;
        hold(&mut packages, found, command)?;
    }
    let programs = files
        .iter()
        .zip(&texts)
        .map(|(path, (_, text))| ((*path).to_owned(), text.clone()))
        .collect();
    // the package search starts beside the first file, else the first folder
    let anchor = files.first().map(|f| (*f).to_owned()).or_else(|| {
        package_dirs
            .first()
            .map(|d| format!("{d}/{}", wb_package::MANIFEST_PATH))
    });
    if let Some(anchor) = anchor {
        carry_found_packages(&anchor, programs, &mut packages, &mut said, host, command, reading)?;
    }
    Ok(Gathered {
        texts,
        packages,
        warnings: said.warnings,
        links: said.links,
    })
}

/// Adds one folder's documents to those held. Two folders of one name would merge into one package that is neither,
/// and drop one's license from the notices: the same documents are held once, different ones refused.
fn hold(packages: &mut Vec<PackageFile>, found: Vec<PackageFile>, command: &str) -> Result<(), Output> {
    let Some((label, _, _)) = found.first() else {
        return Ok(());
    };
    let held: Vec<&PackageFile> = packages.iter().filter(|(l, _, _)| l == label).collect();
    if held.is_empty() {
        packages.extend(found);
    } else if !held.iter().copied().eq(found.iter()) {
        return Err(Output::fail(
            Exit::Target,
            format!(
                "two folders hold a package named `{label}`, and one name finds one package. Keep one of them under that name, then run `{command}` again.\n"
            ),
        ));
    }
    Ok(())
}

/// The check `wb bundle` runs over what it gathered (`wb bench check` per file, `wb check` for one that uses
/// `"workbench"`): warnings come back as text to print; an error is the refusal, its findings on stdout and exit 1.
pub fn check_gathered(files: &[&str], gathered: &Gathered, host: &dyn Host) -> Result<String, Output> {
    check_all(files, &gathered.packages, None, host).map(|(printed, _)| printed)
}

/// A text whose `use`s are still to be followed.
struct Pending {
    /// A Program file's path (its file imports are followed from it), or a package module's name.
    from: String,
    text: String,
    program: bool,
    /// Whether a report must be able to read it: a refusal module is not expected to parse.
    required: bool,
}

/// The `.bench` files of a package's documents.
fn modules_of(docs: &[PackageFile]) -> Vec<Pending> {
    let listed = docs
        .iter()
        .find(|(_, name, _)| name == wb_package::MANIFEST_PATH)
        .and_then(|(_, _, b)| std::str::from_utf8(b).ok())
        .and_then(|t| wb_package::manifest_from(t, wb_package::PackageSource::Authored).ok())
        .map(|(m, _)| m.modules)
        .unwrap_or_default();
    docs.iter()
        .filter(|(_, name, _)| name.ends_with(".bench"))
        .map(|(label, name, bytes)| Pending {
            from: format!("{label}/{name}"),
            text: String::from_utf8_lossy(bytes).into_owned(),
            program: false,
            required: listed.contains(name),
        })
        .collect()
}

/// `specifier` as written in the file at `from`: beside it, `.` and `..` resolved as the checker does.
fn beside(from: &str, specifier: &str) -> String {
    let mut parts: Vec<&str> = from.split('/').collect();
    parts.pop();
    for s in specifier.split('/') {
        match s {
            "." => {}
            ".." if parts.last().is_some_and(|p| !p.is_empty() && *p != "..") => {
                parts.pop();
            }
            s => parts.push(s),
        }
    }
    parts.join("/")
}

/// Every package a bundled file, a file it imports or a carried package `use`s that no `--package` named and the kit
/// does not hold: found as `wb check` finds it (`packages/<name>/` in the first file's folder or the first folder above
/// it with one) and carried along, or refused with where it looked. A page opened on a lone file would otherwise say
/// A005.
fn carry_found_packages(
    anchor: &str,
    programs: Vec<(String, String)>,
    package_files: &mut Vec<PackageFile>,
    said: &mut Said,
    host: &dyn Host,
    command: &str,
    reading: Reading,
) -> Result<(), Output> {
    // the search starts at the folder of the file the page opens, which the host remembers as the last it read
    let _ = host.read_entry(anchor);
    let stop = |why: String| {
        Output::fail(
            Exit::Target,
            format!(
                "{}\n",
                wb_package::visible(&format!("{why}, then run `{command}` again."))
            ),
        )
    };
    let mut carried: HashSet<String> = package_files.iter().map(|(label, _, _)| label.clone()).collect();
    let mut seen: HashSet<String> = programs.iter().map(|(path, _)| path.clone()).collect();
    let mut pending: Vec<Pending> = programs
        .into_iter()
        .map(|(from, text)| Pending {
            from,
            text,
            program: true,
            required: true,
        })
        .collect();
    pending.extend(modules_of(package_files));
    while let Some(p) = pending.pop() {
        let parsed = bench_syntax::parse(&p.text);
        if reading == Reading::Report && p.required && !parsed.ok() {
            return Err(stop(format!(
                "no report: `{}` does not parse, so the packages it uses are not all known. Fix it (`wb check`)",
                p.from
            )));
        }
        for u in &parsed.file.uses {
            if u.is_file {
                // a package's own files are all carried with it
                if !p.program {
                    continue;
                }
                let path = beside(&p.from, &u.path);
                if !seen.insert(path.clone()) {
                    continue;
                }
                match host.file(&path) {
                    Some(text) => pending.push(Pending {
                        from: path,
                        text,
                        program: true,
                        required: true,
                    }),
                    None if reading == Reading::Report => {
                        return Err(stop(format!(
                            "no report: `{}` imports `{path}`, which cannot be read. Fix the path",
                            p.from
                        )));
                    }
                    None => {}
                }
                continue;
            }
            if bench_check::is_builtin_package(&u.path) || carried.contains(&u.path) {
                continue;
            }
            let Some(dir) = host.package_dir(&u.path) else {
                return Err(Output::fail(
                    Exit::Target,
                    format!(
                        "`{from}` uses the package `{name}`, and no `packages/{name}/` folder is in the folder of `{anchor}` or above it. Make the folder, or name it with `--package <folder>`.\n",
                        from = file_name(&p.from),
                        name = u.path
                    ),
                ));
            };
            let found = read_package(&dir, host, command, reading, said)?;
            carried.insert(u.path.clone());
            pending.extend(modules_of(&found));
            hold(package_files, found, command)?;
        }
    }
    Ok(())
}

/// One package folder's documents, and the links read past: each is said, and a report stops at a license file that
/// is one, since its text is the thing the report is for.
fn read_package(
    dir: &str,
    host: &dyn Host,
    command: &str,
    reading: Reading,
    said: &mut Said,
) -> Result<Vec<PackageFile>, Output> {
    let links = host.links_in(dir);
    if reading == Reading::Report
        && let Some(l) = links.iter().find(|l| wb_package::link_hides_license(&l.path, l.folder))
    {
        let link = wb_package::visible(&format!("{dir}/{}", l.path));
        return Err(Output::fail(
            Exit::Target,
            format!(
                "no report: `{link}` is a link, which is not read, so its license text would be left out. Put the files themselves in the folder, then run `{command}` again.\n"
            ),
        ));
    }
    let found = match reading {
        Reading::Carry => package_docs(dir, host, command, &mut said.warnings),
        Reading::Report => report_docs(dir, host, command, &mut said.warnings),
    }?;
    if let Some((package, _, _)) = found.first() {
        for l in links {
            if !said.links.iter().any(|s| s.package == *package && s.path == l.path) {
                said.links.push(SkippedLink {
                    package: package.clone(),
                    dir: dir.to_owned(),
                    path: l.path,
                });
            }
        }
    }
    Ok(found)
}

/// A package folder's documents as a report reads them: every file the page would carry, the manifest as it is.
fn report_docs(
    dir: &str,
    host: &dyn Host,
    command: &str,
    warnings: &mut Vec<String>,
) -> Result<Vec<PackageFile>, Output> {
    let stop = |why: String| {
        Output::fail(
            Exit::Target,
            format!(
                "{}\n",
                wb_package::visible(&format!("no report: {why}, then run `{command}` again."))
            ),
        )
    };
    let folder = host
        .read_folder(dir)
        .map_err(|e| stop(format!("cannot read the package folder `{dir}`: {e}. Check it")))?;
    let (files, skipped) = crate::package_hash::carried_files(&folder);
    warnings.extend(skipped.iter().map(|p| {
        let path = wb_package::visible(&format!("{dir}/{p}"));
        format!("skipped {path}: not UTF-8 text and not listed in wb-package.json (K024)\n")
    }));
    let manifest = files
        .get(wb_package::MANIFEST_PATH)
        .ok_or_else(|| stop(format!("`{dir}` has no wb-package.json. Give a package's folder")))?;
    let text = std::str::from_utf8(manifest)
        .map_err(|_| stop(format!("`{dir}/wb-package.json` is not UTF-8 text. Save it as UTF-8")))?;
    let (m, _) = wb_package::manifest_from(text, wb_package::PackageSource::Authored).map_err(|e| {
        let found: Vec<String> = e.iter().map(|d| format!("{} {}", d.code, d.message)).collect();
        stop(format!(
            "`{dir}/wb-package.json`: {}. Fix the manifest",
            found.join("; ")
        ))
    })?;
    let mut out = vec![(m.name.clone(), wb_package::MANIFEST_PATH.to_owned(), manifest.clone())];
    out.extend(
        files
            .iter()
            .filter(|(p, _)| p.as_str() != wb_package::MANIFEST_PATH && !wb_package::paths::is_dot_path(p))
            .map(|(p, b)| (m.name.clone(), p.clone(), b.clone())),
    );
    Ok(out)
}

/// The last path component, as the page names the document.
fn file_name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map_or_else(|| path.to_string(), |n| n.to_string_lossy().into_owned())
}

/// A package folder's documents: its manifest, then every text file the manifest lists, each as (label, path,
/// text). The label is the manifest's name, which `use <name>` finds. A file that is not UTF-8 text is skipped
/// with a line in `warnings` (K024), so the page never carries one.
fn package_docs(
    dir: &str,
    host: &dyn Host,
    command: &str,
    warnings: &mut Vec<String>,
) -> Result<Vec<PackageFile>, Output> {
    package_docs_inner(dir, host, command, warnings).map_err(|mut o| {
        // what was skipped so far is still said: a refusal returns before the bundle prints its warnings
        o.stderr = format!("{}{}", warnings.concat(), o.stderr);
        o
    })
}

fn package_docs_inner(
    dir: &str,
    host: &dyn Host,
    command: &str,
    warnings: &mut Vec<String>,
) -> Result<Vec<PackageFile>, Output> {
    let unreadable = |path: &str, e: &str| {
        Output::fail(
            Exit::Target,
            format!("cannot read `{path}`: {e}. Check that `{dir}` is a package folder, then run `{command}` again.\n"),
        )
    };
    let manifest_path = format!("{dir}/{}", wb_package::MANIFEST_PATH);
    // The folder's own files, not the manifest's list of them: the hashes are written fresh (below), so a package
    // its author edited and never rehashed still bundles, whole.
    let folder = host.read_folder(dir).map_err(|e| unreadable(dir, &e))?;
    let (files, skipped) = crate::package_hash::carried_files(&folder);
    for p in &skipped {
        let path = wb_package::visible(&format!("{dir}/{p}"));
        warnings.push(format!(
            "skipped {path}: not UTF-8 text and not listed in wb-package.json, so it is no part of the package (K024)\n"
        ));
    }
    // A module that is not text is the one K007 finding, as every tool words it, before the manifest is read.
    let mut bad: Vec<&String> = files
        .iter()
        .filter(|(p, b)| wb_package::paths::is_module_path(p) && std::str::from_utf8(b).is_err())
        .map(|(p, _)| p)
        .collect();
    bad.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    if let Some(p) = bad.first() {
        let d = wb_package::not_utf8_module(p);
        return Err(Output::fail(
            Exit::Target,
            format!(
                "{dir}/{p}: {} {}. {}, then run `{command}` again.\n",
                d.code, d.message, d.fix
            ),
        ));
    }
    let old = files
        .get(wb_package::MANIFEST_PATH)
        .ok_or_else(|| unreadable(&manifest_path, "the folder has no wb-package.json"))?;
    let old = String::from_utf8(old.clone()).map_err(|_| unreadable(&manifest_path, "it is not UTF-8 text"))?;
    let manifest = crate::package_hash::hashed_manifest(&old, &files)
        .ok_or_else(|| unreadable(&manifest_path, "it is not a JSON object"))?;
    let checked = |text: &str| {
        wb_package::check_manifest(text).map_err(|e| {
            let found: Vec<String> = e.iter().map(|d| format!("{} {}", d.code, d.message)).collect();
            unreadable(&manifest_path, &found.join("; "))
        })
    };
    // judged on what the folder holds: a declared license whose texts are all gone is refused here
    let m = checked(&manifest)?;
    // a license file the folder lost stays listed, so the page's report warns of it as `wb package notices` does
    let manifest = crate::package_hash::hashed_manifest_listing_lost_licenses(&old, &files)
        .ok_or_else(|| unreadable(&manifest_path, "it is not a JSON object"))?;
    checked(&manifest)?;
    let mut out = vec![(
        m.name.clone(),
        wb_package::MANIFEST_PATH.to_owned(),
        manifest.into_bytes(),
    )];
    let mut paths: Vec<&String> = m.files.keys().collect();
    paths.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    for path in paths {
        let bytes = files.get(path.as_str()).expect("hashed from the folder's own files");
        out.push((m.name.clone(), path.clone(), bytes.clone()));
    }
    Ok(out)
}

/// The host with the bundle's own packages laid over it, so the check reads what the page will hold (a `--package`
/// folder is no `packages/<name>/` the host would find).
struct Bundled<'a> {
    host: &'a dyn Host,
    /// A folder the check reads as another: (the `book/` beside the entry, the one `--book` names).
    book: Option<(&'a str, &'a str)>,
    /// Per package name, its `.bench` modules as (path, text).
    modules: HashMap<String, Vec<(String, String)>>,
}

impl SourceProvider for Bundled<'_> {
    fn file(&self, path: &str) -> Option<String> {
        self.host.file(path)
    }
    fn package(&self, name: &str) -> Option<String> {
        self.host.package(name)
    }
    fn package_paths(&self, name: &str) -> Option<Vec<String>> {
        match self.modules.get(name) {
            Some(m) => Some(m.iter().map(|(p, _)| p.clone()).collect()),
            None => self.host.package_paths(name),
        }
    }
    fn package_file(&self, name: &str, path: &str) -> Option<String> {
        match self.modules.get(name) {
            Some(m) => m.iter().find(|(p, _)| p == path).map(|(_, t)| t.clone()),
            None => self.host.package_file(name, path),
        }
    }
    fn data_file(&self, package: Option<&str>, path: &str) -> Option<&[u8]> {
        self.host.data_file(package, path)
    }
    fn data_glob(&self, package: Option<&str>, pattern: &str) -> Option<Vec<String>> {
        self.host.data_glob(package, pattern)
    }
    fn package_notes(&self, name: &str) -> Vec<PackageNote> {
        if self.modules.contains_key(name) {
            Vec::new()
        } else {
            self.host.package_notes(name)
        }
    }
}

impl Host for Bundled<'_> {
    fn read_entry(&self, path: &str) -> Result<String, String> {
        self.host.read_entry(path)
    }
    fn read_bytes(&self, path: &str) -> Result<Vec<u8>, String> {
        self.host.read_bytes(path)
    }
    fn read_folder(&self, dir: &str) -> Result<wb_package::Files, String> {
        match self.book {
            Some((beside, named)) if dir == beside => self.host.read_folder(named),
            _ => self.host.read_folder(dir),
        }
    }
    fn lists_folders(&self) -> bool {
        self.host.lists_folders()
    }
    fn package_dir(&self, name: &str) -> Option<String> {
        self.host.package_dir(name)
    }
    fn write_file(&self, path: &str, bytes: &[u8]) -> Result<(), String> {
        self.host.write_file(path, bytes)
    }
    fn compiler(&self) -> Option<&std::cell::RefCell<bench_wasm::engine::Compiler>> {
        self.host.compiler()
    }
}

/// The check of every bundled file, as `wb bench check` runs it (`wb check` for a file that uses `"workbench"`); the
/// packages are checked through the files that use them. Warnings come back as text to print; an error refuses (exit 1).
fn check_all(
    files: &[&str],
    package_files: &[PackageFile],
    book: Option<(&str, &str)>,
    host: &dyn Host,
) -> Result<(String, Uses), Output> {
    let mut uses = Uses::default();
    // What `use <name>` finds is the manifest's `modules`, not every `.bench` it lists (examples, refusals).
    let mut modules: HashMap<String, Vec<(String, String)>> = HashMap::new();
    for (label, name, bytes) in package_files {
        if name != wb_package::MANIFEST_PATH {
            continue;
        }
        let Ok(m) = std::str::from_utf8(bytes)
            .map_err(|_| ())
            .and_then(|t| wb_package::check_manifest(t).map_err(|_| ()))
        else {
            continue;
        };
        let held = |path: &String| {
            package_files
                .iter()
                .find(|(l, n, _)| l == label && n == path)
                .map(|(_, n, t)| (n.clone(), String::from_utf8_lossy(t).into_owned()))
        };
        modules.insert(label.clone(), m.modules.iter().filter_map(held).collect());
    }
    let bundled = Bundled { host, book, modules };
    let (mut printed, mut rows, mut bad) = (String::new(), String::new(), 0);
    for f in files {
        // `read_entry` also tells the host which folder to search for `packages/<name>/`
        let text = bundled.read_entry(f).unwrap_or_default();
        uses.add(&bench_check::check(f, &text, &bundled));
        let uses_workbench = bench_syntax::parse(&text)
            .file
            .uses
            .iter()
            .any(|u| !u.is_file && u.path == "workbench");
        let o = if uses_workbench {
            crate::wb_check::check_verb(&[f], &bundled)
        } else {
            crate::bench::check_verb(&[f], &bundled)
        };
        if o.exit != Exit::Ok {
            bad += 1;
            rows.push_str(&o.stdout);
        } else if o.stdout != format!("ok {f}\n") && (!uses_workbench || o.stdout.contains("warning")) {
            printed.push_str(&o.stdout);
        }
    }
    if bad == 0 {
        return Ok((printed, uses));
    }
    Err(Output {
        stdout: rows,
        stderr: format!(
            "refusing to bundle: {bad} file{} did not check. Fix the findings above, or pass `--allow-errors` to write the page anyway.\n",
            if bad == 1 { "" } else { "s" }
        ),
        exit: Exit::No,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A host with no files and no core: what a page's host or a `wb` built before the core is.
    struct Bare;
    impl SourceProvider for Bare {
        fn file(&self, _: &str) -> Option<String> {
            None
        }
        fn package(&self, _: &str) -> Option<String> {
            None
        }
    }
    impl Host for Bare {
        fn read_entry(&self, _: &str) -> Result<String, String> {
            Ok("bench 1\n".to_owned())
        }
        fn read_bytes(&self, p: &str) -> Result<Vec<u8>, String> {
            Err(format!("no {p}"))
        }
        fn write_file(&self, _: &str, _: &[u8]) -> Result<(), String> {
            Ok(())
        }
    }

    #[test]
    fn no_wasm_and_no_embedded_core_is_an_environment_error_that_says_how_to_build_one() {
        let o = run(&["a.bench", "--out", "p.html"], &Bare);
        assert_eq!(o.exit, Exit::Env);
        assert!(o.stdout.is_empty());
        assert!(
            o.stderr
                .contains("cargo build --release --target wasm32-unknown-unknown -p wb-wasm")
                && o.stderr.contains("--wasm"),
            "{}",
            o.stderr
        );
    }

    /// A host whose binary holds an empty core: what a build with a bad `WB_CORE_WASM` made.
    struct EmptyCore;
    impl SourceProvider for EmptyCore {
        fn file(&self, p: &str) -> Option<String> {
            Bare.file(p)
        }
        fn package(&self, p: &str) -> Option<String> {
            Bare.package(p)
        }
    }
    impl Host for EmptyCore {
        fn read_entry(&self, p: &str) -> Result<String, String> {
            Bare.read_entry(p)
        }
        fn read_bytes(&self, p: &str) -> Result<Vec<u8>, String> {
            Bare.read_bytes(p)
        }
        fn write_file(&self, _: &str, _: &[u8]) -> Result<(), String> {
            panic!("a page was written with an empty core")
        }
        fn embedded_core(&self) -> Option<crate::CoreWasm<'_>> {
            Some(crate::CoreWasm {
                bytes: &[],
                build: "custom",
            })
        }
    }

    #[test]
    fn an_embedded_core_that_is_not_wasm_refuses_and_writes_nothing() {
        let o = run(&["a.bench", "--out", "p.html"], &EmptyCore);
        assert_eq!(o.exit, Exit::Target);
        assert!(o.stderr.contains("not a wasm module"), "{}", o.stderr);
    }

    #[test]
    fn a_wasm_flag_without_a_file_is_a_usage_error_not_the_embedded_core() {
        let o = run(&["a.bench", "--out", "p.html", "--wasm"], &Bare);
        assert_eq!(o.exit, Exit::Usage);
        assert!(o.stderr.contains("--wasm"), "{}", o.stderr);
    }

    /// Incompressible bytes (an LCG), so the gzip of the core stays near its size: a core whose page is over the cap.
    fn noisy_core(len: usize) -> Vec<u8> {
        let mut v = Vec::with_capacity(len);
        v.extend_from_slice(WASM_MAGIC);
        let mut state = 0x2545F491u32;
        while v.len() < len {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            v.push((state >> 24) as u8);
        }
        v
    }

    /// A host whose core makes the page over the artifact's cap, and a small one that does not.
    struct CoreHost {
        core: &'static [u8],
        written: std::cell::RefCell<Option<usize>>,
    }
    impl SourceProvider for CoreHost {
        fn file(&self, p: &str) -> Option<String> {
            Bare.file(p)
        }
        fn package(&self, p: &str) -> Option<String> {
            Bare.package(p)
        }
    }
    impl Host for CoreHost {
        fn read_entry(&self, _: &str) -> Result<String, String> {
            Ok("bench 1\n".to_owned())
        }
        fn read_bytes(&self, p: &str) -> Result<Vec<u8>, String> {
            Err(format!("no {p}"))
        }
        fn write_file(&self, _: &str, bytes: &[u8]) -> Result<(), String> {
            *self.written.borrow_mut() = Some(bytes.len());
            Ok(())
        }
        fn embedded_core(&self) -> Option<crate::CoreWasm<'_>> {
            Some(crate::CoreWasm {
                bytes: self.core,
                build: "test",
            })
        }
    }

    fn host_of(core: &[u8]) -> CoreHost {
        CoreHost {
            core: Box::leak(core.to_vec().into_boxed_slice()),
            written: std::cell::RefCell::new(None),
        }
    }

    #[test]
    fn a_loader_page_over_the_artifacts_cap_gets_a_k027_warning_too() {
        let text = "x".repeat(wb_bundle::ARTIFACT_CAP);
        let docs = [Doc::of_text("a.bench", &text, None)];
        let host = host_of(WASM_MAGIC);
        let o = write_loader("d", WASM_MAGIC, &docs, &[], None, &[], Output::ok(""), &host);
        assert_eq!(o.exit, Exit::Ok, "{}{}", o.stdout, o.stderr);
        assert!(o.stdout.contains("K027"), "{}", o.stdout);
        assert!(
            !o.stdout.contains("--loader"),
            "it is the loader page already: {}",
            o.stdout
        );
    }

    #[test]
    fn the_size_warning_is_the_extremes_of_the_cap_and_nothing_under_it() {
        let cap = wb_bundle::ARTIFACT_CAP;
        assert_eq!(size_warning(cap, false), "", "a page at the cap publishes");
        let over = size_warning(cap + 1, false);
        assert!(over.contains("K027"), "{over}");
        assert!(over.contains(&format!("{}", cap + 1)), "names the size: {over}");
        assert_eq!(size_warning(1024, false), "");
    }

    #[test]
    fn a_page_over_the_artifacts_cap_is_written_with_a_k027_warning_and_one_under_it_is_not() {
        let small = host_of(&noisy_core(64 * 1024));
        let o = run(&["a.bench", "--out", "p.html"], &small);
        assert_eq!(o.exit, Exit::Ok, "{}{}", o.stdout, o.stderr);
        assert!(!o.stdout.contains("K027"), "{}", o.stdout);

        let big = host_of(&noisy_core(wb_bundle::ARTIFACT_CAP + 1024));
        let o = run(&["a.bench", "--out", "p.html"], &big);
        assert_eq!(o.exit, Exit::Ok, "the page is still written: {}{}", o.stdout, o.stderr);
        assert!(big.written.borrow().is_some(), "the page was written");
        assert!(o.stdout.contains("K027"), "warns with the code: {}", o.stdout);
        let len = big.written.borrow().unwrap();
        assert!(
            o.stdout.contains(&len.to_string()),
            "names the page's size: {}",
            o.stdout
        );
    }
}
