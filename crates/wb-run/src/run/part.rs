//! What the composed run (`crate::workbench`) asks of a part's run: the instant at 0, the records
//! waiting on one event input, for a wire's overflow policy, and the wires a forwarded input may not
//! drive.

use super::{Note, Run, RunError, Via, refuse};
use crate::codes::N011;
use crate::ports::PortKind;
use crate::seconds::Seconds;
use bench_rt::Val;

/// Which waiting records of an event port an input's address reads into.
enum Sel {
    All,
    /// A union port's case, by index.
    Case(usize),
    /// A port per declared name's name.
    Name(String),
}

impl<'a> Run<'a> {
    /// The names of the state's `persist` fields.
    pub(crate) fn kept_names(&self) -> impl Iterator<Item = &str> {
        self.cur.lang.kept.iter().map(|f| f.name.as_str())
    }

    /// Makes this a workbench part: a demand Program steps once at an instant at 0.
    pub(crate) fn wake_at_zero(&mut self) {
        self.zero = true;
    }

    /// Names the input addresses wires feed (with each wire's text): a forwarded input to one is
    /// dropped as it applies. A rebuild in place keeps the wires' ends, so this holds for the run.
    pub(crate) fn set_wired(&mut self, wired: Vec<(String, String)>) {
        self.wired = Some(wired);
    }

    /// The input of this run an address names, as its port's name, under the build in force:
    /// `<port>` for `<port>.<name>`, a union port for its case.
    fn port_of(&self, address: &str) -> Option<String> {
        if let Some((port, _)) = address.split_once('.') {
            return Some(port.to_string());
        }
        self.ports().iter().find_map(|p| {
            let is = p.name == address
                || matches!(&p.kind, PortKind::EventIn { cases: Some(cs), .. } if cs.iter().any(|c| c == address));
            is.then(|| p.name.clone())
        })
    }

    /// The wire that feeds `address` under the build in force, as its text: the address itself, or
    /// (but for a port per declared name, which has a queue per name) another address of its port,
    /// since a union port's cases share one queue.
    pub(crate) fn wire_feeding(&self, address: &str) -> Option<&str> {
        let per_name = address.contains('.');
        let port = self.port_of(address);
        self.wired
            .iter()
            .flatten()
            .find(|(w, _)| w == address || !per_name && port.is_some() && self.port_of(w) == port)
            .map(|(_, text)| text.as_str())
    }

    /// Why a forwarded input to `address` may not apply: a wire feeds it (N011).
    pub(super) fn wired_refusal(&self, address: &str) -> Option<RunError> {
        let text = self.wire_feeding(address)?;
        Some(refuse(
            N011,
            format!("`{}.{address}` is fed by the wire `{text}`, not the log", self.name),
        ))
    }

    /// Notes the logged input `i` dropped as it applied; a part keeps a forwarded one's note for the
    /// composed run to take as well.
    pub(super) fn drop_note(
        &mut self,
        i: usize,
        code: &'static str,
        t: Seconds,
        message: String,
        param: Option<String>,
    ) {
        if self.wired.is_some() && self.log[i].via == Via::Forwarded {
            self.forwarded_drops.push(Note {
                code,
                t,
                message: message.clone(),
                param: param.clone(),
            });
        }
        self.note(code, t, message, param);
    }

    /// The notes of forwarded inputs dropped since the last call.
    pub(crate) fn take_forwarded_drops(&mut self) -> Vec<Note> {
        std::mem::take(&mut self.forwarded_drops)
    }

    fn event_address(&self, address: &str) -> Option<(usize, Sel)> {
        let ports = &self.cur.lang.ports;
        if let Some(i) = ports
            .iter()
            .position(|p| p.name == address && matches!(p.kind, PortKind::EventIn { .. } | PortKind::EventLast { .. }))
        {
            return Some((i, Sel::All));
        }
        for (i, p) in ports.iter().enumerate() {
            match &p.kind {
                PortKind::EventIn { cases: Some(cs), .. } => {
                    if let Some(c) = cs.iter().position(|c| c == address) {
                        return Some((i, Sel::Case(c)));
                    }
                }
                PortKind::EventEach { names, .. } => {
                    if let Some((port, name)) = address.split_once('.')
                        && port == p.name
                        && names.iter().any(|n| n == name)
                    {
                        return Some((i, Sel::Name(name.to_string())));
                    }
                }
                _ => {}
            }
        }
        None
    }

    fn selects(sel: &Sel, v: &Val) -> bool {
        match sel {
            Sel::All => true,
            Sel::Case(c) => matches!(v, Val::Case(r) if r.index as usize == *c),
            Sel::Name(n) => matches!(v, Val::Tuple(p) if matches!(p.first(), Some(Val::Str(s)) if s.as_str() == n)),
        }
    }

    /// How many records wait on the event input `address` (a port, a union port's case, or
    /// `<port>.<name>`): applied, not yet taken by a step.
    pub(crate) fn queued(&self, address: &str) -> usize {
        let Some((i, sel)) = self.event_address(address) else {
            return 0;
        };
        self.queues[i].iter().filter(|(_, v)| Self::selects(&sel, v)).count()
    }

    /// Drops the oldest `n` records waiting on the event input `address`.
    pub(crate) fn drop_queued(&mut self, address: &str, n: usize) {
        let Some((i, sel)) = self.event_address(address) else {
            return;
        };
        let mut left = n;
        self.queues[i].retain(|(_, v)| {
            if left > 0 && Self::selects(&sel, v) {
                left -= 1;
                false
            } else {
                true
            }
        });
    }
}
