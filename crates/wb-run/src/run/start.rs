//! `Started` (bench/HOST.md `[host.started]`): the run's first instant carries one record on the event input that
//! takes it, logged as any input is, so a replay reads it and gives none of its own.

use super::*;
use crate::log::{Input, InputKind};
use crate::ports::{Port, PortKind};
use wb_base::Value;

impl<'a> Run<'a> {
    /// The event input of `Started` records, when `step` has one (the checker allows one).
    fn start_port(&self) -> Option<&Port> {
        self.cur.lang.ports.iter().find(|p| {
            let TyKind::Record(d) = self.cur.ck.types.kind(p.item) else {
                return false;
            };
            matches!(p.kind, PortKind::EventIn { .. })
                && self.cur.ck.file(d.file).pkg.as_deref() == Some("host")
                && self.cur.ck.decl_name(*d) == Some("Started")
        })
    }

    /// Whether the first instant has a `Started` to carry: a demand Program is due at 0 for it.
    pub fn takes_start(&self) -> bool {
        self.start_port().is_some()
    }

    /// Logs the `Started` of the run whose first instant is `t`, unless the log (or the later history held out of it)
    /// has one already.
    pub(super) fn log_start(&mut self, t: Seconds) {
        let Some(name) = self.start_port().map(|p| p.name.clone()) else {
            return;
        };
        let given = |l: &Logged| l.input.kind == InputKind::Event && l.input.name == name;
        if self.log.iter().any(given)
            || self
                .later_inputs()
                .iter()
                .any(|i| i.kind == InputKind::Event && i.name == name)
        {
            return;
        }
        let input = Input::event(t, &name, Value::object([] as [(&str, Value); 0]));
        self.log_entry(Logged { input, via: Via::Own });
    }
}
