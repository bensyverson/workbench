//! Resolves every link and fence of a book against the workbench (`Names` and a `Probe`) and says what is wrong.

use crate::book::{Book, FOLDER, Page, QUICK_START};
use crate::codes::*;
use crate::link::{Target, Verb, WbLink, classify};
use crate::names::{ControlName, Names, Probe, ProbeKind, Value, ValueTy, parse_number};
use crate::reader::Fence;
use wb_base::Severity;
use wb_verbs::Surface;

/// The fewest live links a Quick Start has before it is flagged, and the most words.
pub const QUICK_START_MIN_LINKS: usize = 3;
pub const QUICK_START_MAX_WORDS: usize = 400;

/// One finding of a page: what is wrong, where, and what to write instead.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub code: &'static str,
    pub severity: Severity,
    /// The page's path (`book/<file>.md`).
    pub path: String,
    /// The line, from 1; 0 for a finding about the book as a whole.
    pub line: usize,
    pub message: String,
    pub fix: String,
}

/// Checks the whole book: every page's links and fences, and the Quick Start's own rules.
pub fn check_book(book: &Book, names: &Names, probe: &dyn Probe) -> Vec<Finding> {
    let mut out = Vec::new();
    match book.page(QUICK_START) {
        None => out.push(Finding {
            code: M011,
            severity: Severity::Warning,
            path: format!("{FOLDER}/{QUICK_START}.md"),
            line: 0,
            message: "the workbench has no Quick Start".to_owned(),
            fix: format!("write {FOLDER}/{QUICK_START}.md: a title, a paragraph, and three to seven numbered steps that each hold a live link"),
        }),
        Some(q) => {
            let live = live_links(q);
            if live < QUICK_START_MIN_LINKS {
                out.push(warn(q, M012, 1, format!("the Quick Start holds {live} live links, fewer than {QUICK_START_MIN_LINKS}"), "make each step do something with a wb: link"));
            }
            if q.words() > QUICK_START_MAX_WORDS {
                out.push(warn(q, M012, 1, format!("the Quick Start is {} words, over {QUICK_START_MAX_WORDS}", q.words()), "keep it to what two minutes can do; move the rest to a chapter"));
            }
        }
    }
    for page in book.pages() {
        page_findings(book, page, names, probe, &mut out);
    }
    out
}

/// Checks one command against the workbench as a link of a page would be: the resolver's own findings for it, none when it
/// would work. `wb run` checks a line with this before it acts, so a script and a link refuse the same things in the same
/// words. A command has no fences, so a `value=#<id>` is never here.
pub fn check_command(book: &Book, cmd: &wb_verbs::Command, names: &Names, probe: &dyn Probe) -> Vec<Finding> {
    let page = Page::read(&format!("{FOLDER}/run.md"), "");
    let mut out = Vec::new();
    link_findings(
        book,
        &page,
        &WbLink::from(cmd.clone()),
        Surface::Headless,
        0,
        names,
        probe,
        &mut out,
    );
    out
}

/// The links the page draws as live: a `wb:` link that parses (one that does not is drawn as struck text).
fn live_links(page: &Page) -> usize {
    page.links()
        .iter()
        .filter(|(t, _)| matches!(classify(t), Target::Wb(Ok(_))))
        .count()
}

fn finding(page: &Page, code: &'static str, severity: Severity, line: usize, message: String, fix: &str) -> Finding {
    Finding {
        code,
        severity,
        path: page.path.clone(),
        line,
        message,
        fix: fix.to_owned(),
    }
}

fn err(page: &Page, code: &'static str, line: usize, message: String, fix: &str) -> Finding {
    finding(page, code, Severity::Error, line, message, fix)
}

fn warn(page: &Page, code: &'static str, line: usize, message: String, fix: &str) -> Finding {
    finding(page, code, Severity::Warning, line, message, fix)
}

fn page_findings(book: &Book, page: &Page, names: &Names, probe: &dyn Probe, out: &mut Vec<Finding>) {
    let fences = page.fences();
    for (i, f) in fences.iter().enumerate() {
        if let Some(id) = &f.id
            && fences[..i].iter().any(|g| g.id.as_ref() == Some(id))
        {
            out.push(err(
                page,
                M016,
                f.line,
                format!("a second fence with id `{id}`"),
                "give each fence its own id",
            ));
        }
        fence_findings(page, f, names, probe, out);
    }
    if page.summary.is_none() {
        out.push(warn(
            page,
            M014,
            1,
            "the title is not followed by a summary paragraph".to_owned(),
            "write one paragraph under the title: what the page is for",
        ));
    }
    if page.stem != QUICK_START && page.stem != "contents" && live_links(page) == 0 {
        out.push(warn(
            page,
            M013,
            1,
            "the page holds no live link".to_owned(),
            "add a `Try it` step with a wb: link",
        ));
    }
    for (target, line) in page.links() {
        match classify(target) {
            Target::Https(_) => {}
            Target::Text => out.push(warn(
                page,
                M015,
                line,
                format!("`{target}` is neither wb: nor https:: it is shown as text"),
                "use an https: link, or a wb:book link to turn to a page",
            )),
            Target::Wb(Err(why)) => out.push(err(
                page,
                M001,
                line,
                why,
                "see reference/BOOK.md for the verbs and their arguments",
            )),
            Target::Wb(Ok(link)) => link_findings(book, page, &link, Surface::Link, line, names, probe, out),
        }
    }
}

