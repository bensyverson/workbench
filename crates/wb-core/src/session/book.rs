//! The Book pane: the workbench's book read in the page (the book design, section 1 and 3). The editor core owns the
//! texts, so it draws the pane: a page's Markdown is `markdown::render_styled(Style::BOOK)`, and a `wb:` link's click is an
//! `ACTIVATE` on its button, which this file reads back into a command, asks the resolver (`wb_book::check_command`, the
//! one `wb run` asks) and then does. A link the resolver refuses does nothing and says why, at the top of the pane.
//!
//! Who does a verb: the editor core does `book`, `show`, `reveal`, `edit`, `set`, `open` and `ask` (they act on texts, the
//! dock and the Run pane's choices); the run worker does `control`, `action`, `seek`, `pause` and `resume` (they act on
//! what it drew or on its clock), so those go out as a `Request::Book` the page hands over.

use super::Session;
use crate::chrome::tree::Tree;
use crate::headless::book_world::{diff_commit, world_over};
use crate::markdown::{ANCHOR_ATTR, LINK_ATTR, Style, render_styled_into};
use crate::page;
use crate::session_run::log::{entry_of, start_entry, start_of};
use crate::texts::{Role, Texts};
use wb_abi::schema::{event, reveal_mark};
use wb_abi::{EditStep, Event, Frame, LogTail, Patch, Request};
use wb_book::{Book, Value as BookValue, check_command};
use wb_ui::dom::DomNode;
use wb_ui::view::View;
use wb_verbs::{Command, Verb};

/// The editor-core pane number whose id range the Book view takes (2 to 6 are the other panes').
const PANE: u32 = 7;
const RANGE: u32 = 1 << 20;

/// What the Book pane shows, to patch only what changed.
#[derive(Clone, PartialEq)]
struct Shown {
    fingerprint: u64,
    page: String,
    notice: Option<String>,
    reveal: Option<(String, u32)>,
}

pub(super) struct BookPane {
    view: View,
    /// The book's files as the texts hold them now (path and text), in picker order, and a fingerprint of them.
    files: Vec<(String, String)>,
    fingerprint: u64,
    book: Book,
    /// The stem of the page shown; `None` until the first is chosen (the Quick Start, else the first page).
    current: Option<String>,
    /// Why the last link did nothing, shown until the next link or page turn.
    notice: Option<String>,
    /// The heading (by anchor) the page asks the browser to scroll into view, and the turn that asked: the page scrolls when
    /// the heading's mark changes, so a second link to the same heading counts again.
    reveal: Option<(String, u32)>,
    turns: u32,
    shown: Option<Shown>,
}

impl Default for BookPane {
    fn default() -> BookPane {
        BookPane {
            view: View::new(page::BOOK_HOST, PANE * RANGE, RANGE),
            files: Vec::new(),
            fingerprint: 0,
            book: Book::default(),
            current: None,
            notice: None,
            reveal: None,
            turns: 0,
            shown: None,
        }
    }
}

/// FNV-1a over the files' names and texts: what makes two sets of pages the same.
fn fingerprint(files: &[(String, String)]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for (path, text) in files {
        for b in path
            .bytes()
            .chain(std::iter::once(0))
            .chain(text.bytes())
            .chain(std::iter::once(1))
        {
            h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
        }
    }
    h
}

/// Marks the heading whose anchor is `anchor` with the page's scroll-into-view mark, valued `turn`.
fn mark_reveal(n: &mut DomNode, anchor: &str, turn: u32) {
    if n.attrs.get(ANCHOR_ATTR).is_some_and(|a| a == anchor) {
        n.attrs.insert(reveal_mark::ATTR.to_owned(), turn.to_string());
        return;
    }
    for k in &mut n.kids {
        mark_reveal(k, anchor, turn);
    }
}

fn button(t: &mut Tree, parent: usize, key: &str, label: &str, title: &str, off: bool) {
    let b = t.el(parent, "button", &[("type", "button"), ("title", title)]);
    if off {
        t.node(b).attrs.insert("disabled".into(), String::new());
    }
    t.text(b, label);
    let n = t.node(b);
    n.key = Some(key.to_owned());
    n.listens = vec![event::CLICK];
}

impl BookPane {
    /// Whether the workbench carries a book.
    pub(super) fn exists(&self) -> bool {
        !self.book.is_empty()
    }

