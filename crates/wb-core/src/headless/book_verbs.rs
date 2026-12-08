//! The book's verbs on the headless page (the wb run design, section 2 and the book design, section 3): `open`, `set`,
//! `control`, `action`, `show`, `reveal`, `edit`, `book` and `play`, each done as the page does it, through the node or the
//! call a person's click reaches, never by writing the run's inputs directly.
//!
//! A command is first asked of the book's own resolver (`wb_book::check_command`, fed the page's texts by `book_world`), so
//! a script line and a link are refused by one set of rules and in one set of words (names are bare in a single Program,
//! `<part>.<name>` in a workbench file). What it accepts is then done: a slider release or a Control's commit is an event on
//! the node the form drew; a literal by key path or an `edit` is a commit of one text edit; `open` is a Preset's button;
//! `show` is a tab's click. Every text that changed is printed as an `edit` row.

use super::book_world::{edit_rows, ev, resolve, send, snapshot, with_world, write_text};
use super::codes::{NO_RUN, UNRESOLVED};
use super::host::Host;
use super::{Row, Status};
use crate::session_run::log::{entry_of, start_entry};
use crate::texts::Role;
use wb_abi::schema::event;
use wb_book::Value as BookValue;
use wb_book::names::ValueTy;
use wb_commands::BookWorld;
use wb_ui::controls_view::read_generated;
use wb_ui::dom::DomNode;
use wb_verbs::{Command, Verb};

pub(crate) fn exec(host: &mut Host, cmd: &Command, rows: &mut Vec<Row>) -> Status {
    // a view is named as the book writes it; the dock's `<part>.view.<view>` is accepted and said the book's way
    let spelled = spelled_pane(cmd);
    let cmd = spelled.as_ref().unwrap_or(cmd);
    // `book` and `show` leave the texts alone; the others are asked of the resolver first, as a link is checked
    if let Err(why) = resolve(host, cmd) {
        return why;
    }
    let before = snapshot(host);
    let status = match cmd.verb {
        Verb::Open => open(host, cmd),
        Verb::Set => set(host, cmd, rows),
        Verb::Control => control(host, cmd),
        Verb::Action => action(host, cmd),
        Verb::Show => show(host, cmd),
        Verb::Reveal => reveal(host, cmd, rows),
        Verb::Edit => edit(host, cmd),
        Verb::Book => book(host, cmd, rows),
        Verb::Play => play(host, cmd, rows),
        other => Status::error(
            UNRESOLVED,
            format!("`{}` is not a book verb", other.name()),
            "see `wb run --help`",
        ),
    };
    if !status.failed() {
        edit_rows(&before, &snapshot(host), rows);
    }
    status
}

/// A `show` that names a view by the dock's key, with the name the book writes.
fn spelled_pane(cmd: &Command) -> Option<Command> {
    let pane = cmd.get("pane").filter(|_| cmd.verb == Verb::Show)?;
    let book = super::print::book_spelling(pane);
    if book == pane {
        return None;
    }
    let mut out = cmd.clone();
    for a in &mut out.args {
        if a.name == "pane" {
            a.value = wb_verbs::Value::Text(book.clone());
        }
    }
    Some(out)
}

/// `edit file= find= with=`: one undoable text edit; the resolver has found the text once and checked the result.
fn edit(host: &mut Host, cmd: &Command) -> Status {
    let (file, find, with) = (
        cmd.get("file").unwrap_or_default(),
        cmd.get("find").unwrap_or_default(),
        cmd.get("with").unwrap_or_default(),
    );
    let old = snapshot(host)
        .into_iter()
        .find(|(n, _)| n == file)
        .map(|(_, t)| t)
        .unwrap_or_default();
    match write_text(host, file, &old.replacen(find, with, 1)) {
        Ok(()) => Status::Ok,
        Err(e) => e,
    }
}

/// `set param= value=` is the slider's release: a change on its number field, which is one edit of the literal. `set path=
/// value=` writes a builder literal by key path, as a Control with `to:` or a Grip does: one edit of the text.
fn set(host: &mut Host, cmd: &Command, rows: &mut Vec<Row>) -> Status {
    let value = cmd.get("value").unwrap_or_default();
    if let Some(param) = cmd.get("param") {
        let nodes = match (host.run.live(), host.run.bench()) {
            (Some(l), _) => l.slider_nodes(param),
            (None, Some(b)) => b.slider_nodes(param),
            (None, None) => None,
        };
        if let Some(node) = nodes
            .map(|(range, field)| if field != 0 { field } else { range })
            .filter(|n| *n != 0)
        {
            send(host, &ev(node, event::CHANGE_VALUE, value));
            return Status::Ok;
        }
        rows.push(Row::Note(format!(
            "no slider row is drawn for `{param}` (the workbench shows no `.params` or `.controls` pane), so its literal was written as an edit"
        )));
        return write_literal(host, |w| w.param_text(param, &BookValue::parse(value)));
    }
    let path = cmd.get("path").unwrap_or_default();
    write_literal(host, |w| w.path_text(path, &BookValue::parse(value)))
}

