//! The live run's hooks as calls the Debugger pane steps: a hook at the current instant, re-run from the state in force, under the Debugger budget (the run's own when smaller)
//! (`wb_run::Run::hook_call`), on the IR interpreter whatever engine the run plays on.

use super::Live;
use crate::debugger::{FileText, file_texts};
use wb_commands::debugger::{MAX_STEPS, Trace, debug_budget, trace_ir_from};
use wb_run::HookName;

impl Live {
    /// The hooks the run's language has.
    pub fn hooks(&self) -> Vec<HookName> {
        self.inner.run.hooks()
    }

    /// `hook` at the current instant: run once more on the IR interpreter from the state in force, its steps recorded.
    /// The run itself is not touched. The files are the texts the steps' spans name.
    pub fn trace_hook(&self, hook: HookName) -> Result<(Trace, Vec<FileText>), String> {
        self.trace_hook_from(hook, 0)
    }

    /// [`Self::trace_hook`] keeping the window of steps that begins at step `from`, which a step the first window did not
    /// hold asks for: the hook is run again from its start, from the state and ports the run has now (a run that moved on
    /// since the first window gives a different call, which the pane shows from its first step).
    pub fn trace_hook_from(&self, hook: HookName, from: usize) -> Result<(Trace, Vec<FileText>), String> {
        let call = self.inner.run.hook_call(hook)?;
        let ck = self.inner.run.checked();
        let files = file_texts(ck);
        let text_of = |f: u32| files.iter().find(|t| t.index == f).map(|t| t.text.clone());
        let trace = trace_ir_from(
            &call.ir,
            Some(ck),
            call.entry,
            call.args,
            debug_budget(Some(call.budget)),
            from,
            MAX_STEPS,
            &text_of,
        )?;
        Ok((trace, files))
    }
}
