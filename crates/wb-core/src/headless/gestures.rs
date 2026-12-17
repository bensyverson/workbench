//! Gestures on views, as a person makes them (the wb run design, section 3 and its correction): `press`, `hold`, `release`,
//! `drag` and `key`. An element is named by its key path (`el=<pane>/<seg>/<seg>`, an unkeyed node by its place among its
//! siblings), by its label, by the literal a Grip writes (`grip=<address>`) or by a place (`view=` with `at=`). Each
//! gesture is then built as the page builds it (`web/dom.js`: the node that listens, the element hit, the point in the
//! marked box, the box's size) and sent through the core's own routing (`Host::live_event`), never as a raw input. A key
//! goes through the run worker's key table, as the page matches it.
//!
//! A headless page has no layout, so a view's box is a fixed size (`BOX_WIDTH` wide, in the frame's proportions for a
//! framed view, `UNFRAMED_HEIGHT` high otherwise). What is under a point is the nearest element that takes a gesture, landed
//! within `HIT_RADIUS` pixels. A pointer's `under` list (what a record drag reads to find its target) holds the painted
//! shapes at the point, the one drawn last first; an HTML box has no position here, so it is in none.

use super::addressing::{Entry, Takes, Target, views};
use super::codes::{KEY_UNBOUND, NOTHING_HEARS};
use super::exec::seconds;
use super::host::Host;
use super::resolve::{listener, point_arg, resolve, some, unresolved};
use super::{Row, Status};
use wb_abi::schema::{event, key_mods};
use wb_abi::{Event, KeyTable};
use wb_ui::drag::DRAG_SLOP;

/// The pointers held on views and the next id one is given.
#[derive(Default)]
pub(crate) struct State {
    held: Vec<Held>,
    pointers: u32,
}

/// A pointer that is down: where the page sends its moves and its release.
struct Held {
    pointer: u32,
    /// The node that heard the press, and the one that hears the pointer's moves and release (the press's, when it
    /// captures the pointer, else the nearest listener to the element).
    captor: u32,
    target: u32,
    at: [f64; 2],
    size: [f64; 2],
    /// The element, for `release el=`.
    path: String,
    moved: bool,
    /// Whether the element drags a record, whose events say what is under the pointer.
    drags: bool,
    /// Where a click goes when the pointer is let go without a move.
    click: Option<u32>,
    up: Option<u32>,
}

fn pointer_event(kind: u32, node: u32, target: u32, pointer: u32, at: [f64; 2], size: [f64; 2]) -> Event {
    Event {
        node,
        target,
        kind,
        mods: 0,
        pointer,
        x: at[0] as f32,
        y: at[1] as f32,
        box_w: size[0] as f32,
        box_h: size[1] as f32,
        value: String::new(),
        under: Vec::new(),
    }
}

/// The ids of what is painted at `at` (a point of the box `captor`'s layer reports in), the one drawn last first, as the
/// page's `elementsFromPoint` lists them: each layer of the pane, the top layer first.
fn under_at(host: &Host, captor: u32, at: [f64; 2], size: [f64; 2]) -> Vec<u32> {
    let views = views(host);
    let Some(from) = views.iter().find(|v| v.entries.iter().any(|e| e.id == captor)) else {
        return Vec::new();
    };
    let local = from
        .extent
        .as_ref()
        .and_then(|e| wb_ui::events::frame_point(at, size, e))
        .unwrap_or(at);
    let px = from.to_pane(local);
    let mut out = Vec::new();
    for v in views.iter().rev().filter(|v| v.pane == from.pane) {
        let p = v.local(px);
        out.extend(v.entries.iter().rev().filter(|e| e.paints(v, p)).map(|e| e.id));
    }
    out
}

/// A pointer's event on the held element, with what is under it for a record drag.
fn held_event(host: &Host, kind: u32, node: u32, h: &Held) -> Event {
    let mut ev = pointer_event(kind, node, h.target, h.pointer, h.at, h.size);
    if h.drags {
        ev.under = under_at(host, h.captor, h.at, h.size);
    }
    ev
}

/// Sends an event through the core's routing and carries what it asks.
fn send(host: &mut Host, ev: &Event) {
    let f = host.live_event(ev);
    host.carry_run(f);
}

/// One display frame passes, as a pointer's moves are heard one a frame.
fn frame(host: &mut Host) {
    let _ = host.advance(1.0 / super::clock::FPS as f64);
}