/// Writes what the resolver's world says a literal becomes.
fn write_literal(
    host: &mut Host,
    make: impl FnOnce(&BookWorld) -> Result<(String, String), wb_book::names::ProbeError>,
) -> Status {
    let made = with_world(host, |_, w, _| make(w));
    match made {
        Ok(Ok((file, text))) => match write_text(host, &file, &text) {
            Ok(()) => Status::Ok,
            Err(e) => e,
        },
        Ok(Err(e)) => Status::error("M003", e.message, "the written text must still check"),
        Err(e) => e,
    }
}

/// What the form drew for one Control: its elements' nodes by role, with the tag/type of the element.
struct Element {
    node: u32,
    role: String,
    number: bool,
}

/// The elements of Control `name` in a form's tree, in document order.
fn elements_of(dom: &DomNode, name: &str, out: &mut Vec<Element>) {
    if let Some(g) = dom.gestures.as_ref().and_then(|g| g.on.as_ref())
        && let Some(gen_) = read_generated(g)
        && gen_.control == name
    {
        out.push(Element {
            node: dom.id,
            role: gen_.role,
            number: dom.attrs.get("type").is_some_and(|t| t == "number"),
        });
    }
    for k in &dom.kids {
        elements_of(k, name, out);
    }
}

/// The nodes the generated form drew for Control `name`: a single Program's `controls` view, or a workbench's `.controls`.
fn control_elements(host: &Host, name: &str) -> Vec<Element> {
    let mut out = Vec::new();
    if let Some(l) = host.run.live() {
        if let Some(i) = l.views().iter().position(|v| v.generated)
            && let Some(dom) = l.view_dom(i)
        {
            elements_of(dom, name, &mut out);
        }
    } else if let Some(dom) = host.run.bench().and_then(|b| b.controls_dom()) {
        elements_of(dom, name, &mut out);
    }
    out
}

/// `control name= value=|press=|index= hold=`: the Control played through the form's own node, as a person would: a value
/// is a change on its input; `press=` taps a button (down, a display frame, up); `index=` holds a trigger for `hold=`
/// seconds of clock.
fn control(host: &mut Host, cmd: &Command) -> Status {
    let name = cmd.get("name").unwrap_or_default();
    let (kind, ty) = with_world(host, |_, _, names| {
        names
            .controls
            .iter()
            .find(|c| c.name == name)
            .map(|c| (c.kind.clone(), c.value.clone()))
    })
    .ok()
    .flatten()
    .unwrap_or_else(|| (String::new(), ValueTy::Any));
    let els = control_elements(host, name);
    let missing = |what: &str| {
        Status::error(
            UNRESOLVED,
            format!("the form draws no {what} for `{name}`"),
            "`names` lists the Controls the page can play; a `record` Control has no form",
        )
    };
    if let Some(button) = cmd.get("press") {
        let Some(el) = els.iter().find(|e| e.role == format!("button:{button}")) else {
            return missing(&format!("`{button}` button"));
        };
        return tap(host, el.node, 1.0 / super::clock::FPS as f64);
    }
    if let Some(index) = cmd.get("index") {
        let Some(el) = els.iter().find(|e| e.role == format!("trigger:{index}")) else {
            return missing(&format!("trigger {index}"));
        };
        let hold = cmd.get("hold").and_then(|h| h.parse::<f64>().ok()).unwrap_or(0.0);
        return tap(host, el.node, hold);
    }
    let value = cmd.get("value").unwrap_or_default();
    let node = match &ty {
        ValueTy::Member(_) => {
            let member = value.trim_start_matches('.');
            // radios take the member as their own element; a menu takes it as its value
            let radio = els.iter().find(|e| e.role == format!("option:{member}"));
            match radio {
                Some(r) => {
                    send(host, &ev(r.node, event::CHANGE_VALUE, "true"));
                    return Status::Ok;
                }
                None => {
                    if !send_value(host, &els, member) {
                        return missing(&format!("{kind} input"));
                    }
                    return Status::Ok;
                }
            }
        }
        _ if kind == "vector" => return vector(host, &els, value),
        _ => value,
    };
    if !send_value(host, &els, node) {
        return missing(&format!("{kind} input"));
    }
    Status::Ok
}

