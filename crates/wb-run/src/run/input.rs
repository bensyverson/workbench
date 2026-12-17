//! Reading an outside input as the build in force takes it: which port or param it goes to, and its
//! value as the Program's own type (N011, N012, N008).

use super::{Run, RunError, epoch, refuse};
use crate::codes::*;
use crate::log::{Input, InputKind};
use crate::ports::{PortEffect, PortKind};
use bench_eval::Rec;
use bench_rt::Val;
use std::rc::Rc;
use wb_base::Value;

impl<'a> Run<'a> {
    /// Puts an event in the wait at the instant the run stands at and steps a demand Program on it, with nothing logged
    /// and no instant advanced: a rebuild that derived the state anew has this put back what an earlier input set (the
    /// state at the rebuild's instant, not a new input). Refused as `input` is, bar the stamp.
    pub fn restore_event(&mut self, name: &str, value: wb_base::Value) -> Result<(), RunError> {
        let at = self.t;
        let input = Input::event(at, name, value);
        let (mut queues, mut values) = (std::mem::take(&mut self.queues), std::mem::take(&mut self.values));
        let done = self.apply_io(&input, &mut queues, &mut values);
        (self.queues, self.values) = (queues, values);
        done?;
        let wakes = self.cur.clock == super::Clock::Demand
            && self.stopped.is_none()
            && self.cur.lang.step.is_some()
            && self.woken(at, self.params_changed, &self.queues, &self.values);
        if wakes {
            let made = self.emitted.len();
            let ran = self.run_step(at, Vec::new());
            // putting an input back asks the host for nothing: its requests were the input's own (`[host.effect-when]`)
            let mut later = self.emitted.split_off(made);
            later.retain(|e| {
                let port = self.cur.lang.ports.iter().find(|p| p.name == e.port);
                !port.is_some_and(|p| matches!(p.effect, Some(PortEffect::Request(_))))
            });
            self.emitted.append(&mut later);
            ran?;
        }
        Ok(())
    }

    /// `restore_event` in a replay (`Input::replayed`): the step it makes is one the record lists no instant for, so
    /// the hash plan, which is read from the record's instants, gets an unhashed place for it, or every hash after it
    /// lands a step off.
    pub(crate) fn restore_unrecorded(&mut self, name: &str, value: wb_base::Value) -> Result<(), RunError> {
        let before = self.hashes.len();
        let marked = match &mut self.hash_plan {
            Some(plan) if before < plan.len() => {
                plan.insert(before, false);
                true
            }
            _ => false,
        };
        let done = self.restore_event(name, value);
        if marked
            && self.hashes.len() == before
            && let Some(plan) = &mut self.hash_plan
        {
            plan.remove(before);
        }
        done
    }

