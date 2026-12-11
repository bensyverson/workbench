//! Why the run stopped, as the editor core's `halted` slot says it: a trap in a step (N015), or any other fault that
//! stops a run. The page's frame loop and `wb run` both read it, and it goes when a rebuild or a seek restarts the run.

use super::SessionRun;
use wb_abi::RunDiag;
use wb_abi::schema::severity;
use wb_run::RunError;

/// A range in no text: a halt's row names its source place in its own message (`RunError::at`, as
/// `halt` says it), because the range a page maps against is the open document's, and a part's trap
/// lies in another file, where the same range would land elsewhere or nowhere.
const NOWHERE: u32 = u32::MAX;

fn halt(whose: &str, e: &RunError) -> RunDiag {
    let at = e.t.map_or_else(String::new, |t| format!("at {}: ", t.text()));
    RunDiag {
        start: NOWHERE,
        end: NOWHERE,
        severity: severity::ERROR,
        code: e.code.into(),
        message: format!("{whose}{at}{}. The run stopped there and nothing later ran.", e.message),
        tip: format!("fix the hook; `wb help {}` explains the code", e.code),
    }
}

impl SessionRun {
    /// The stops in force: the Program's, or each stopped part's of a workbench.
    pub(crate) fn halts(&self) -> Vec<RunDiag> {
        match (&self.live, &self.bench) {
            (Some(l), _) => l.stopped().map(|e| halt("", e)).into_iter().collect(),
            (None, Some(b)) => b
                .stopped()
                .iter()
                .map(|(part, e)| halt(&format!("part `{part}` "), e))
                .collect(),
            (None, None) => Vec::new(),
        }
    }
}