/// The text of every file the editor holds, by path.
fn snapshot(host: &Host) -> Vec<(String, String)> {
    let texts = host.editor.texts();
    (0..texts.len())
        .filter_map(|i| texts.get(i))
        .map(|t| {
            let name = t.package.as_ref().map_or(t.path.clone(), |l| format!("{l}/{}", t.path));
            (name, t.model.text.clone())
        })
        .collect()
}

/// What changed between two snapshots, one row a line: the line number, as it was and as it is.
fn edit_rows(before: &[(String, String)], after: &[(String, String)], rows: &mut Vec<Row>) {
    for (path, new) in after {
        let Some((_, old)) = before.iter().find(|(p, _)| p == path) else {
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
        let (old_mid, new_mid) = (&a[head..a.len() - tail], &b[head..b.len() - tail]);
        for i in 0..old_mid.len().max(new_mid.len()) {
            rows.push(Row::Edit {
                file: path.clone(),
                line: head + i + 1,
                old: old_mid.get(i).map_or("", |l| l.trim()).to_owned(),
                new: new_mid.get(i).map_or("", |l| l.trim()).to_owned(),
            });
        }
    }
}

/// Runs a gesture and reports the edits it made to the files.
fn editing(host: &mut Host, rows: &mut Vec<Row>, run: impl FnOnce(&mut Host, &mut Vec<Row>) -> Status) -> Status {
    let before = snapshot(host);
    let status = run(host, rows);
    edit_rows(&before, &snapshot(host), rows);
    status
}

fn nothing_hears(t: &Target, what: &str) -> Status {
    Status::error(
        NOTHING_HEARS,
        format!("nothing at `{}` listens to {what}", t.entry.path),
        "`names` lists the elements that take a gesture",
    )
}

/// The pointer goes down on the target and is held.
fn down(host: &mut Host, t: &Target) -> Result<u32, Status> {
    let Some(node) = listener(t, event::POINTER_DOWN) else {
        return Err(nothing_hears(t, "a press"));
    };
    host.gestures.pointers += 1;
    let pointer = host.gestures.pointers;
    let (at, size) = (t.start(), t.size);
    send(
        host,
        &pointer_event(event::POINTER_DOWN, node, t.entry.id, pointer, at, size),
    );
    // a node that hears a pointer's moves holds it from the press (the page captures it)
    let hears = |kind: u32| t.entry.chain.iter().find(|(_, k)| k.contains(&kind)).map(|(id, _)| *id);
    let captures = t
        .entry
        .chain
        .iter()
        .any(|(id, k)| *id == node && (k.contains(&event::POINTER_MOVE) || k.contains(&event::POINTER_CANCEL)));
    host.gestures.held.push(Held {
        pointer,
        captor: if captures {
            node
        } else {
            hears(event::POINTER_MOVE).unwrap_or(node)
        },
        target: if captures { node } else { t.entry.id },
        at,
        size,
        path: t.entry.path.clone(),
        moved: false,
        // a sender inside a drag's handle takes a press, and the drag is its holder's (`[gesture.one]`)
        drags: matches!(t.entry.takes, Takes::Drag | Takes::Press) && hears(event::POINTER_MOVE).is_some(),
        click: hears(event::ACTIVATE),
        up: if captures { Some(node) } else { hears(event::POINTER_UP) },
    });
    Ok(pointer)
}

/// The pointer is let go where it is, and a click follows a pointer that never moved.
fn up(host: &mut Host, pointer: u32) {
    let Some(i) = host.gestures.held.iter().position(|h| h.pointer == pointer) else {
        return;
    };
    let h = host.gestures.held.remove(i);
    if let Some(node) = h.up {
        let ev = held_event(host, event::POINTER_UP, node, &h);
        send(host, &ev);
    }
    if !h.moved
        && let Some(node) = h.click
    {
        send(
            host,
            &pointer_event(event::ACTIVATE, node, h.target, h.pointer, h.at, h.size),
        );
    }
}

/// A pointer whose node a rebuild removed is cancelled, as the page does when the capture is lost (`lostpointercapture` in
/// `web/dom.js`): the cancel names the removed node and carries no point, and the pointer is no longer held.
pub(crate) fn cancel_gone(host: &mut Host) {
    if host.gestures.held.iter().all(|h| host.mirror.has(h.captor)) {
        return;
    }
    let (kept, gone): (Vec<Held>, Vec<Held>) = std::mem::take(&mut host.gestures.held)
        .into_iter()
        .partition(|h| host.mirror.has(h.captor));
    host.gestures.held = kept;
    for h in gone {
        let ev = pointer_event(event::POINTER_CANCEL, h.captor, h.captor, h.pointer, [0.0; 2], [0.0; 2]);
        send(host, &ev);
        host.notes.push(format!(
            "the pointer held on `{}` was cancelled: its element is gone from the page",
            h.path
        ));
    }
}

fn moved_to(host: &mut Host, pointer: u32, at: [f64; 2]) {
    let Some(i) = host.gestures.held.iter().position(|h| h.pointer == pointer) else {
        return;
    };
    host.gestures.held[i].at = at;
    host.gestures.held[i].moved = true;
    let h = &host.gestures.held[i];
    let ev = held_event(host, event::POINTER_MOVE, h.captor, h);
    send(host, &ev);
    frame(host);
}

/// The seconds a `for=` asks for, checked before anything goes down: a bad one refuses the gesture whole.
fn for_seconds(cmd: &wb_verbs::Command) -> Result<Option<f64>, Status> {
    cmd.get("for").map(|_| seconds(cmd, "for")).transpose()
}

fn clock_for(host: &mut Host, secs: Option<f64>, rows: &mut Vec<Row>) -> Result<(), Status> {
    let Some(s) = secs else {
        return Ok(());
    };
    host.advance(s)?;
    rows.push(Row::At(super::exec::run_t(host)));
    Ok(())
}

/// `press`: pointer down and up at one instant.
pub(crate) fn press(host: &mut Host, cmd: &wb_verbs::Command, rows: &mut Vec<Row>) -> Status {
    let t = match resolve(host, cmd) {
        Ok(t) => t,
        Err(e) => return e,
    };
    editing(host, rows, |host, _| match down(host, &t) {
        Ok(p) => {
            up(host, p);
            Status::Ok
        }
        Err(e) => e,
    })
}

/// `hold`: pointer down; up after `for` seconds when it is given, else when `release` says.
pub(crate) fn hold(host: &mut Host, cmd: &wb_verbs::Command, rows: &mut Vec<Row>) -> Status {
    let t = match resolve(host, cmd) {
        Ok(t) => t,
        Err(e) => return e,
    };
    let secs = match for_seconds(cmd) {
        Ok(s) => s,
        Err(e) => return e,
    };
    editing(host, rows, |host, rows| {
        let p = match down(host, &t) {
            Ok(p) => p,
            Err(e) => return e,
        };
        if secs.is_none() {
            return Status::Ok;
        }
        let status = match clock_for(host, secs, rows) {
            Ok(()) => Status::Ok,
            Err(e) => e,
        };
        up(host, p);
        status
    })
}

/// `release`: the pointer let go on an element, or every pointer held.
pub(crate) fn release(host: &mut Host, cmd: &wb_verbs::Command, rows: &mut Vec<Row>) -> Status {
    let named = cmd.has("el") || cmd.has("label") || cmd.has("grip") || cmd.has("at");
    let pointers: Vec<u32> = if named {
        let t = match resolve(host, cmd) {
            Ok(t) => t,
            Err(e) => return e,
        };
        host.gestures
            .held
            .iter()
            .filter(|h| h.path == t.entry.path)
            .map(|h| h.pointer)
            .collect()
    } else {
        host.gestures.held.iter().map(|h| h.pointer).collect()
    };
    if pointers.is_empty() {
        let held: Vec<String> = host.gestures.held.iter().map(|h| format!("el={}", h.path)).collect();
        return unresolved(
            "nothing is held there".to_owned(),
            if held.is_empty() {
                "a `hold` without `for=` holds until a `release`; none is held".to_owned()
            } else {
                format!("held: {}", some(held))
            },
        );
    }
    editing(host, rows, |host, _| {
        for p in pointers {
            up(host, p);
        }
        Status::Ok
    })
}

/// The points a drag goes through, in frame units.
fn waypoints(t: &Target, cmd: &wb_verbs::Command) -> Result<Vec<[f64; 2]>, Status> {
    if let Some(text) = cmd.get("to") {
        return Ok(vec![point_arg("to", text)?]);
    }
    if let Some(text) = cmd.get("by") {
        let [dx, dy] = point_arg("by", text)?;
        let Some([x, y]) = t.point else {
            return Err(unresolved(
                format!("`{}` has no landed point to move by", t.entry.path),
                "give the destination: `to=<x>,<y>` or `path=<x>,<y>;<x>,<y>`".to_owned(),
            ));
        };
        return Ok(vec![[x + dx, y + dy]]);
    }
    let list = cmd.get("path").unwrap_or("");
    list.split(';').map(|p| point_arg("path", p.trim())).collect()
}

/// Whether `e` is one `wb run` could ever find under a pointer in its own tree: a filled shape it paints (or a
/// lifted shape's cover about its point), a gesture of its own weighed by its shapes' boxes, or any of those inside
/// it — an `over:` on a `<g>` is found where its children paint (`[drag.skip]`). An HTML box has no position
/// here, nor a path, text, a stroke-only shape or an image: those are found nowhere (the page finds them).
fn can_be_found(e: &Entry, tree: &[&Entry]) -> bool {
    let own = e.cover.is_some()
        || e.lifted.as_ref().is_some_and(|(_, cover)| cover.is_some())
        || (e.takes != Takes::Nothing && !e.regions.is_empty());
    own || tree
        .iter()
        .any(|o| o.path.starts_with(&(e.path.clone() + "/")) && can_be_found(o, tree))
}

/// The note a record drag ends with when the pointer is let go over no `over:` target (leaf iX318x, YNbs0n):
/// the view it names and its targets. A target of a kind `wb run` cannot hit-test is found nowhere, however the
/// drag is let go; a target it can hit-test is missed only when the pointer is let go over none.
fn missed_target(host: &Host, t: &Target, last: [f64; 2]) -> Option<String> {
    let views = views(host);
    let pane = views
        .iter()
        .find(|v| v.entries.iter().any(|e| e.id == t.entry.id))
        .map(|v| v.pane.clone())?;
    // one tree a layer gives: an `over:` is weighed against its own tree, a stacked pane's layers sharing paths
    let trees: Vec<Vec<&Entry>> = views
        .iter()
        .filter(|v| v.pane == pane)
        .map(|v| v.entries.iter().collect())
        .collect();
    let overs: Vec<(&Entry, &[&Entry])> = trees
        .iter()
        .flat_map(|tree| tree.iter().filter(|e| e.over).map(move |e| (*e, tree.as_slice())))
        .collect();
    if overs.is_empty() {
        return None;
    }
    let found = under_at(host, t.entry.id, last, t.size)
        .iter()
        .any(|id| overs.iter().any(|(e, _)| e.id == *id));
    if found {
        return None;
    }
    let mut paths: Vec<String> = Vec::new();
    for (e, _) in &overs {
        let line = format!("el={}", e.path);
        if !paths.contains(&line) {
            paths.push(line);
        }
    }
    if overs.iter().all(|(e, tree)| can_be_found(e, tree)) {
        Some(format!(
            "no target was found under the pointer: the view `{pane}` declares drop targets ({}), and none was under the pointer where the drag was let go",
            some(paths)
        ))
    } else {
        Some(format!(
            "no target was found under the pointer: the view `{pane}`'s drop targets ({}) are of kinds `wb run` cannot hit-test — an HTML box has no position here, nor a path, text, a stroke-only shape or an image — so a drag finds none however it is let go",
            some(paths)
        ))
    }
}

/// `drag`: pointer down on the element, moves to the destination one frame each, and up there.
pub(crate) fn drag(host: &mut Host, cmd: &wb_verbs::Command, rows: &mut Vec<Row>) -> Status {
    let t = match resolve(host, cmd) {
        Ok(t) => t,
        Err(e) => return e,
    };
    // A Grip the page draws disabled (its `wb-disabled` code) holds nothing on a press: a drag on it is refused with
    // the code the page draws, rather than answering ok for a gesture that writes nothing (`[grip.disabled]`).
    if let Some(code) = &t.entry.disabled {
        let at = t.entry.writes.first().map_or(t.entry.path.as_str(), String::as_str);
        return match code.as_str() {
            "H011" => Status::error(
                "H011",
                format!(
                    "the Grip at {at} is drawn disabled on the page: its target has no literal to write, because the path's argument is computed or the step was left out of the Program"
                ),
                "write the step in the Program file with a literal: `.<field>(<literal>)`",
            ),
            other => Status::error(
                other,
                format!("the Grip at {at} is drawn disabled on the page ({other})"),
                format!("the page draws the handle disabled for this reason; `wb help {other}` says what it means"),
            ),
        };
    }
    let points = match waypoints(&t, cmd) {
        Ok(p) => p,
        Err(e) => return e,
    };
    let steps = match cmd.get("steps") {
        None => 1,
        Some(s) => match s.parse::<usize>() {
            Ok(n) if n >= 1 => n,
            _ => {
                return unresolved(
                    format!("`steps={s}` is not a count"),
                    "write a whole number of moves for each leg: `steps=5`".to_owned(),
                );
            }
        },
    };
    if listener(&t, event::POINTER_MOVE).is_none() {
        return nothing_hears(&t, "a drag");
    }
    // a record drag only reads what is under the pointer for its target (`[drag.record]`)
    let record = matches!(t.entry.takes, Takes::Drag | Takes::Press);
    editing(host, rows, |host, rows| {
        let p = match down(host, &t) {
            Ok(p) => p,
            Err(e) => return e,
        };
        let press = t.start();
        let mut from = press;
        let mut last = from;
        // the farthest the pointer gets from the press: a drag begins only once it is DRAG_SLOP px away
        let mut reach = 0.0_f64;
        for to in points {
            let to = t.to_px(to);
            reach = reach.max((to[0] - press[0]).hypot(to[1] - press[1]));
            for k in 1..=steps {
                let f = k as f64 / steps as f64;
                moved_to(
                    host,
                    p,
                    [from[0] + (to[0] - from[0]) * f, from[1] + (to[1] - from[1]) * f],
                );
            }
            from = to;
            last = to;
        }
        // what a person's pointer finds where the drag is let go: a record drag over no `over:` target in a view
        // that declares one names the view and its targets, rather than being silent
        // a drag that never began is a click, and the kit sends it no record (`[drag.slop]`): say so, not "missed"
        let note = if !record {
            None
        } else if reach < DRAG_SLOP {
            Some(format!(
                "the pointer moved {reach:.1} px, under the {DRAG_SLOP} px slop, so this was a click and not a drag: no record was sent. Drag farther than {DRAG_SLOP} px, or `press` for a click"
            ))
        } else {
            missed_target(host, &t, last)
        };
        up(host, p);
        rows.push(Row::At(super::exec::run_t(host)));
        match note {
            Some(note) => Status::Note(note),
            None => Status::Ok,
        }
    })
}

/// `key`: the key goes down through the run worker's key table, and up after `for` seconds if given, else at once.
pub(crate) fn key(host: &mut Host, cmd: &wb_verbs::Command, rows: &mut Vec<Row>) -> Status {
    let secs = match for_seconds(cmd) {
        Ok(s) => s,
        Err(e) => return e,
    };
    let code = cmd.get("code").unwrap_or("");
    let table = KeyTable::decode(&host.run_keys).unwrap_or_default();
    let letter = code.strip_prefix("Key").filter(|l| l.len() == 1).map(str::to_lowercase);
    let entry = table.entries.iter().position(|e| {
        (e.mods == 0 || e.mods == key_mods::ANY)
            && (e.code == code || (!e.key.is_empty() && letter.as_deref() == Some(e.key.to_lowercase().as_str())))
    });
    let Some(entry) = entry else {
        let codes: Vec<String> = table.entries.iter().map(|e| e.code.clone()).collect();
        return Status::error(
            KEY_UNBOUND,
            format!("the page routes no key `{code}`"),
            if codes.is_empty() {
                "this run publishes no keys: a Control takes one with `key:`".to_owned()
            } else {
                format!("the keys are {}", some(codes))
            },
        );
    };
    let key_event = |kind: u32| Event {
        node: 0,
        target: 0,
        kind,
        mods: 0,
        pointer: if kind == event::KEY_DOWN { entry as u32 + 1 } else { 0 },
        x: 0.0,
        y: 0.0,
        box_w: 0.0,
        box_h: 0.0,
        value: code.to_owned(),
        under: Vec::new(),
    };
    editing(host, rows, |host, rows| {
        send(host, &key_event(event::KEY_DOWN));
        let status = match clock_for(host, secs, rows) {
            Ok(()) => Status::Ok,
            Err(e) => e,
        };
        send(host, &key_event(event::KEY_UP));
        status
    })
}