/// A vector's `value=<x>,<y>[,<z>]`: each component is a change on its own number field (a component left empty is left
/// as the form shows it, so `value=,0.5` moves y alone).
fn vector(host: &mut Host, els: &[Element], value: &str) -> Status {
    for (i, part) in value.split(',').enumerate() {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let role = format!("vec:{i}");
        let of_it: Vec<&Element> = els.iter().filter(|e| e.role == role).collect();
        let Some(e) = of_it.iter().find(|e| e.number).or(of_it.first()) else {
            return Status::error(
                UNRESOLVED,
                format!("the vector has no component {i}"),
                "a vector takes `value=<x>,<y>`, as many numbers as its components",
            );
        };
        send(host, &ev(e.node, event::CHANGE_VALUE, part));
    }
    Status::Ok
}

/// A change on the Control's value input: its number field when it has one (the slider's twin), else the one input.
/// False when the form drew no such input, so nothing was sent.
fn send_value(host: &mut Host, els: &[Element], text: &str) -> bool {
    let value_els: Vec<&Element> = els.iter().filter(|e| e.role == "value").collect();
    let target = value_els.iter().find(|e| e.number).or(value_els.first());
    let Some(e) = target else { return false };
    send(host, &ev(e.node, event::CHANGE_VALUE, text));
    true
}

/// A button or trigger held: down, the clock moves `seconds`, up.
/// A hold the clock may not make is refused before the pointer goes down, so no input is left held.
fn tap(host: &mut Host, node: u32, seconds: f64) -> Status {
    if let Err(e) = Host::check_move(seconds, "`hold=`") {
        return e;
    }
    send(host, &ev(node, event::POINTER_DOWN, ""));
    let _ = host.advance(seconds);
    send(host, &ev(node, event::POINTER_UP, ""));
    Status::Ok
}

/// `action name=`: the Run pane's button for it, pressed; the run worker slices it until it ends and its edits land.
fn action(host: &mut Host, cmd: &Command) -> Status {
    let name = cmd.get("name").unwrap_or_default();
    let list = match host.run.live_mut() {
        Some(l) => l.actions(),
        None => host.run.bench_mut().map(|b| b.actions()).unwrap_or_default(),
    };
    let spelled = |a: &crate::live::ActionInfo| {
        if a.part.is_empty() {
            a.name.clone()
        } else {
            format!("{}.{}", a.part, a.name)
        }
    };
    let Some(i) = list.iter().position(|a| spelled(a) == name) else {
        return Status::error(
            UNRESOLVED,
            format!("the run has no action `{name}`"),
            "`names` lists the actions",
        );
    };
    let Some(node) = host.run.action_node(i, false) else {
        return Status::error(
            UNRESOLVED,
            format!("the Run pane draws no button for `{name}`"),
            "the run may still be starting: `wait for=0.1` and try again",
        );
    };
    send(host, &ev(node, event::ACTIVATE, ""));
    Status::Ok
}

/// `open name=`: a package example is its Preset's button. A `pub let` of the entry is what the function picker would
/// choose, but the page runs the first Program of the file that has views and offers no other (its picker lists the
/// file's no-argument functions), so only that one can be opened; the others are refused, saying why.
fn open(host: &mut Host, cmd: &Command) -> Status {
    let name = cmd.get("name").unwrap_or_default();
    let programs = match with_world(host, |_, _, names| names.programs.clone()) {
        Ok(p) => p,
        Err(e) => return e,
    };
    if programs.iter().any(|p| p == name) {
        if programs.first().is_some_and(|p| p == name) {
            return Status::Ok;
        }
        return Status::error(
            UNRESOLVED,
            format!(
                "`{name}` is a Program of the file, but the page runs the first one ({}) and has no picker for the others",
                programs[0]
            ),
            "open it by moving its `pub let` first, or from a package example",
        );
    }
    let texts = host.editor.texts();
    let preset = (0..texts.len()).find_map(|i| {
        let t = texts.get(i)?;
        let stem = t.path.rsplit('/').next()?.trim_end_matches(".bench");
        (t.role == Role::Example && stem == name)
            .then(|| (t.package.clone().unwrap_or_default(), t.pkg as u32, t.path.clone()))
    });
    let Some((label, pkg, path)) = preset else {
        return Status::error(
            UNRESOLVED,
            format!("`{name}` is neither a Program the picker lists nor a Preset"),
            "`names` lists the Programs",
        );
    };
    let Some(node) = host.run.package_preset_node(&label, pkg, &path) else {
        return Status::error(
            UNRESOLVED,
            format!("the Run pane draws no Preset for `{name}`"),
            "the run may still be starting: `wait for=0.1` and try again",
        );
    };
    send(host, &ev(node, event::ACTIVATE, ""));
    Status::Ok
}