    /// Reads the book's files from the texts; true when the set of pages changed.
    fn read(&mut self, texts: &Texts) -> bool {
        let files: Vec<(String, String)> = (0..texts.len())
            .filter_map(|i| texts.get(i))
            .filter(|t| t.role == Role::Book)
            .map(|t| (t.path.clone(), t.model.text.clone()))
            .collect();
        let print = fingerprint(&files);
        if print == self.fingerprint && files.len() == self.files.len() {
            return false;
        }
        self.fingerprint = print;
        self.book = Book::new(&files);
        self.files = files;
        if self.current.as_ref().is_some_and(|c| self.book.page(c).is_none()) {
            self.current = None;
        }
        true
    }

    /// The page shown: the one turned to, else the Quick Start (the book's first page).
    fn current_stem(&self) -> Option<String> {
        self.current
            .clone()
            .or_else(|| self.book.pages().first().map(|p| p.stem.clone()))
    }

    fn text_of(&self, path: &str) -> &str {
        self.files
            .iter()
            .find(|(p, _)| p == path)
            .map_or("", |(_, t)| t.as_str())
    }

    /// The tree for the page shown.
    fn tree(&self) -> Option<DomNode> {
        let stem = self.current_stem()?;
        let pages = self.book.pages();
        let at = pages.iter().position(|p| p.stem == stem)?;
        let mut t = Tree::new("div", &[("class", "wb-book")]);
        let bar = t.el(0, "div", &[("class", "wb-book-bar")]);
        button(
            &mut t,
            bar,
            "book_prev",
            "Previous",
            "The page before this one",
            at == 0,
        );
        let pick = t.el(bar, "select", &[("aria-label", "Page of the book")]);
        {
            let n = t.node(pick);
            n.key = Some("book_page".into());
            n.listens = vec![event::CHANGE];
            n.props.insert("value".into(), at.to_string());
        }
        for (i, p) in pages.iter().enumerate() {
            let value = i.to_string();
            let mut attrs = vec![("value", value.as_str())];
            if i == at {
                attrs.push(("selected", ""));
            }
            let o = t.el_text(pick, "option", &attrs, &p.title);
            t.node(o).key = Some(format!("bp{i}"));
        }
        button(
            &mut t,
            bar,
            "book_next",
            "Next",
            "The page after this one",
            at + 1 == pages.len(),
        );
        if let Some(n) = &self.notice {
            t.el_text(0, "p", &[("class", "wb-book-notice"), ("role", "status")], n);
        }
        let body = t.el(0, "div", &[("class", "wb-book-page")]);
        render_styled_into(&mut t, body, self.text_of(&pages[at].path), Style::BOOK);
        let mut tree = t.finish();
        if let Some((anchor, turn)) = &self.reveal {
            mark_reveal(&mut tree, anchor, *turn);
        }
        Some(tree)
    }

    /// The patches that bring the pane to what the texts hold now.
    pub(super) fn sync(&mut self, texts: &Texts) -> Vec<Patch> {
        self.read(texts);
        let Some(stem) = self.current_stem() else {
            return Vec::new();
        };
        let now = Shown {
            fingerprint: self.fingerprint,
            page: stem,
            notice: self.notice.clone(),
            reveal: self.reveal.clone(),
        };
        if self.shown.as_ref() == Some(&now) {
            return Vec::new();
        }
        let Some(tree) = self.tree() else {
            return Vec::new();
        };
        // a tree too big for the range is tried again at the next frame
        match self.view.show(tree) {
            Ok(patches) => {
                self.shown = Some(now);
                patches
            }
            Err(_) => Vec::new(),
        }
    }

    fn key_at(&self, node: u32) -> Option<String> {
        self.view.node(node).and_then(|n| n.key.clone())
    }

    /// The `wb:` target of the link button `node` is.
    fn link_at(&self, node: u32) -> Option<String> {
        self.view.node(node).and_then(|n| n.attrs.get(LINK_ATTR).cloned())
    }

    /// Turns to page `stem`, and to its heading `at` when one is named; false when the book has no such page.
    fn turn_to(&mut self, stem: &str, at: Option<&str>) -> bool {
        if self.book.page(stem).is_none() {
            return false;
        }
        self.current = Some(stem.to_owned());
        self.notice = None;
        self.reveal = at.map(|a| {
            self.turns += 1;
            (a.to_owned(), self.turns)
        });
        true
    }

