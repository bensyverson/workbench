//! A hook of the build in force as a call a debugger can step: the hook lowered for the IR interpreter, and the arguments
//! the run would give it now. Whatever engine the run plays its hooks on, the IR interpreter is the reference every
//! other engine is held to, so stepping it explains the run's own. Nothing here runs the hook or changes the run.

use super::*;
use bench_rt::Val;

/// One of a language's hooks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HookName {
    Clock,
    Init,
    Step,
    Text,
}

impl HookName {
    /// The hook's name as the language block writes it (and as the IR entry is named).
    pub fn word(self) -> &'static str {
        match self {
            HookName::Clock => "clock",
            HookName::Init => "init",
            HookName::Step => "step",
            HookName::Text => "text",
        }
    }
}

/// A hook ready to be run on the IR interpreter.
pub struct HookCall {
    /// The hook lowered with the build's own constants and params.
    pub ir: bench_ir::Program,
    /// The entry to call (`HookName::word`).
    pub entry: &'static str,
    /// The arguments: for `step` the state in force, the Program value and the ports of the last instant that stepped.
    pub args: Vec<Val>,
}

impl<'a> Run<'a> {
    /// The hooks the Program's language has, in the order a run calls them.
    pub fn hooks(&self) -> Vec<HookName> {
        let l = &self.cur.lang;
        [
            (HookName::Clock, l.has_clock),
            (HookName::Init, l.has_init),
            (HookName::Step, l.step.is_some()),
            (HookName::Text, l.has_text),
        ]
        .into_iter()
        .filter_map(|(h, has)| has.then_some(h))
        .collect()
    }

    /// `hook` of the build in force, lowered, with the arguments of a call made now from the state in force: `step` gets the
    /// ports of the last instant that stepped (the inputs it was given then), so it runs one instant more from this state.
    /// An error says why there is none: a form the lowering does not lower, a state the run lost, or no instant yet for a
    /// `step`'s ports.
    pub fn hook_call(&self, hook: HookName) -> Result<HookCall, String> {
        let names = self.hooks();
        if !names.contains(&hook) {
            return Err(format!("the Program's language has no `{}`", hook.word()));
        }
        let ck = &self.cur.ck;
        let words: Vec<&str> = names.iter().map(|h| h.word()).collect();
        let ir = self
            .cur
            .program
            .with(|build| bench_ir::lower_program_with(ck, &self.name, &words, build))
            .map_err(|e| e.to_string())?;
        if let Some(f) = bench_ir::verify(&ir).first() {
            return Err(format!("the lowered program does not verify: {f}"));
        }
        let p = bench_ir::interp::Interp::new(&ir)
            .map_err(|e| format!("{e:?}"))?
            .program_value()
            .ok_or("the lowered program holds no Program value")?;
        let state = || {
            self.cur
                .engine
                .state()
                .ok_or_else(|| "the run holds no state: a step that trapped lost it".to_string())
        };
        let args = match hook {
            HookName::Clock | HookName::Init => vec![p],
            HookName::Text => vec![state()?, p],
            HookName::Step => {
                let Some(last) = self.last_ports() else {
                    return Err(
                        "no instant has stepped since the run began or was rewound, so there are no ports to step with"
                            .into(),
                    );
                };
                let mut a = vec![state()?, p];
                a.extend(last);
                a
            }
        };
        Ok(HookCall {
            ir,
            entry: hook.word(),
            args,
        })
    }
}
