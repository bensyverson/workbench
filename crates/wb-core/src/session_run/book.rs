//! The run worker's half of the book's verbs (the book design, section 3): `control`, `action`, `seek`, `pause` and
//! `resume`, which act on what the run worker drew or on the run's own clock. The editor core resolves a link first
//! (`wb_book::check_command`, the one set of rules `wb run` uses) and forwards the command as a `Request::Book`; the page
//! hands it to `SessionRun::book_frame`.
//!
//! A control is played through the node the form drew, as a person would: the plan ([`control_plan`]) is the events to
//! send and the time between them, read off the form's own tree. The headless page runs the same plan on its virtual
//! clock; the page's run worker sends its first events at once and the rest as display frames pass
//! ([`SessionRun::book_frame`], [`SessionRun::release_due`]).

use super::SessionRun;
use super::frames::patches_frame;
use wb_abi::schema::event;
use wb_abi::{Event, Frame, Request};
use wb_ui::controls_view::read_generated;
use wb_ui::dom::DomNode;
use wb_verbs::{Command, Verb};

/// The pointer a link plays with: one finger.
const POINTER: u32 = 1;

/// A tap lasts one display frame.
pub const TAP_SECONDS: f64 = 1.0 / 60.0;

/// The most seconds one move of the clock may make: a held trigger's `hold=`, a `wait` or `@<T>` of the headless page. The
/// page and the headless page refuse a longer one alike, before the pointer goes down.
pub const MOST_SECONDS_A_MOVE: f64 = 3600.0;

/// An event on a node, as the page forwards one.
pub fn node_event(node: u32, kind: u32, value: &str) -> Event {
    Event {
        node,
        target: node,
        kind,
        mods: 0,
        pointer: POINTER,
        x: 0.0,
        y: 0.0,
        box_w: 0.0,
        box_h: 0.0,
        value: value.to_owned(),
        under: Vec::new(),
    }
}

/// One step of a played control.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    /// An event on a node of the form.
    Send(Event),
    /// Time passes: the clock moves this many seconds.
    Wait(f64),
}

/// What the form drew for one Control: one element's node, its role (`value`, `button:<field>`, `trigger:<i>`,
/// `option:<member>`, `vec:<i>`) and whether it is a number field.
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

impl SessionRun {
    /// The elements the generated form drew for Control `name`: a single Program's `controls` view, or a workbench's
    /// `.controls`.
    fn control_elements(&self, name: &str) -> Vec<Element> {
        let mut out = Vec::new();
        if let Some(l) = self.live() {
            if let Some(i) = l.views().iter().position(|v| v.generated)
                && let Some(dom) = l.view_dom(i)
            {
                elements_of(dom, name, &mut out);
            }
        } else if let Some(dom) = self.bench().and_then(|b| b.controls_dom()) {
            elements_of(dom, name, &mut out);
        }
        out
    }