fn fence_findings(page: &Page, f: &Fence, names: &Names, probe: &dyn Probe, out: &mut Vec<Finding>) {
    if f.lang != "bench" {
        return;
    }
    match &f.file {
        Some(file) => {
            if !names.files.contains(file) {
                out.push(err(
                    page,
                    M002,
                    f.line,
                    format!(
                        "the fence quotes `{file}`, which is no file of the workbench{}",
                        known(&names.files)
                    ),
                    "name a file the Editor's picker lists",
                ));
                return;
            }
            let text = probe.file_text(file).unwrap_or_default();
            let lines: Vec<&str> = text.lines().map(str::trim_end).collect();
            let mut at = 0;
            for q in f.body.lines().map(str::trim_end).filter(|l| !l.trim().is_empty()) {
                match lines[at..].iter().position(|l| *l == q) {
                    Some(p) => at += p + 1,
                    None => {
                        out.push(err(
                            page,
                            M009,
                            f.line,
                            format!("the quoted line `{q}` is not in `{file}` after the line before it"),
                            "copy the lines from the file, in order, as they are written there",
                        ));
                        return;
                    }
                }
            }
        }
        None => {
            if let Err(why) = probe.check_source(&f.body) {
                out.push(err(page, M008, f.line, format!("the fence does not check as a file: {why}"), "a bench fence is a whole file and starts with `bench 1`; quote part of a file with `bench file=<path>`"));
            }
        }
    }
}

fn known(list: &[String]) -> String {
    if list.is_empty() {
        return " (there are none)".to_owned();
    }
    let shown: Vec<&str> = list.iter().take(10).map(String::as_str).collect();
    format!(
        " (known: {}{})",
        shown.join(", "),
        if list.len() > 10 { ", ..." } else { "" }
    )
}

/// The edit distance of two words, for a did-you-mean.
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cur = row[j + 1];
            row[j + 1] = (prev + usize::from(ca != *cb)).min(row[j] + 1).min(row[j + 1] + 1);
            prev = cur;
        }
    }
    row[b.len()]
}

/// "no <what> `<name>`" with the nearest known name and the list.
fn missing(what: &str, name: &str, list: &[String]) -> (String, String) {
    let near = list
        .iter()
        .map(|c| (distance(&name.to_lowercase(), &c.to_lowercase()), c))
        .min()
        .filter(|(d, c)| *d <= 2.max(c.chars().count() / 3));
    let fix = match near {
        Some((_, c)) => format!("did you mean `{c}`?"),
        None => "use one of the known names".to_owned(),
    };
    (format!("no {what} `{name}`{}", known(list)), fix)
}

/// An argument's text: its own, or the body of the fence it names (without its final newline).
fn text_of(page: &Page, link: &WbLink, arg: &str) -> Result<String, (&'static str, String)> {
    if let Some(id) = link.fence(arg) {
        return match page.fences().iter().find(|f| f.id.as_deref() == Some(id)) {
            Some(f) => Ok(f.body.strip_suffix('\n').unwrap_or(&f.body).to_owned()),
            None => Err((
                M003,
                format!("`{arg}=#{id}` names no fence of this page (a fence is ```` ```text id={id} ````)"),
            )),
        };
    }
    Ok(link.get(arg).unwrap_or_default().to_owned())
}

fn count(text: &str, needle: &str) -> usize {
    if needle.is_empty() {
        0
    } else {
        text.matches(needle).count()
    }
}

