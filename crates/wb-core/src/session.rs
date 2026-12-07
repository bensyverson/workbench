//! The session: the open document, what the page shows of it, and every call the page makes.
//! Each call answers with one [`Frame`] of everything it changed.

use crate::model::{Finding, Model, Step, finding_at, from_utf16};
use crate::nodes::Nodes;
use crate::page;
use crate::result::{Outcome, render};
use crate::run::{from_wire, run_job};
use bench_wasm::engine::Compiler;
use std::cell::RefCell;
use wb_abi::schema::{event, flags, mime, severity};
use wb_abi::{EditStep, Frame, Request, RunDecodeError, RunJob, RunReport, Span16, Window};
use wb_base::Severity;
use wb_bundle::{Doc, build};

/// Quiet time after the last edit before the document is checked and the function run again.
pub const SETTLE_MS: f64 = 250.0;
/// Lines with text and spans in a frame until the page says which it is looking at.
const DEFAULT_WINDOW: (usize, usize) = (0, 120);
/// Diagnostics a frame carries for underlines; the findings list is cut by the same limit.
const MAX_DIAGS: usize = 500;

/// A call that could not be applied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// The range is not on character boundaries of the core's text.
    Range,
}

/// What the page's chrome shows now, to patch only what changed.
#[derive(Default)]
struct Shown {
    functions: Option<Vec<String>>,
    findings: Option<Vec<Finding>>,
    status: String,
}

pub struct Session {
    model: Model,
    name: String,
    win: (usize, usize),
    nodes: Nodes,
    shown: Shown,
    chosen: Option<String>,
    settle_due: Option<f64>,
    /// The checker's findings for the current text; `None` once an edit makes them stale.
    checked: Option<Vec<Finding>>,
    notice: Option<String>,
    requests: Vec<Request>,
    /// The compiled-code engine the thin layer provides, if it does; the run goes through it.
    compiler: Option<RefCell<Compiler>>,
    /// The settled check and run is asked of the host (a run worker) instead of done here.
    remote: bool,
    /// The tag of the latest run request.
    job: u32,
    /// The run request the host has not answered; an edit clears it, so its report is dropped.
    running: Option<u32>,
}

impl Default for Session {
    fn default() -> Session {
        Session::new()
    }
}

impl Session {
    /// A session whose runs go through `compiler`, the page's host of compiled code.
    pub fn with_compiler(mut self, compiler: Compiler) -> Session {
        self.compiler = Some(RefCell::new(compiler));
        self
    }

    pub fn new() -> Session {
        Session {
            model: Model::default(),
            name: "page.bench".into(),
            win: DEFAULT_WINDOW,
            nodes: Nodes::new(0),
            shown: Shown::default(),
            chosen: None,
            settle_due: None,
            checked: None,
            notice: None,
            requests: Vec::new(),
            compiler: None,
            remote: false,
            job: 0,
            running: None,
        }
    }

    /// A session that never runs a program: at each settle it asks the host for a run
    /// (`Request::Run`) and paints the report that answers (`apply_report`). An edit while a run
    /// is out asks the host to stop it (`Request::CancelRun`).
    pub fn with_remote_runs(mut self) -> Session {
        self.remote = true;
        self
    }

    /// The page's first frame: the chrome, with no document.
    pub fn init(&mut self) -> Frame {
        page::chrome(&mut self.nodes);
        self.frame(0.0, None)
    }

    /// Opens a document, replacing the open one and its undo history.
    pub fn load(&mut self, name: &str, text: &[u16], now: f64) -> Frame {
        self.name = name.to_string();
        self.model.set_text(from_utf16(text));
        self.chosen = None;
        self.edited(now);
        self.frame(now, None)
    }

    pub fn edit(&mut self, start: usize, end: usize, with: &[u16], now: f64) -> Result<Frame, Refused> {
        self.model
            .edit(start, end, &from_utf16(with), now)
            .ok_or(Refused::Range)?;
        self.edited(now);
        Ok(self.frame(now, None))
    }