    /// How `control name= value=|press=|index= hold=` is played on the form now drawn: the events to send and the time
    /// between them. A refusal says what the form lacks. The one-form rule is judged here and not at parse time: a
    /// `.record` Control's fields take any of these names, so only the run knows whether `press=` is a form or a field.
    pub fn control_plan(&self, cmd: &Command) -> Result<Vec<Act>, String> {
        let name = cmd.get("name").unwrap_or_default();
        let els = self.control_elements(name);
        // a bare `<field>=<value>` argument is a record Control's field: any name the verb does not name
        let bare_field = cmd
            .args
            .iter()
            .any(|a| !cmd.verb.spec().arg_names().any(|n| n == a.name));
        let forms = [
            cmd.has("value") || bare_field,
            cmd.has("press"),
            cmd.has("index") || cmd.has("hold"),
        ];
        let given = forms.iter().filter(|f| **f).count();
        if given > 1 {
            return Err("control takes one of value=, press=, index=&hold= or a record Control's fields".into());
        }
        // a form Control needs its form; a record Control draws no elements and is refused below, in its own words
        if given == 0 && !els.is_empty() {
            return Err(format!(
                "`{name}` is played with one of value=, press=, index=&hold=; `names` lists what it takes"
            ));
        }
        let missing = |what: &str| {
            format!(
                "the form draws no {what} for `{name}` (`names` lists the Controls the page can play; a `record` Control has no form)"
            )
        };
        let held = |node: u32, seconds: f64| {
            vec![
                Act::Send(node_event(node, event::POINTER_DOWN, "")),
                Act::Wait(seconds),
                Act::Send(node_event(node, event::POINTER_UP, "")),
            ]
        };
        if let Some(button) = cmd.get("press") {
            let el = els
                .iter()
                .find(|e| e.role == format!("button:{button}"))
                .ok_or_else(|| missing(&format!("`{button}` button")))?;
            return Ok(held(el.node, TAP_SECONDS));
        }
        if let Some(index) = cmd.get("index") {
            let el = els
                .iter()
                .find(|e| e.role == format!("trigger:{index}"))
                .ok_or_else(|| missing(&format!("trigger {index}")))?;
            let hold = cmd.get("hold").and_then(|h| h.parse::<f64>().ok()).unwrap_or(0.0);
            return Ok(held(el.node, hold));
        }
        let value = cmd.get("value").unwrap_or_default();
        let change = |node: u32, text: &str| Act::Send(node_event(node, event::CHANGE_VALUE, text));
        // a member is written `.name`: radios take it as their own element, a menu as its value
        let member = value
            .strip_prefix('.')
            .filter(|m| m.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_'));
        if let Some(member) = member
            && let Some(radio) = els.iter().find(|e| e.role == format!("option:{member}"))
        {
            return Ok(vec![change(radio.node, "true")]);
        }
        if els.iter().any(|e| e.role.starts_with("vec:")) {
            // each component is a change on its own number field (one left empty stays as the form shows it)
            let mut acts = Vec::new();
            for (i, part) in value.split(',').enumerate() {
                let part = part.trim();
                if part.is_empty() {
                    continue;
                }
                let role = format!("vec:{i}");
                let of_it: Vec<&Element> = els.iter().filter(|e| e.role == role).collect();
                let Some(e) = of_it.iter().find(|e| e.number).or(of_it.first()) else {
                    return Err(format!(
                        "the vector has no component {i} (a vector takes `value=<x>,<y>`, as many numbers as its components)"
                    ));
                };
                acts.push(change(e.node, part));
            }
            return Ok(acts);
        }
        let value_els: Vec<&Element> = els.iter().filter(|e| e.role == "value").collect();
        let target = value_els
            .iter()
            .find(|e| e.number)
            .or(value_els.first())
            .ok_or_else(|| missing("input"))?;
        Ok(vec![change(target.node, member.unwrap_or(value))])
    }

    /// The node of action `name`'s button, as the Run pane draws it (`<part>.<name>` in a workbench).
    pub fn action_named(&mut self, name: &str) -> Result<u32, String> {
        let list = match self.live_mut() {
            Some(l) => l.actions(),
            None => self.bench_mut().map(|b| b.actions()).unwrap_or_default(),
        };
        let spelled = |a: &crate::live::ActionInfo| {
            if a.part.is_empty() {
                a.name.clone()
            } else {
                format!("{}.{}", a.part, a.name)
            }
        };
        let Some(i) = list.iter().position(|a| spelled(a) == name) else {
            return Err(format!("the run has no action `{name}` (`names` lists the actions)"));
        };
        self.action_node(i, false)
            .ok_or_else(|| format!("the Run pane draws no button for `{name}` (the run may still be starting)"))
    }

    /// [`book_frame`](Self::book_frame) for a command written as a `wb:` URL (a `Request::Book`'s). A command the run cannot
    /// do, or text that is no command, is told to the editor core as a [`Request::BookRefused`], which says why in the pane.
    pub fn book_url_frame(&mut self, url: &str) -> Frame {
        self.sync_wall();
        let done = wb_verbs::parse_url(url, wb_verbs::Surface::Link)
            .map_err(|e| e.message)
            .and_then(|cmd| self.book_frame(&cmd));
        done.unwrap_or_else(|message| Frame {
            requests: vec![Request::BookRefused { message }],
            ..Frame::default()
        })
    }

    /// Does the run-owned verb `cmd` as the page's run worker does it: the events that can go now are sent, the rest wait
    /// for display frames. `Err` is why nothing happened. Other verbs are the editor core's.
    pub fn book_frame(&mut self, cmd: &Command) -> Result<Frame, String> {
        let mut out = Frame::default();
        match cmd.verb {
            Verb::Control => {
                let plan = self.control_plan(cmd)?;
                // a hold the clock may not make is refused before the pointer goes down, so no input is left held
                let held: f64 = plan
                    .iter()
                    .filter_map(|a| match a {
                        Act::Wait(s) => Some(*s),
                        Act::Send(_) => None,
                    })
                    .sum();
                if held.is_nan() || held > MOST_SECONDS_A_MOVE {
                    return Err(format!(
                        "`hold=` of {held} seconds is more than one move may make ({MOST_SECONDS_A_MOVE}); hold in steps of an hour or less"
                    ));
                }
                let mut waited = 0.0;
                for act in plan {
                    match act {
                        Act::Wait(s) => waited += s,
                        Act::Send(ev) if waited <= 0.0 => merge(&mut out, self.event_frame(&ev)),
                        Act::Send(ev) => self.book_pending.push((waited, ev)),
                    }
                }
                // a hold that waits needs display frames: the page is told
                out.requests.extend(self.requests());
            }
            Verb::Action => {
                let node = self.action_named(cmd.get("name").unwrap_or_default())?;
                merge(&mut out, self.event_frame(&node_event(node, event::ACTIVATE, "")));
            }
            Verb::Seek => {
                let t = cmd.get("t").and_then(|t| t.parse::<f64>().ok()).unwrap_or(0.0);
                if self.timeline().is_none() {
                    return Err("the run has no timeline to seek (a demand run, or none)".into());
                }
                // scrubbing is looking: the run pauses where it lands, as the Timeline pane's Seek does
                self.pause();
                let patches = self.seek(t);
                merge(&mut out, Some(patches_frame(patches)));
                out.patches.extend(self.pane_patches());
                out.requests.extend(self.requests());
            }
            Verb::Pause => {
                self.pause();
                out.patches.extend(self.pane_patches());
                out.requests.extend(self.requests());
            }
            Verb::Resume => {
                self.resume();
                out.patches.extend(self.pane_patches());
                out.requests.extend(self.requests());
            }
            other => return Err(format!("`{}` is not a verb the run worker does", other.name())),
        }
        Ok(out)
    }

    /// The events a played control left for later whose time has come, after `seconds` of display time passed.
    pub(super) fn release_due(&mut self, seconds: f64) -> Frame {
        let mut out = Frame::default();
        let pending = std::mem::take(&mut self.book_pending);
        for (left, ev) in pending {
            let left = left - seconds;
            if left <= 0.0 {
                merge(&mut out, self.event_frame(&ev));
            } else {
                self.book_pending.push((left, ev));
            }
        }
        out
    }
}

/// Adds what `more` drew to `into`.
fn merge(into: &mut Frame, more: Option<Frame>) {
    let Some(more) = more else { return };
    into.patches.extend(more.patches);
    into.requests.extend(more.requests);
    if !more.commits.is_empty() {
        into.commit_moves = more.commit_moves;
        into.commits.extend(more.commits);
    }
}