/// `show pane=`: the pane's tab, clicked.
fn show(host: &mut Host, cmd: &Command) -> Status {
    let spelled = super::print::book_spelling(cmd.get("pane").unwrap_or_default());
    let name = spelled.as_str();
    if name == "book" {
        return Status::Note("the Book pane is not drawn headless: `book page=<page>` prints a page".into());
    }
    let fixed = match name {
        "editor" => Some(crate::page::PANE_EDITOR),
        "run" => Some(crate::page::PANE_RUN),
        "diagnostics" => Some(crate::page::PANE_DIAGNOSTICS),
        "timeline" => Some(crate::page::PANE_TIMELINE),
        "debugger" => Some(crate::page::PANE_DEBUGGER),
        "ask" => Some(crate::page::PANE_ASK),
        _ => None,
    };
    let dock = host.editor.dock();
    // the book spells a workbench's view `<part>.<view>`; the dock names it as the workbench's `.show` does,
    // `<part>.view.<view>`
    let dock_name = name.split_once('.').map(|(part, view)| format!("{part}.view.{view}"));
    let ids = fixed.into_iter().chain(
        std::iter::once(name)
            .chain(dock_name.as_deref())
            .map(crate::page::view_pane_id),
    );
    let titles: Vec<String> = ids
        .filter_map(|id| dock.panes().iter().find(|p| p.id == id).map(|p| p.title.clone()))
        .collect();
    let mut tab = None;
    if let Some(dom) = dock.dom() {
        tab_of(dom, &titles, &mut tab);
    }
    match tab {
        Some(node) => {
            host.editor_event(node, event::CLICK, 0);
            Status::Ok
        }
        None => Status::error(
            UNRESOLVED,
            format!("the page shows no tab for pane `{name}`"),
            "it may be closed: open it from the Views menu, or `names` lists the panes",
        ),
    }
}

/// The first tab of the dock whose text is one of `titles`.
fn tab_of(n: &DomNode, titles: &[String], out: &mut Option<u32>) {
    if out.is_some() {
        return;
    }
    if n.attrs.get("role").is_some_and(|r| r == "tab") {
        let text: String = n
            .kids
            .iter()
            .filter_map(|k| match &k.kind {
                wb_ui::dom::Kind::Text(t) => Some(t.as_str()),
                _ => None,
            })
            .collect();
        if titles.contains(&text) {
            *out = Some(n.id);
            return;
        }
    }
    for k in &n.kids {
        tab_of(k, titles, out);
    }
}

/// `reveal file= name=|find=`: the Editor shows the file, and the selected lines are printed: a declaration from its doc
/// comment to the blank line after it, or the line the found text is on.
fn reveal(host: &mut Host, cmd: &Command, rows: &mut Vec<Row>) -> Status {
    let file = cmd.get("file").unwrap_or_default();
    let snap = snapshot(host);
    let Some((at, (_, text))) = snap.iter().enumerate().find(|(_, (n, _))| n == file) else {
        return Status::error(
            UNRESOLVED,
            format!("no file `{file}`"),
            "the Editor's picker lists the files",
        );
    };
    let lines: Vec<&str> = text.lines().collect();
    let line_of = |offset: usize| text[..offset.min(text.len())].matches('\n').count();
    let (from, to) = if let Some(find) = cmd.get("find") {
        let start = line_of(text.find(find).unwrap_or(0));
        let end = line_of(text.find(find).unwrap_or(0) + find.len().saturating_sub(1));
        (start, end)
    } else {
        let name = cmd.get("name").unwrap_or_default();
        let Some(start) = declaration_line(&lines, name) else {
            return Status::error(
                UNRESOLVED,
                format!("`{file}` declares no `{name}`"),
                "name a declaration",
            );
        };
        // from the doc comment above it to the line before the next blank one
        let mut first = start;
        while first > 0 && lines[first - 1].trim_start().starts_with("///") {
            first -= 1;
        }
        let end = (start..lines.len())
            .find(|&i| lines.get(i + 1).is_none_or(|l| l.trim().is_empty()))
            .unwrap_or(start);
        (first, end)
    };
    host.show_text(at);
    for l in &lines[from..=to.min(lines.len().saturating_sub(1))] {
        rows.push(Row::Pane {
            pane: "editor".into(),
            line: (*l).to_owned(),
        });
    }
    Status::Ok
}