#[allow(clippy::too_many_arguments)]
fn link_findings(
    book: &Book,
    page: &Page,
    link: &WbLink,
    surface: Surface,
    line: usize,
    names: &Names,
    probe: &dyn Probe,
    out: &mut Vec<Finding>,
) {
    let mut put = |code: &'static str, message: String, fix: &str| out.push(err(page, code, line, message, fix));
    macro_rules! text {
        ($arg:expr) => {
            match text_of(page, link, $arg) {
                Ok(t) => t,
                Err((code, message)) => {
                    return put(
                        code,
                        message,
                        "give the fence an id, or write the value in the link",
                    )
                }
            }
        };
    }
    let arg = |k: &str| link.get(k).unwrap_or_default();
    match link.verb {
        Verb::Open => {
            let n = arg("name");
            let (p, e) = (
                names.programs.iter().any(|x| x == n),
                names.examples.iter().any(|x| x == n),
            );
            if p && e {
                put(
                    M005,
                    format!("`{n}` is both a Program of the entry and a package example"),
                    "rename one of them",
                );
            } else if !p && !e {
                let all: Vec<String> = names.programs.iter().chain(&names.examples).cloned().collect();
                let (m, f) = missing("Program or example", n, &all);
                put(M002, m, &f);
            }
        }
        Verb::Set => {
            let value = Value::parse(&text!("value"));
            let result = match (link.get("param"), link.get("path")) {
                (Some(p), _) => {
                    if !names.params.iter().any(|x| x == p) {
                        let (m, f) = missing("param", p, &names.params);
                        return put(M002, m, &f);
                    }
                    probe.set_param(p, &value)
                }
                (_, Some(path)) => {
                    let root = path.split(['.', '[']).next().unwrap_or(path);
                    if !names.roots.iter().any(|x| x == root) {
                        let (m, f) = missing("top-level let", root, &names.roots);
                        return put(M002, m, &f);
                    }
                    probe.set_path(path, &value)
                }
                _ => return,
            };
            if let Err(e) = result {
                let (code, fix) = match e.kind {
                    ProbeKind::Name => (M002, "name a place the workbench's text writes as a literal"),
                    ProbeKind::Value => (M003, "write the value as Bench does: 8, 0.25, true, .case"),
                    ProbeKind::Check => (M006, "the written text must still check"),
                };
                put(code, e.message, fix);
            }
        }
        Verb::Control => {
            let value = if link.has("value") { Some(text!("value")) } else { None };
            control(link, value.as_deref(), surface, names, &mut put)
        }
        Verb::Action => {
            if !names.actions.iter().any(|x| x == arg("name")) {
                let (m, f) = missing("action", arg("name"), &names.actions);
                put(M002, m, &f);
            }
        }
        Verb::Show => {
            if !names.panes.iter().any(|x| x == arg("pane")) {
                let (m, f) = missing("pane", arg("pane"), &names.panes);
                put(M002, m, &f);
            }
        }
        Verb::Reveal => {
            let file = arg("file");
            if !names.files.iter().any(|x| x == file) {
                let (m, f) = missing("file", file, &names.files);
                return put(M002, m, &f);
            }
            if link.has("name") {
                let name = arg("name");
                match probe.declaration_count(file, name) {
                    0 => put(
                        M002,
                        format!("`{file}` declares no `{name}`"),
                        "name a declaration the file holds",
                    ),
                    1 => {}
                    n => put(
                        M005,
                        format!("`{file}` declares `{name}` {n} times"),
                        "use find= with text that occurs once",
                    ),
                }
            } else {
                let find = text!("find");
                let n = count(&probe.file_text(file).unwrap_or_default(), &find);
                if n != 1 {
                    put(
                        M005,
                        format!("the find text occurs {n} times in `{file}`"),
                        "use text that occurs exactly once",
                    );
                }
            }
        }
        Verb::Edit => {
            let file = arg("file");
            if !names.files.iter().any(|x| x == file) {
                let (m, f) = missing("file", file, &names.files);
                return put(M002, m, &f);
            }
            let (find, with) = (text!("find"), text!("with"));
            let text = probe.file_text(file).unwrap_or_default();
            let n = count(&text, &find);
            if n != 1 {
                return put(
                    M005,
                    format!("the find text occurs {n} times in `{file}`"),
                    "use text that occurs exactly once",
                );
            }
            if let Err(why) = probe.check_edit(file, &text.replacen(&find, &with, 1)) {
                put(
                    M006,
                    format!("after the edit `{file}` does not check: {why}"),
                    "the edited text must still check",
                );
            }
        }
        Verb::Seek | Verb::Pause | Verb::Resume => {
            if !names.has_clock {
                put(
                    M004,
                    format!("{} in a workbench with no clock", link.verb.name()),
                    "only a workbench with a clock has a timeline",
                );
            } else if link.verb == Verb::Seek && parse_number(arg("t")).is_none_or(|t| t < 0.0) {
                put(
                    M004,
                    format!("t={} is not a time of 0 or more", arg("t")),
                    "write seconds: t=2.5",
                );
            }
        }
        Verb::Play => match book.log(arg("log")) {
            None => put(
                M007,
                format!("no log `{}` in the book", arg("log")),
                "a play link names book/<story>.json",
            ),
            Some(t) => {
                if wb_base::parse(t).is_err() {
                    put(
                        M007,
                        format!("`{}` is not JSON", arg("log")),
                        "record the log with `wb play`",
                    );
                }
            }
        },
        Verb::Ask => {
            if arg("q").trim().is_empty() {
                put(M003, "ask with no words".to_owned(), "write the question: q=<words>");
            }
        }
        Verb::Book => match book.page(arg("page")) {
            None => {
                let stems: Vec<String> = book.pages().iter().map(|p| p.stem.clone()).collect();
                let (m, f) = missing("page", arg("page"), &stems);
                put(M010, m, &f);
            }
            Some(p) => {
                if link.has("at") && !p.headings.iter().any(|h| h == arg("at")) {
                    put(
                        M010,
                        format!("no heading `{}` in page `{}`{}", arg("at"), p.stem, known(&p.headings)),
                        "at= is a heading's anchor: lower case, hyphens for spaces",
                    );
                }
            }
        },
        // `classify` refuses these (link::BOOK_VERBS), so a link never reaches here.
        other => put(
            M001,
            format!("`{}` is not a verb a book link can name yet", other.name()),
            "see reference/BOOK.md for the verbs and their arguments",
        ),
    }
}

