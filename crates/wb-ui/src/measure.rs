//! Text widths from the browser. A panel is solved with the widths the page measured, never its own guess
//! (`[panel.page]`): the solver asks [`Probe`] how wide a string is, the strings it had no width for are noted,
//! and [`Measurer::request`] asks the page for all of them at once, one request in a frame. The answer is cached
//! by face and text, so a string is asked about once; a panel whose widths are missing holds its patches until
//! they arrive (`panel::Panel`). A measurer made with [`Measurer::monospace`] never asks: it is the CLI's bound.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use wb_abi::{Ask, MeasureAnswer, MeasureDecodeError, MeasureJob, Request};
use wb_panel::{Measure, Monospace};

/// The face a panel is drawn in, as a CSS `font` shorthand: the size and line the solver's contract fixes
/// (`wb_panel::SIZE`), one monospace stack. A face is part of the cache's key.
pub const PANEL_FACE: &str = "400 11px ui-monospace, Menlo, Consolas, monospace";

/// How many widths are kept. A page whose text keeps changing (a clock, a counter) would grow the cache without
/// end; past this it starts again, and asks again for what it needs.
pub const CACHE_LIMIT: usize = 20_000;

type Key = (String, String);

/// What the page has measured, what the core wants measured, and the one ask in flight.
#[derive(Default)]
pub struct Measurer {
    /// `None` is the CLI's: no page to ask, so the monospace bound answers.
    offline: bool,
    cache: HashMap<String, HashMap<String, f64>>,
    cached: usize,
    /// Wanted and not yet asked, in the order they were noted.
    wanted: Vec<Ask>,
    noted: HashSet<Key>,
    /// The tag and strings of the ask the page has not answered.
    flight: Option<(u32, Vec<Ask>)>,
    next_job: u32,
}

impl Measurer {
    /// A measurer whose widths come from the page.
    pub fn new() -> Measurer {
        Measurer::default()
    }

    /// The CLI's: widths are the solver's monospace bound and nothing is ever asked.
    pub fn monospace() -> Measurer {
        Measurer {
            offline: true,
            ..Measurer::default()
        }
    }

    /// Whether widths come from a page.
    pub fn is_measured(&self) -> bool {
        !self.offline
    }

    /// The width the page measured for `text` in `face`, if it has.
    pub fn cached(&self, face: &str, text: &str) -> Option<f64> {
        self.cache.get(face)?.get(text).copied()
    }

    /// What the solver asks widths of, for one face.
    pub fn probe<'a>(&'a self, face: &'a str) -> Probe<'a> {
        Probe {
            measurer: self,
            face,
            missed: RefCell::new((Vec::new(), HashSet::new())),
        }
    }

    /// Notes the strings a solve had no width for. A string already asked, in flight or noted is not noted twice.
    pub fn want(&mut self, face: &str, texts: Vec<String>) {
        if self.offline {
            return;
        }
        for text in texts {
            let key = (face.to_owned(), text);
            if self.cached(face, &key.1).is_some() || self.noted.contains(&key) || self.in_flight(&key) {
                continue;
            }
            self.wanted.push(Ask {
                face: key.0.clone(),
                text: key.1.clone(),
            });
            self.noted.insert(key);
        }
    }

    fn in_flight(&self, key: &Key) -> bool {
        self.flight
            .as_ref()
            .is_some_and(|(_, asks)| asks.iter().any(|a| a.face == key.0 && a.text == key.1))
    }

    /// Whether the page owes an answer.
    pub fn waiting(&self) -> bool {
        self.flight.is_some()
    }

    /// The one request for this frame: every string noted since the last, in one ask. None when nothing is
    /// wanted, or the page has not answered the last ask (what is noted waits for its answer).
    pub fn request(&mut self) -> Option<Request> {
        if self.flight.is_some() || self.wanted.is_empty() {
            return None;
        }
        let asks = std::mem::take(&mut self.wanted);
        self.noted.clear();
        self.next_job = self.next_job.wrapping_add(1);
        let job = self.next_job;
        let bytes = MeasureJob {
            job,
            asks: asks.clone(),
        }
        .encode();
        self.flight = Some((job, asks));
        Some(Request::Measure { job, bytes })
    }

    /// The page's answer. True when it answers the ask in flight and its widths are kept; false for an answer to
    /// another ask (stale), which is dropped. A refused message leaves the ask in flight.
    pub fn answer(&mut self, bytes: &[u8]) -> Result<bool, MeasureDecodeError> {
        let answer = MeasureAnswer::decode(bytes)?;
        let Some((job, asks)) = self.flight.take() else {
            return Ok(false);
        };
        if answer.job != job {
            self.flight = Some((job, asks));
            return Ok(false);
        }
        if answer.widths.len() != asks.len() {
            self.flight = Some((job, asks));
            return Err(MeasureDecodeError::Corrupt("count"));
        }
        if self.cached + asks.len() > CACHE_LIMIT {
            self.cache.clear();
            self.cached = 0;
        }
        for (ask, width) in asks.into_iter().zip(answer.widths) {
            // a width is never negative or not a number, whatever the page said
            let width = if width.is_finite() {
                f64::from(width).max(0.0)
            } else {
                0.0
            };
            if self
                .cache
                .entry(ask.face)
                .or_default()
                .insert(ask.text, width)
                .is_none()
            {
                self.cached += 1;
            }
        }
        Ok(true)
    }

    /// Gives up on the ask in flight (a page that cannot measure), so what is wanted can be asked again or answered
    /// with the bound.
    pub fn abandon(&mut self) {
        self.flight = None;
    }
}

/// The solver's view of the measurer for one face. A string with no cached width is answered with the
/// monospace bound (never narrower than the face draws it, so a solve is safe) and noted as missed: what
/// that solve gave is not to be drawn until the page's width is in.
pub struct Probe<'a> {
    measurer: &'a Measurer,
    face: &'a str,
    missed: RefCell<(Vec<String>, HashSet<String>)>,
}

impl Probe<'_> {
    /// The strings with no width, once each, in the order they were asked. Empty means every width was measured.
    pub fn missed(self) -> Vec<String> {
        self.missed.into_inner().0
    }
}

impl Measure for Probe<'_> {
    fn width(&self, text: &str) -> f64 {
        if text.is_empty() {
            return 0.0;
        }
        if let Some(w) = self.measurer.cached(self.face, text) {
            return w;
        }
        if !self.measurer.offline {
            let mut missed = self.missed.borrow_mut();
            if missed.1.insert(text.to_owned()) {
                missed.0.push(text.to_owned());
            }
        }
        Monospace.width(text)
    }

    fn unmeasured(&self, text: &str) -> Vec<String> {
        Monospace.unmeasured(text)
    }
}