    /// A Grip's release, as the live views made it: `del` units at `start` become `with`, as one undo step of its own.
    /// Refused (`None`) when the text is no longer the one with `base_hash` (an edit came while the drag was out) or
    /// the range is not on character boundaries. The frame carries the step for the editor to apply, as an undo does.
    pub fn commit(&mut self, start: usize, del: usize, with: &[u16], base_hash: u32, now: f64) -> Option<Frame> {
        if wb_abi::text_hash(self.model.text.encode_utf16()) != base_hash {
            return None;
        }
        self.model.edit_alone(start, start + del, &from_utf16(with), now)?;
        self.edited(now);
        Some(self.frame(
            now,
            Some(EditStep {
                start: start as u32,
                del: del as u32,
                text: with.to_vec(),
                caret: wb_abi::schema::sentinel::NO_CARET,
            }),
        ))
    }

    /// The page hands over the box's whole text: the core finds the one edit it differs by.
    pub fn replace_text(&mut self, text: &[u16], caret: usize, now: f64) -> Frame {
        self.model.replace_all(from_utf16(text), caret, now);
        self.edited(now);
        self.frame(now, None)
    }

    pub fn undo(&mut self, now: f64) -> Option<Frame> {
        let step = self.model.undo(now)?;
        self.edited(now);
        Some(self.frame(now, Some(edit_step(step))))
    }

    pub fn redo(&mut self, now: f64) -> Option<Frame> {
        let step = self.model.redo(now)?;
        self.edited(now);
        Some(self.frame(now, Some(edit_step(step))))
    }

    pub fn compose(&mut self, on: bool, now: f64) -> Frame {
        if on {
            self.model.begin_composition();
        } else {
            self.model.end_composition(now);
        }
        self.frame(now, None)
    }

    /// Lines `lo..hi` get text and spans in each frame; `hi == 0` means every line.
    pub fn set_window(&mut self, lo: usize, hi: usize) -> Frame {
        self.win = (lo, hi);
        self.frame(0.0, None)
    }

    /// Time passed: a deferred reparse, or the settled check and run, may be due.
    pub fn tick(&mut self, now: f64) -> Option<Frame> {
        let reparsed = self.model.tick(now);
        let due = self.settle_due.is_some_and(|d| now >= d) && !self.model.stale && !self.model.composing;
        if due {
            self.settle();
        }
        (reparsed || due || self.settle_due.is_some()).then(|| self.frame(now, None))
    }

    /// An event on a node the page was told to listen on.
    pub fn event(&mut self, node: u32, kind: u32, value: u32, now: f64) -> Frame {
        if node == page::PICKER && kind == event::CHANGE {
            if let Some(f) = self.model.functions.get(value as usize) {
                self.chosen = Some(f.clone());
                self.settle();
            }
        } else if node == page::DOWNLOAD && kind == event::CLICK {
            self.requests.push(Request::NeedWasm);
        }
        self.frame(now, None)
    }

    /// The page offers itself as a file; `wasm` is the core's own bytes, which the page holds.
    pub fn bundle(&mut self, wasm: &[u8]) -> Frame {
        let html = build(
            wasm,
            &[Doc {
                name: &self.name,
                text: &self.model.text,
            }],
        );
        let stem = self.name.rsplit_once('.').map_or(self.name.as_str(), |(s, _)| s);
        self.requests.push(Request::Download {
            name: format!("{stem}.html"),
            mime: mime::HTML,
            bytes: html.into_bytes(),
        });
        self.frame(0.0, None)
    }

    /// The previous core panicked; show the message (the page keeps the text and restarts the core).
    pub fn panic_notice(&mut self, message: &str) -> Frame {
        self.notice = Some(message.to_string());
        self.nodes.text(
            page::NOTICE,
            &format!("The core stopped ({message}) and was restarted. Your text is kept; undo history is not."),
        );
        let mut f = self.frame(0.0, None);
        f.panic = Some(message.to_string());
        f
    }

