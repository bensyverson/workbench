//! The ports of an instant's `step`: what the run passes it at `t`, from the queues and values it is given.

use super::*;
use crate::log::{Input, InputKind};
use crate::ports::*;
use crate::seconds::Seconds;
use bench_rt::Val;
use std::collections::VecDeque;

impl<'a> Run<'a> {
    /// An event or value input taken in as the build in force reads it: a record joins its port's queue, a value becomes
    /// the port's value. The queues and values are the caller's, so the Debugger can take inputs into copies.
    pub(super) fn apply_io(
        &self,
        input: &Input,
        queues: &mut [VecDeque<(Seconds, Val)>],
        values: &mut [Option<Val>],
    ) -> Result<(), RunError> {
        let (target, value) = self.resolve(input)?;
        if input.kind == InputKind::Event {
            queues[target].push_back((input.t, value));
        } else if matches!(self.cur.lang.ports[target].kind, PortKind::ValueEach { .. }) {
            // One declared name's entry, merged into the port's map.
            if let Val::Tuple(pair) = &value
                && let [name, v] = pair.as_slice()
            {
                let mut map = match &values[target] {
                    Some(Val::Map(m)) => m.clone(),
                    _ => std::rc::Rc::new(wb_base::OrderedMap::new()),
                };
                std::rc::Rc::make_mut(&mut map).insert(bench_rt::Key(name.clone()), v.clone());
                values[target] = Some(Val::Map(map));
            }
        } else if matches!(self.cur.lang.ports[target].kind, PortKind::Wall { .. }) {
            // The clock's entry says the clock at its stamp; it is held as the clock at T = 0.
            values[target] = Some(self.wall_origin(&self.cur.lang.ports[target], &value, input.t));
        } else {
            values[target] = Some(value);
        }
        Ok(())
    }

    /// The arguments the run's `step` takes at `t` (`dt` after the last step), taking the ready records out of `queues`
    /// and counting what a `last` port drops in `dropped`. The run's own step passes its own queues; the Debugger passes
    /// copies, so asking changes nothing.
    pub(super) fn ports_at(
        &self,
        t: Seconds,
        dt: f64,
        queues: &mut [VecDeque<(Seconds, Val)>],
        values: &[Option<Val>],
        dropped: &mut [u64],
    ) -> Result<Vec<Val>, RunError> {
        let mut args = Vec::new();
        for (i, port) in self.cur.lang.ports.iter().enumerate() {
            let arg = match &port.kind {
                PortKind::EventIn { max, case_max, .. } => {
                    let ready = queues[i]
                        .iter()
                        .take_while(|(s, _)| *s <= t)
                        .map(|(_, v)| if let Val::Case(r) = v { r.index as usize } else { 0 });
                    let take = crate::ports::deliverable(ready, *max, case_max);
                    Val::list(queues[i].drain(..take).map(|(_, v)| v).collect())
                }
                PortKind::EventLast { last } => {
                    let ready = queues[i].iter().take_while(|(s, _)| *s <= t).count();
                    let drop = ready.saturating_sub(*last);
                    queues[i].drain(..drop);
                    dropped[i] += drop as u64;
                    Val::list(queues[i].drain(..ready - drop).map(|(_, v)| v).collect())
                }
                PortKind::EventOut { .. } => Val::list(Vec::new()),
                PortKind::EventEach { names, limit, last } => {
                    // Each declared name takes its own ready records, by its own limit.
                    let mut m: wb_base::OrderedMap<bench_rt::Key, Val> = wb_base::OrderedMap::new();
                    for n in names {
                        let mut mine: Vec<Val> = Vec::new();
                        let mut rest = std::collections::VecDeque::new();
                        let is_mine = |v: &Val| matches!(v, Val::Tuple(p) if matches!(p.first(), Some(Val::Str(s)) if s.as_str() == n));
                        for (s, v) in queues[i].drain(..) {
                            if s <= t && is_mine(&v) && (*last || mine.len() < *limit) {
                                if let Val::Tuple(p) = &v {
                                    mine.push(p[1].clone());
                                }
                            } else {
                                rest.push_back((s, v));
                            }
                        }
                        queues[i] = rest;
                        if *last && mine.len() > *limit {
                            let drop = mine.len() - *limit;
                            dropped[i] += drop as u64;
                            mine.drain(..drop);
                        }
                        m.insert(bench_rt::Key(Val::Str(std::rc::Rc::new(n.clone()))), Val::list(mine));
                    }
                    Val::Map(std::rc::Rc::new(m))
                }
                PortKind::ValueEach { names, optional } => {
                    let held = match &values[i] {
                        Some(Val::Map(m)) => Some(m.clone()),
                        _ => None,
                    };
                    let mut m: wb_base::OrderedMap<bench_rt::Key, Val> = wb_base::OrderedMap::new();
                    for n in names {
                        let key = bench_rt::Key(Val::Str(std::rc::Rc::new(n.clone())));
                        match held.as_ref().and_then(|h| h.get(&key)) {
                            Some(v) => {
                                m.insert(key, v.clone());
                            }
                            None if *optional => {
                                m.insert(key, Val::None);
                            }
                            None => {
                                let e = RunError {
                                    code: N023,
                                    message: format!(
                                        "the value input `{}.{n}` has no value at {}",
                                        port.name,
                                        t.text()
                                    ),
                                    t: Some(t),
                                    at: None,
                                };
                                return Err(e);
                            }
                        }
                    }
                    Val::Map(std::rc::Rc::new(m))
                }
                PortKind::Value { default } => match (values[i].clone(), default) {
                    (Some(v), _) => v,
                    // Evaluated now, so a default that reads a param reads it live (`[param.id]`).
                    (None, Some(d)) => match self.cur.program.with(|p| p.default_value(d.decl, d.expr)) {
                        Ok(v) => v,
                        Err(e) => {
                            let e = eval_error(
                                &self.cur.ck,
                                e,
                                Some(t),
                                &format!("the default of the value input `{}`", port.name),
                            );
                            return Err(e);
                        }
                    },
                    (None, None) => {
                        let e = RunError {
                            code: N023,
                            message: format!(
                                "the value input `{}` has no default and no value at {}",
                                port.name,
                                t.text()
                            ),
                            t: Some(t),
                            at: None,
                        };
                        return Err(e);
                    }
                },
                PortKind::Wall { default } => self.wall_arg(port, default.as_ref(), values[i].as_ref(), t)?,
                PortKind::Time => record_of(&self.cur.ck, port.ty, vec![Val::F64(t.as_f64()), Val::F64(dt)]),
                PortKind::Rng => record_of(&self.cur.ck, port.ty, vec![Val::Int(i64::from(self.rng))]),
                PortKind::Audio { channels } => self.silent_port(port.ty, *channels),
            };
            args.push(arg);
        }
        Ok(args)
    }
}