    /// Turns by `by` pages from the one shown.
    fn turn_by(&mut self, by: isize) {
        let Some(stem) = self.current_stem() else { return };
        let pages = self.book.pages();
        let Some(at) = pages.iter().position(|p| p.stem == stem) else {
            return;
        };
        if let Some(p) = at.checked_add_signed(by).and_then(|i| pages.get(i)) {
            let stem = p.stem.clone();
            self.turn_to(&stem, None);
        }
    }
}

impl Session {
    /// The Book pane as markup, for a test to read.
    pub fn book_markup(&self) -> String {
        self.book.view.dom().map(DomNode::markup).unwrap_or_default()
    }

    /// The node of the link button whose `wb:` target is `target`, when the pane draws one.
    pub fn book_link_node(&self, target: &str) -> Option<u32> {
        fn find(n: &DomNode, target: &str) -> Option<u32> {
            if n.attrs.get(LINK_ATTR).is_some_and(|t| t == target) {
                return Some(n.id);
            }
            n.kids.iter().find_map(|k| find(k, target))
        }
        self.book.view.dom().and_then(|d| find(d, target))
    }

    /// Brings the Book pane up to the texts: its pages and the page shown.
    pub(super) fn sync_book(&mut self) {
        let patches = self.book.sync(&self.texts);
        self.nodes.patches.extend(patches);
    }

    /// A click or change on one of the Book pane's own controls (previous, next, the page picker). `None` when the node is
    /// none of them.
    pub(super) fn book_control(&mut self, node: u32, kind: u32, value: u32, now: f64) -> Option<Frame> {
        let key = self.book.key_at(node)?;
        match (key.as_str(), kind) {
            ("book_prev", event::CLICK) => self.book.turn_by(-1),
            ("book_next", event::CLICK) => self.book.turn_by(1),
            ("book_page", event::CHANGE) => {
                let stem = self.book.book.pages().get(value as usize).map(|p| p.stem.clone());
                if let Some(stem) = stem {
                    self.book.turn_to(&stem, None);
                }
            }
            _ => return None,
        }
        Some(self.frame(now, None))
    }

    /// A click on a live link of the page shown (`ACTIVATE` on its button): the command it names, resolved as `wb run`
    /// resolves one, and done. `None` when the node is no link.
    pub(super) fn book_link(&mut self, ev: &Event, now: f64) -> Option<Frame> {
        if ev.kind != event::ACTIVATE {
            return None;
        }
        let target = self.book.link_at(ev.node)?;
        let stem = self.book.current_stem()?;
        let parsed = self.book.book.page(&stem)?.command(&target);
        let cmd = match parsed {
            Ok(Some(c)) => c,
            Ok(None) => return None,
            Err(why) => return Some(self.book_refused(&why, now)),
        };
        Some(self.run_link(&cmd, now))
    }

    fn book_refused(&mut self, why: &str, now: f64) -> Frame {
        self.book.notice = Some(format!("That link did nothing: {why}"));
        self.frame(now, None)
    }

    /// The run worker could not do the link it was handed (`Request::BookRefused`): the pane says why, as it does for a link
    /// the resolver refused.
    pub fn book_refused_by_run(&mut self, why: &str, now: f64) -> Option<Frame> {
        Some(self.book_refused(why, now))
    }