    /// The core keeps failing and the page stopped restarting it: the text stays in the box, read-only.
    pub fn stopped_notice(&mut self, message: &str) -> Frame {
        self.notice = Some(message.to_string());
        self.nodes.text(
            page::NOTICE,
            &format!(
                "The core keeps failing ({message}), so it is not restarted again. The text is kept in the editor, read-only; copy it out."
            ),
        );
        let mut f = self.frame(0.0, None);
        f.panic = Some(message.to_string());
        f
    }

    /// The document as UTF-16 units, for the page's sync check.
    pub fn text_units(&self) -> Vec<u16> {
        self.model.text.encode_utf16().collect()
    }

    // ---- inside ---------------------------------------------------------------------------

    /// The text changed: checks are stale and a new settle is due.
    fn edited(&mut self, now: f64) {
        if self.running.take().is_some() {
            self.requests.push(Request::CancelRun);
        }
        self.checked = None;
        self.settle_due = Some(now + SETTLE_MS);
    }

    /// Checks the document and runs the chosen function, here or (a remote session) by a request.
    fn settle(&mut self) {
        self.settle_due = None;
        if self.chosen.as_ref().is_none_or(|c| !self.model.functions.contains(c)) {
            self.chosen = self.model.functions.first().cloned();
        }
        let mut job = RunJob {
            job: 0,
            name: self.name.clone(),
            function: self.chosen.clone(),
            text: self.model.text.clone(),
        };
        if self.remote {
            if self.running.take().is_some() {
                self.requests.push(Request::CancelRun);
            }
            self.job += 1;
            job.job = self.job;
            self.running = Some(self.job);
            self.requests.push(Request::Run {
                job: job.job,
                bytes: job.encode(),
            });
        } else {
            let report = run_job(&job, self.compiler.as_ref());
            self.accept(&report);
        }
    }

    /// Shows a report: the checker's findings mapped onto the text, and the result.
    fn accept(&mut self, report: &RunReport) {
        self.checked = Some(
            report
                .diags
                .iter()
                .filter_map(|d| {
                    let sev = if d.severity == severity::ERROR {
                        Severity::Error
                    } else {
                        Severity::Warning
                    };
                    finding_at(
                        &self.model.map,
                        d.start as usize,
                        d.end as usize,
                        sev,
                        &d.code,
                        &d.message,
                        &d.tip,
                    )
                })
                .collect(),
        );
        self.nodes.clear(page::RESULT);
        render(&mut self.nodes, page::RESULT, &from_wire(&report.outcome));
    }

    /// The run worker's answer. `Ok(None)` when the text changed since (or the run was
    /// cancelled): a stale result never paints. An error when the bytes are not a report.
    pub fn apply_report(&mut self, bytes: &[u8]) -> Result<Option<Frame>, RunDecodeError> {
        let report = RunReport::decode(bytes)?;
        if self.running != Some(report.job) {
            return Ok(None);
        }
        self.running = None;
        self.accept(&report);
        Ok(Some(self.frame(0.0, None)))
    }

    /// The run worker's answer was not a report (`apply_report` refused it): the run out is shown
    /// as a stop, so the status does not read "checking..." for good. `None` when none is out.
    pub fn run_unreadable(&mut self) -> Option<Frame> {
        let job = self.running?;
        self.run_failed(job, "the run worker's report was unreadable")
    }

    /// The run worker died before it answered job `job`: shown as a stop, if that job is current.
    pub fn run_failed(&mut self, job: u32, message: &str) -> Option<Frame> {
        if self.running != Some(job) {
            return None;
        }
        self.running = None;
        self.nodes.clear(page::RESULT);
        render(&mut self.nodes, page::RESULT, &Outcome::Stopped(message.to_string()));
        Some(self.frame(0.0, None))
    }

    fn findings(&self) -> &[Finding] {
        self.checked.as_deref().unwrap_or(&self.model.diags)
    }

    fn status(&self) -> String {
        if self.settle_due.is_some() || self.running.is_some() {
            return "checking...".into();
        }
        match self.findings().len() {
            0 => "ok".into(),
            1 => "1 finding".into(),
            n => format!("{n} findings"),
        }
    }

