//! Whether a value builds, judged when it is sent (`[render.check]`): a send's type and range are judged with no
//! build, and what is left (the Program's own `check` refusing the value) needs the rebuild a write-back would
//! make. That rebuild is asked once for each text, target and value: the answer is kept by the sha256 of the three,
//! so a slider dragged back over values it has met builds nothing.

use std::collections::HashMap;
use wb_base::sha256;

#[derive(Default)]
pub struct SendJudge {
    kept: HashMap<[u8; 32], Result<(), String>>,
    builds: usize,
}

impl SendJudge {
    pub fn new() -> SendJudge {
        SendJudge::default()
    }

    /// How many rebuilds `judge` has asked for.
    pub fn builds(&self) -> usize {
        self.builds
    }

    /// `Ok` when `value` written to `target` in `text` builds. `rebuild` makes the build and says why it failed;
    /// it is called only for a triple not met before.
    pub fn judge(
        &mut self,
        text: &str,
        target: &str,
        value: &str,
        rebuild: impl FnOnce() -> Result<(), String>,
    ) -> Result<(), String> {
        let mut key = Vec::new();
        for part in [text, target, value] {
            key.extend_from_slice(&(part.len() as u64).to_le_bytes());
            key.extend_from_slice(part.as_bytes());
        }
        let key = sha256(&key);
        if let Some(r) = self.kept.get(&key) {
            return r.clone();
        }
        self.builds += 1;
        let r = rebuild();
        self.kept.insert(key, r.clone());
        r
    }
}
