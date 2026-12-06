//! The interpreter's live params (`[param.id]`): per top-level param of `Program::params`, its
//! build-time value (what its initializer computed) and the live value a host set, if any. A read
//! of the param's constant gives a reference (`Val::Param`); `value` on a reference reads the param
//! as it is now, except while the constants are computed, when it reads the build-time value, as
//! bench-eval builds its constants before any `set_param`.

use crate::ir::Program;
use bench_rt::{ParamId, Val};

pub(super) struct Params {
    ids: Vec<ParamId>,
    /// The plain `Param` record each initializer computed (lowering's value before the first run).
    build: Vec<Val>,
    /// What the host set, per param.
    live: Vec<Option<Val>>,
    /// Set while the initializers run.
    pub building: bool,
}

impl Params {
    /// The params of `prog`, at the build-time values in `consts` (indexed by `ConstId`).
    pub fn new(prog: &Program, consts: &[Val]) -> Params {
        let build: Vec<Val> = prog
            .params
            .iter()
            .map(|p| consts.get(p.konst.index()).cloned().unwrap_or(Val::Unit))
            .collect();
        Params {
            ids: prog.params.iter().map(|p| p.id).collect(),
            live: vec![None; build.len()],
            build,
            building: false,
        }
    }

    fn slot(&self, id: ParamId) -> Option<usize> {
        self.ids.iter().position(|p| *p == id)
    }

    /// The param `id` as a read of `value` sees it now: a plain `Param` record.
    pub fn value(&self, id: ParamId) -> Option<&Val> {
        let i = self.slot(id)?;
        match (&self.live[i], self.building) {
            (Some(v), false) => Some(v),
            _ => self.build.get(i),
        }
    }

    /// The reference a read of the param's constant gives: its id, with the value as it is now.
    pub fn reference(&self, id: ParamId) -> Option<Val> {
        match self.value(id)? {
            Val::Record(r) => Some(Val::Param(id, r.clone())),
            _ => None,
        }
    }

    /// Records what the param's initializer computed.
    pub fn built(&mut self, id: ParamId, v: Val) {
        if let Some(i) = self.slot(id) {
            self.build[i] = v;
        }
    }

    /// Sets the live value: `false` unless `id` is a param and `v` a plain record of its declaration.
    pub fn set(&mut self, id: ParamId, v: Val) -> bool {
        let Some(i) = self.slot(id) else {
            return false;
        };
        let fits = matches!((&self.build[i], &v), (Val::Record(old), Val::Record(new))
            if old.decl == new.decl && old.fields.len() == new.fields.len()
                && old.fields.iter().zip(&new.fields).all(|(a, b)| std::mem::discriminant(a) == std::mem::discriminant(b)));
        if fits {
            self.live[i] = Some(v);
        }
        fits
    }
}