    /// `<port>.<name>`: the port per declared name it addresses and the name.
    fn each_address<'n>(&self, input: &'n Input, event: bool) -> Option<(usize, &'n str)> {
        let (port, name) = input.name.split_once('.')?;
        let i = self.cur.lang.ports.iter().position(|p| {
            p.name == port
                && match &p.kind {
                    PortKind::EventEach { names, .. } => event && names.iter().any(|n| n == name),
                    PortKind::ValueEach { names, .. } => !event && names.iter().any(|n| n == name),
                    _ => false,
                }
        })?;
        Some((i, name))
    }

    pub(super) fn event_input(&self, input: &Input) -> Result<(usize, Val), RunError> {
        // A port per declared name: the record waits paired with its name.
        if let Some((i, name)) = self.each_address(input, true) {
            let v = self
                .cur
                .json_to_val(&self.name, self.cur.lang.ports[i].item, &input.json_value())
                .map_err(|e| refuse(N012, format!("the event `{}` does not read: {e}", input.name)))?;
            return Ok((i, Val::Tuple(Rc::new(vec![Val::Str(Rc::new(name.to_string())), v]))));
        }
        let by_port = self.cur.lang.ports.iter().position(|p| p.name == input.name);
        let (i, j) = match by_port {
            Some(i)
                if matches!(
                    self.cur.lang.ports[i].kind,
                    PortKind::EventIn { .. } | PortKind::EventLast { .. }
                ) =>
            {
                (i, input.json_value().into_owned())
            }
            Some(_) => return Err(self.no_input(input, "event")),
            None => {
                let i = self
                    .cur
                    .lang
                    .ports
                    .iter()
                    .position(
                        |p| matches!(&p.kind, PortKind::EventIn { cases: Some(cs), .. } if cs.contains(&input.name)),
                    )
                    .ok_or_else(|| self.no_input(input, "event"))?;
                // A union port's case is an input of its own (`[port.union]`): its value is the
                // case's fields, or nothing for a case with none.
                let fields = match &*input.json_value() {
                    Value::Null => None,
                    Value::Object(o) if o.is_empty() => None,
                    v => Some(v.clone()),
                };
                let j = match fields {
                    None => Value::string(input.name.clone()),
                    Some(f) => Value::object([(input.name.clone(), f)]),
                };
                (i, j)
            }
        };
        let port = &self.cur.lang.ports[i];
        let decode = |j: &Value| self.cur.json_to_val(&self.name, port.item, j);
        let v = match port.effect {
            Some(PortEffect::Outcome(_)) => crate::effects::outcome_val(&self.cur.ck, port.item, &j, decode),
            _ => decode(&j),
        }
        .map_err(|e| refuse(N012, format!("the event `{}` does not read: {e}", input.name)))?;
        Ok((i, v))
    }

    pub(super) fn value_input(&self, input: &Input) -> Result<(usize, Val), RunError> {
        // A port per declared name: the entry of one name, merged into the port's map where it is applied.
        if let Some((i, name)) = self.each_address(input, false) {
            let v = self
                .cur
                .json_to_val(&self.name, self.cur.lang.ports[i].item, &input.json_value())
                .map_err(|e| refuse(N012, format!("the value of `{}` does not read: {e}", input.name)))?;
            return Ok((i, Val::Tuple(Rc::new(vec![Val::Str(Rc::new(name.to_string())), v]))));
        }
        let i = self
            .cur
            .lang
            .ports
            .iter()
            .position(|p| match &p.kind {
                PortKind::Value { .. } => p.name == input.name,
                // the clock's entry is addressed by the capability, whatever the port is called (`[host.date-log]`)
                PortKind::Wall { .. } => input.name == super::WALL_INPUT,
                _ => false,
            })
            .ok_or_else(|| self.no_input(input, "value"))?;
        let v = self
            .cur
            .json_to_val(&self.name, self.cur.lang.ports[i].ty, &input.json_value())
            .map_err(|e| refuse(N012, format!("the value of `{}` does not read: {e}", input.name)))?;
        Ok((i, v))
    }

    pub(super) fn param_input(&self, input: &Input) -> Result<(usize, Val), RunError> {
        let i = self
            .cur
            .lang
            .params
            .iter()
            .position(|p| p.name == input.name)
            .ok_or_else(|| self.no_input(input, "param"))?;
        let param = &self.cur.lang.params[i];
        let misfit = |why: String| refuse(N008, format!("the param `{}` cannot take {why}", input.name));
        let x = input.json_value().as_f64().ok_or_else(|| {
            misfit(format!(
                "{}: it takes a number",
                wb_base::canonical(&input.json_value())
            ))
        })?;
        if let Some(why) = epoch::misfit(param, x) {
            return Err(misfit(why));
        }
        let Some(Val::Record(old)) = &self.cur.constant_value(param.decl) else {
            return Err(misfit("a value: it holds no param".to_string()));
        };
        let field = if param.int { Val::Int(x as i64) } else { Val::F64(x) };
        let v = Val::Record(Rc::new(Rec {
            decl: old.decl,
            index: 0,
            fields: vec![field],
        }));
        Ok((i, v))
    }

    pub(super) fn no_input(&self, input: &Input, kind: &str) -> RunError {
        let names: Vec<String> = match input.kind {
            InputKind::Rebuild | InputKind::Frame | InputKind::Target => Vec::new(),
            InputKind::Param => self.cur.lang.params.iter().map(|p| p.name.clone()).collect(),
            InputKind::Value => self
                .cur
                .lang
                .ports
                .iter()
                .flat_map(|p| match &p.kind {
                    PortKind::Value { .. } => vec![p.name.clone()],
                    PortKind::Wall { .. } => vec![super::WALL_INPUT.to_string()],
                    PortKind::ValueEach { names, .. } => names.iter().map(|n| format!("{}.{n}", p.name)).collect(),
                    _ => Vec::new(),
                })
                .collect(),
            InputKind::Event => self
                .cur
                .lang
                .ports
                .iter()
                .flat_map(|p| match &p.kind {
                    PortKind::EventEach { names, .. } => names.iter().map(|n| format!("{}.{n}", p.name)).collect(),
                    PortKind::EventIn { cases: Some(cs), .. } => cs.clone(),
                    PortKind::EventIn { .. } | PortKind::EventLast { .. } => vec![p.name.clone()],
                    _ => Vec::new(),
                })
                .collect(),
        };
        refuse(
            N011,
            format!(
                "`{}` is no {kind} input of `{}` (its {kind} inputs: {})",
                input.name,
                self.name,
                if names.is_empty() {
                    "none".to_string()
                } else {
                    names.join(", ")
                }
            ),
        )
    }
}