    /// `play log=`: the run goes back to the log's start and its inputs are logged again in order, as a recovery replays them.
    /// The editor core holds the run's log, whose first entry is the text the run opened on, so it makes the story's log, puts
    /// it where the run worker's was and asks for a recovery on a fresh run; the Program's text becomes the story's last.
    fn link_play(&mut self, cmd: &Command, now: f64) -> Frame {
        let path = cmd.get("log").unwrap_or_default();
        let text = self.book.book.log(path).unwrap_or_default();
        let log = match wb_base::parse(text)
            .map_err(|e| format!("{e:?}"))
            .and_then(|j| wb_run::RunLog::from_json(&j))
        {
            Ok(l) => l,
            Err(why) => return self.book_refused(&format!("M007 `{path}` is not a run log: {why}"), now),
        };
        let first = self.run_log.first().cloned();
        let Some((name, start)) = first.and_then(|e| start_of(&e).map(|s| (e.name, s))) else {
            return self.book_refused(
                "there is no single Program's run to play the log on (a workbench's record is played by `wb bench play`)",
                now,
            );
        };
        let mut last = start.text.clone();
        // the played log is of no run (number 0): what plays on past it is a new one, held to what was handed over
        let program = start.program.as_deref().unwrap_or_default();
        let mut entries = vec![start_entry(
            &name,
            &start.text,
            &start.destinations,
            0,
            program,
            self.opens(),
        )];
        entries.extend(log.inputs.iter().map(|i| entry_of(i, &mut last)));
        // the story is played from its start: what the run before it handed over is not this one's
        self.handed.clear();
        self.log_tail(LogTail { cut_to: 0, entries });
        // the Editor takes the story's last text, so a later edit is made against what the run stands on
        let entry = self.texts.entry().map(|e| (e.path.clone(), e.model.text.clone()));
        let edited = match entry {
            Some((file, old)) if old != last => Some(self.write_file(&file, &last, now)),
            _ => None,
        };
        let Some(mut f) = self.run_lost(now) else {
            return edited.unwrap_or_else(|| self.frame(now, None));
        };
        if let Some(e) = edited {
            f.patches.splice(0..0, e.patches);
            f.requests.splice(0..0, e.requests);
            f.edit = e.edit;
        }
        f
    }

    /// Does `cmd`, a link's command, after the resolver has said it would work.
    pub(super) fn run_link(&mut self, cmd: &Command, now: f64) -> Frame {
        let findings = world_over(&self.texts, |_, w, names| check_command(&self.book.book, cmd, names, w));
        match findings {
            Err(e) => {
                let (message, fix) = e.why();
                return self.book_refused(&format!("{message} ({fix})"), now);
            }
            Ok(f) if !f.is_empty() => {
                let f = &f[0];
                return self.book_refused(&format!("{} {} {}", f.code, f.message, f.fix), now);
            }
            Ok(_) => {}
        }
        self.book.notice = None;
        match cmd.verb {
            Verb::Book => {
                let page = cmd.get("page").unwrap_or_default().to_owned();
                self.book.turn_to(&page, cmd.get("at"));
                self.frame(now, None)
            }
            Verb::Show => {
                let pane = cmd.get("pane").unwrap_or_default().to_owned();
                self.show_pane_named(&pane);
                self.frame(now, None)
            }
            Verb::Reveal => self.link_reveal(cmd, now),
            Verb::Edit => self.link_edit(cmd, now),
            Verb::Set => self.link_set(cmd, now),
            Verb::Open => self.link_open(cmd, now),
            Verb::Ask => {
                self.agent_prefill(cmd.get("q").unwrap_or_default());
                self.show_pane_named("ask");
                self.frame(now, None)
            }
            Verb::Control | Verb::Action | Verb::Seek | Verb::Pause | Verb::Resume => {
                // the run worker's: what it drew and its clock
                self.requests.push(Request::Book { url: cmd.to_url() });
                self.frame(now, None)
            }
            Verb::Play => self.link_play(cmd, now),
            other => self.book_refused(&format!("`{}` is not a verb a link can name", other.name()), now),
        }
    }

    /// Brings the pane the book names to the front of its tile (reopening it when closed): the kit's panes by their names,
    /// a view as the book spells it (`<view>`, or `<part>.<view>` in a workbench file).
    fn show_pane_named(&mut self, name: &str) {
        let spelled = crate::headless::print::book_spelling(name);
        let fixed = match spelled.as_str() {
            "editor" => Some(page::PANE_EDITOR),
            "run" => Some(page::PANE_RUN),
            "diagnostics" => Some(page::PANE_DIAGNOSTICS),
            "timeline" => Some(page::PANE_TIMELINE),
            "debugger" => Some(page::PANE_DEBUGGER),
            "ask" => Some(page::PANE_ASK),
            "book" => Some(page::PANE_BOOK),
            _ => None,
        };
        let view = || {
            self.views
                .iter()
                .find(|(_, n)| crate::headless::print::book_spelling(n) == spelled)
                .map(|(id, _)| *id)
        };
        if let Some(id) = fixed.or_else(view) {
            self.dock.show_pane(id);
        }
    }