fn control(
    link: &WbLink,
    value: Option<&str>,
    surface: Surface,
    names: &Names,
    put: &mut dyn FnMut(&'static str, String, &str),
) {
    let name = link.get("name").unwrap_or_default();
    let Some(c) = names.controls.iter().find(|c| c.name == name) else {
        let all: Vec<String> = names.controls.iter().map(|c| c.name.clone()).collect();
        let (m, f) = missing("Control", name, &all);
        return put(M002, m, &f);
    };
    let wrong = |put: &mut dyn FnMut(&'static str, String, &str), want: &str| {
        put(
            M003,
            format!("`{}` is a {} Control: use {want}", c.name, c.kind),
            "play a Control in the form its kind takes",
        );
    };
    match c.kind.as_str() {
        "buttons" => match link.get("press") {
            None => wrong(put, "press=<button>"),
            Some(b) if !c.buttons.iter().any(|x| x == b) => {
                let (m, f) = missing("button", b, &c.buttons);
                put(M002, m, &f);
            }
            Some(_) => {}
        },
        "triggers" => {
            if !link.has("index") {
                return wrong(put, "index=<n>&hold=<seconds>");
            }
            let (i, h) = (
                parse_number(link.get("index").unwrap_or_default()),
                parse_number(link.get("hold").unwrap_or_default()),
            );
            if i.is_none_or(|i| i < 0.0 || i.fract() != 0.0 || i as usize >= c.triggers) {
                put(
                    M003,
                    format!(
                        "index={} is not a trigger of `{}` (0 to {})",
                        link.get("index").unwrap_or_default(),
                        c.name,
                        c.triggers.saturating_sub(1)
                    ),
                    "index counts from 0",
                );
            }
            if h.is_none_or(|h| h < 0.0) {
                put(
                    M003,
                    format!(
                        "hold={} is not a time of 0 or more",
                        link.get("hold").unwrap_or_default()
                    ),
                    "hold is seconds: hold=0.5",
                );
            }
        }
        // `wb run` plays a record Control by its fields (judged where it is played, N012); a book link cannot, since
        // the page plays a record only from a view.
        "record" if surface != Surface::Link => {}
        "record" => put(
            M003,
            format!("`{}` has no link form: only a view sends its record", c.name),
            "play a Control of another kind, or reach the same state with set",
        ),
        _ => match value {
            None => wrong(put, "value=<value>"),
            Some(v) => {
                if let Some(why) = value_problem(c, v) {
                    put(
                        M003,
                        why,
                        "write the value as Bench does: 8, 0.25, true, .case; a text Control takes the raw text",
                    );
                }
            }
        },
    }
}

fn value_problem(c: &ControlName, v: &str) -> Option<String> {
    match &c.value {
        ValueTy::Number { lo, hi } | ValueTy::Int { lo, hi } => match parse_number(v) {
            None => Some(format!("value `{v}` is not a number (`{}` takes {lo}...{hi})", c.name)),
            Some(n) if n < *lo || n > *hi => Some(format!("value {v} is outside {lo}...{hi} for `{}`", c.name)),
            Some(n) if matches!(c.value, ValueTy::Int { .. }) && n.fract() != 0.0 => {
                Some(format!("`{}` takes whole numbers: {v}", c.name))
            }
            Some(_) => None,
        },
        ValueTy::Bool => (v != "true" && v != "false").then(|| format!("value `{v}` is not true or false")),
        ValueTy::Member(ms) => match v.strip_prefix('.') {
            Some(m) if ms.iter().any(|x| x == m) => None,
            _ => Some(format!(
                "value `{v}` is not a case of `{}`: write .<case> ({})",
                c.name,
                ms.join(", ")
            )),
        },
        ValueTy::Text | ValueTy::Any => None,
    }
}
