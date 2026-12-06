//! What the composed run (`crate::workbench`) asks of a part's run: the instant at 0, and the
//! records waiting on one event input, for a wire's overflow policy.

use super::Run;
use crate::ports::PortKind;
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
    /// Makes this a workbench part: a demand Program steps once at an instant at 0.
    pub(crate) fn wake_at_zero(&mut self) {
        self.zero = true;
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
