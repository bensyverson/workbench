//! Which places refuse some of what a set uses (bench/HOST.md `[host.by-use]`): the lines `wb check` and `wb bundle`
//! print, from the table of capabilities and the models among the destinations.

use crate::ask::{Fallback, ModelScope, model_scopes};
use crate::{Capability, CapabilitySet};
use wb_base::Value;

/// What each place cannot perform: a capability by its name where the place performs none of it, else the models it
/// refuses by their scopes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Places {
    /// Refused on a plain page.
    pub page: Vec<String>,
    /// Refused in a Claude artifact.
    pub artifact: Vec<String>,
    /// Refused by `wb run --live`.
    pub live: Vec<String>,
    /// The preferred models for which an artifact's own model answers.
    pub artifact_model: Vec<String>,
}

impl Places {
    /// The lines of the places a page runs in.
    pub fn page_lines(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut say = |before: &str, names: &[String]| {
            if !names.is_empty() {
                out.push(format!("{before}{}", names.join(", ")));
            }
        };
        say("refused on a plain page: ", &self.page);
        say("refused in a Claude artifact: ", &self.artifact);
        say("in a Claude artifact its own model answers for ", &self.artifact_model);
        out
    }

    /// Every line, `wb run --live`'s before what an artifact answers in a model's place.
    pub fn lines(&self) -> Vec<String> {
        let mut out = self.page_lines();
        if !self.live.is_empty() {
            let at = out.len() - usize::from(!self.artifact_model.is_empty());
            out.insert(at, format!("refused by `wb run --live`: {}", self.live.join(", ")));
        }
        out
    }
}

/// What the places cannot perform of `set`, whose models are those among `destinations`.
pub fn places(set: &CapabilitySet, destinations: &[Value]) -> Places {
    let mut out = Places::default();
    for cap in set.iter() {
        let def = cap.def();
        let models = match cap {
            Capability::Model => model_scopes(destinations),
            _ => Vec::new(),
        };
        let scoped = |refused: fn(&ModelScope) -> bool| {
            let mut names: Vec<String> = models
                .iter()
                .filter(|m| refused(m))
                .map(|m| format!("{} {m}", cap.id()))
                .collect();
            names.sort();
            names.dedup();
            names
        };
        let whole = || vec![cap.id().to_string()];
        if !def.offered.page {
            out.page.extend(whole());
        }
        out.artifact.extend(match def.offered.artifact {
            true => scoped(|m| m.fallback == Fallback::Refuse),
            false => whole(),
        });
        out.live.extend(match def.live {
            true => scoped(|m| m.search),
            false => whole(),
        });
        out.artifact_model.extend(
            models
                .iter()
                .filter(|m| def.offered.artifact && m.fallback == Fallback::Tier)
                .filter_map(|m| m.prefer.clone()),
        );
    }
    out.artifact_model.sort();
    out.artifact_model.dedup();
    out
}