    /// Patches the chrome where what it shows differs from what is true.
    fn sync_chrome(&mut self) {
        if self.shown.functions.as_ref() != Some(&self.model.functions) {
            if self.chosen.as_ref().is_none_or(|c| !self.model.functions.contains(c)) {
                self.chosen = self.model.functions.first().cloned();
            }
            page::picker(&mut self.nodes, &self.model.functions, self.chosen.as_deref());
            self.shown.functions = Some(self.model.functions.clone());
        }
        let status = self.status();
        if status != self.shown.status {
            self.nodes.text(page::STATUS, &status);
            self.shown.status = status;
        }
        let findings: Vec<Finding> = self.findings().iter().take(MAX_DIAGS).cloned().collect();
        if self.shown.findings.as_ref() != Some(&findings) {
            self.nodes.clear(page::FINDINGS);
            for f in &findings {
                let at = self
                    .model
                    .map
                    .byte(f.d.start as usize)
                    .and_then(|b| self.model.map.position(b))
                    .map_or((1, 0), |p| (p.line, p.column));
                page::finding_row(&mut self.nodes, at.0, at.1 + 1, &f.code, &f.d.message, &f.tip);
            }
            self.shown.findings = Some(findings);
        }
    }

    fn window(&self) -> (Window, Vec<Span16>) {
        let m = &self.model;
        let n = m.nlines();
        let (lo, hi) = if self.win.1 == 0 {
            (0, n)
        } else {
            let lo = self.win.0.min(n);
            (lo, self.win.1.clamp(lo, n))
        };
        let line_starts: Vec<u32> = (lo..=hi)
            .map(|i| m.map.utf16(m.line_bytes[i]).unwrap_or(0) as u32)
            .collect();
        let text: Vec<u16> = m.text[m.line_bytes[lo]..m.line_bytes[hi]].encode_utf16().collect();
        let (from, to) = (line_starts[0], line_starts[line_starts.len() - 1]);
        // Spans are sorted by start and never overlap, so the window's are a slice.
        let a = m.spans.partition_point(|s| s.end <= from);
        let b = m.spans.partition_point(|s| s.start < to).max(a);
        (
            Window {
                lo: lo as u32,
                hi: hi as u32,
                line_starts,
                text,
            },
            m.spans[a..b].to_vec(),
        )
    }

    /// Builds the frame for what the call changed. `now` schedules the timer a pending settle needs.
    fn frame(&mut self, now: f64, edit: Option<EditStep>) -> Frame {
        self.sync_chrome();
        let (window, spans) = self.window();
        let mut requests = std::mem::take(&mut self.requests);
        let wait = match (self.settle_due, self.model.stale) {
            // While an IME composition is open nothing settles, so do not wake every 10 ms to find that out.
            (Some(d), _) => Some((d - now).max(if self.model.composing { 150.0 } else { 10.0 })),
            (None, true) => Some(crate::model::QUIET_MS),
            (None, false) => None,
        };
        if let Some(ms) = wait {
            requests.push(Request::Timer {
                ms: ms.clamp(10.0, 1000.0) as u32,
            });
        }
        let (undo_depth, redo_depth) = self.model.history.depths();
        Frame {
            flags: if self.model.stale { flags::STALE } else { 0 }
                | if self.model.composing { flags::COMPOSING } else { 0 },
            text_len: self.model.len16() as u32,
            text_hash: wb_abi::text_hash(self.model.text.encode_utf16()),
            nlines: self.model.nlines() as u32,
            window,
            spans,
            diags: self.findings().iter().take(MAX_DIAGS).map(|f| f.d.clone()).collect(),
            patches: self.nodes.take(),
            requests,
            edit,
            undo_depth: undo_depth as u32,
            redo_depth: redo_depth as u32,
            panic: None,
        }
    }
}

fn edit_step(s: Step) -> EditStep {
    EditStep {
        start: s.start as u32,
        del: s.del as u32,
        text: s.text.encode_utf16().collect(),
        caret: s.caret as u32,
    }
}