    /// The index of the text a command names (the Program by its name, a package's file as `<label>/<path>`), and the run path
    /// a commit names it by.
    fn text_named(&self, file: &str) -> Option<(usize, Option<String>)> {
        match self.texts.entry().filter(|e| e.path == file) {
            Some(_) => Some((0, None)),
            None => self.texts.run_file_index(file).map(|i| (i, Some(file.to_owned()))),
        }
    }

    /// One edit of `file`'s text into `new`, as a Control's release or a Grip's makes it: one undo step.
    fn write_file(&mut self, file: &str, new: &str, now: f64) -> Frame {
        let Some((index, run_path)) = self.text_named(file) else {
            return self.book_refused(&format!("`{file}` is not a text the editor can edit"), now);
        };
        let old = self.texts.get(index).map(|t| t.model.text.clone()).unwrap_or_default();
        let commit = diff_commit(&old, new, run_path);
        let moves = self.moves;
        self.commit(&[commit], moves, now)
            .unwrap_or_else(|| self.frame(now, None))
    }

    /// `edit file= find= with=`: the one found text replaced.
    fn link_edit(&mut self, cmd: &Command, now: f64) -> Frame {
        let (file, find, with) = (
            cmd.get("file").unwrap_or_default(),
            cmd.get("find").unwrap_or_default(),
            cmd.get("with").unwrap_or_default(),
        );
        let old = self
            .text_named(file)
            .and_then(|(i, _)| self.texts.get(i))
            .map(|t| t.model.text.clone())
            .unwrap_or_default();
        self.write_file(file, &old.replacen(find, with, 1), now)
    }

    /// `set param= value=` or `set path= value=`: the literal written into the text the Program is, as a slider's release
    /// writes it.
    fn link_set(&mut self, cmd: &Command, now: f64) -> Frame {
        let value = BookValue::parse(cmd.get("value").unwrap_or_default());
        let made = world_over(&self.texts, |_, w, _| match cmd.get("param") {
            Some(param) => w.param_text(param, &value),
            None => w.path_text(cmd.get("path").unwrap_or_default(), &value),
        });
        match made {
            Ok(Ok((file, text))) => self.write_file(&file, &text, now),
            Ok(Err(e)) => self.book_refused(&format!("M003 {}", e.message), now),
            Err(e) => self.book_refused(e.why().0, now),
        }
    }

    /// `open name=`: a Program of the file (the Run pane's Program picker), else a package example (its Preset).
    fn link_open(&mut self, cmd: &Command, now: f64) -> Frame {
        let name = cmd.get("name").unwrap_or_default().to_owned();
        if let Some(f) = self.open_program(&name, now) {
            return f;
        }
        let stem = |path: &str| path.rsplit('/').next().map(|s| s.trim_end_matches(".bench").to_owned());
        let preset = (0..self.texts.len()).filter_map(|i| self.texts.get(i)).find_map(|t| {
            (t.role == Role::Example && stem(&t.path).as_deref() == Some(name.as_str()))
                .then(|| (t.package.clone().unwrap_or_default(), t.pkg, t.path.clone()))
        });
        if let Some((label, pkg, path)) = preset
            && let Some(f) = self.open_file(&label, pkg, &path, now)
        {
            return f;
        }
        // a Program the page runs whole (a workbench file holds one) is already open
        self.frame(now, None)
    }

    /// `reveal file= name=|find=`: the Editor shows the file with the caret at the declaration or the found text.
    fn link_reveal(&mut self, cmd: &Command, now: f64) -> Frame {
        let file = cmd.get("file").unwrap_or_default();
        let Some((index, _)) = self.text_named(file) else {
            return self.book_refused(&format!("no file `{file}`"), now);
        };
        self.texts.show(index);
        self.dock.show_pane(page::PANE_EDITOR);
        let Some(t) = self.texts.get(index) else {
            return self.frame(now, None);
        };
        let m = &t.model;
        let byte = match cmd.get("find") {
            Some(find) => m.text.find(find),
            None => {
                let lines: Vec<&str> = m.text.lines().collect();
                crate::headless::book_verbs::declaration_line(&lines, cmd.get("name").unwrap_or_default())
                    .and_then(|l| m.line_bytes.get(l).copied())
            }
        };
        let caret = byte.and_then(|b| m.map.utf16(b)).map(|u| u as u32);
        let step = caret.map(|o| EditStep {
            start: o,
            del: 0,
            text: Vec::new(),
            caret: o,
        });
        self.frame(now, step)
    }
}