/// The line a declaration of `name` starts on: a top-level `let`, `fn`, `ui`, `builder`..., or a `control`, `action` or `fn`
/// entry of a `ui` block.
fn declaration_line(lines: &[&str], name: &str) -> Option<usize> {
    const WORDS: &[&str] = &[
        "let", "fn", "ui", "builder", "language", "record", "enum", "union", "alias", "control", "action", "panel",
        "file", "frame",
    ];
    lines.iter().position(|l| {
        let mut words = l.split_whitespace().skip_while(|w| matches!(*w, "pub" | "export"));
        match (words.next(), words.next()) {
            (Some(k), Some(n)) if WORDS.contains(&k) => {
                n.trim_end_matches(|c: char| !c.is_alphanumeric() && c != '_')
                    .split(|c: char| !c.is_alphanumeric() && c != '_')
                    .next()
                    == Some(name)
            }
            _ => false,
        }
    })
}

/// `book page= [at=]`: the page's heading and its links, as rows of the Book pane.
fn book(host: &mut Host, cmd: &Command, rows: &mut Vec<Row>) -> Status {
    let page = cmd.get("page").unwrap_or_default();
    let Some(p) = host.book.page(page) else {
        return Status::error(
            UNRESOLVED,
            format!("no page `{page}`"),
            "the book's pages are listed by `wb show`",
        );
    };
    let pane = |line: String| Row::Pane {
        pane: "book".into(),
        line,
    };
    rows.push(pane(format!("# {}", p.title)));
    if let Some(s) = &p.summary {
        rows.push(pane(s.clone()));
    }
    for (target, line) in p.links() {
        rows.push(pane(format!("link {target}  (line {line})")));
    }
    Status::Ok
}

/// `play log=`: a run log of the book, played from the start. The run goes back to T = 0 (the Timeline's move, which
/// pauses it where it lands) and the log's inputs are logged again in order, as a recovery replays them; the run stands at
/// the last input's stamp. Only a single Program's run: a workbench's record is played by `wb bench play`.
fn play(host: &mut Host, cmd: &Command, rows: &mut Vec<Row>) -> Status {
    let path = cmd.get("log").unwrap_or_default();
    let text = host.book.log(path).unwrap_or_default();
    let log = match wb_base::parse(text)
        .map_err(|e| format!("{e:?}"))
        .and_then(|j| wb_run::RunLog::from_json(&j))
    {
        Ok(l) => l,
        Err(why) => {
            return Status::error(
                "M007",
                format!("`{path}` is not a run log: {why}"),
                "record the log with `wb play`",
            );
        }
    };
    if host.run.live().is_none() {
        return Status::error(
            UNRESOLVED,
            "`play log=` plays a single Program's run, and this page holds a workbench",
            "play a workbench's record with `wb bench play --replay`",
        );
    }
    // the page's own recovery, on the log: the editor core's copy of the log is the story, and a fresh run worker replays it
    // from its start (`START`, the text the run opened on, then each input)
    let (name, start) = match (host.editor.texts().entry(), host.run.live()) {
        (Some(e), Some(l)) => (e.path.clone(), l.opened_text().to_owned()),
        _ => return Status::error(NO_RUN, "there is no run to play the log on", "run `diagnostics`"),
    };
    let mut text = start.clone();
    let mut entries = vec![start_entry(&name, &start)];
    entries.extend(log.inputs.iter().map(|i| entry_of(i, &mut text)));
    host.editor.log_tail(wb_abi::LogTail { cut_to: 0, entries });
    host.recover();
    // the run stands on the story's last text; the Editor takes it too, so a later edit is made against it
    let in_editor = host.editor.texts().entry().map(|e| e.model.text.clone());
    if in_editor.as_deref() != Some(text.as_str()) {
        host.set_editor_text(&text);
    }
    rows.push(Row::At(super::exec::run_t(host)));
    Status::Ok
}
