//! What a run reads off a composed record, once: the wires and param wires by part index, and the
//! order parts step in. A rebuild in place puts another plan in force when the composition keeps
//! the same parts and wires.

use super::{Overflow, ParamPlan, WirePlan, handle};
use crate::codes::N022;
use crate::composed::Composed;
use crate::run::{RunError, refuse};
use crate::text::Text;
use std::rc::Rc;

/// The composed record and what a run reads off it. A drag rebuilds on an unchanged composition every frame, and each
/// rebuild's plan shares the one `Shape` (I7QMlM).
pub(super) struct Shape {
    pub composed: Composed,
    pub order: Vec<usize>,
    pub wires: Vec<WirePlan>,
    pub params: Vec<ParamPlan>,
}

/// A `Shape` with the text it was composed from (none for the one a run started with); reads as the shape.
#[derive(Clone)]
pub(super) struct Plan {
    shape: Rc<Shape>,
    pub text: Option<Text>,
    /// The version of the package files the text was composed against (empty: the run's own).
    pub version: String,
}

impl std::ops::Deref for Plan {
    type Target = Shape;
    fn deref(&self) -> &Shape {
        &self.shape
    }
}

impl Plan {
    /// The text this plan was composed from, made whole.
    pub(super) fn edited_text(&self) -> Option<String> {
        self.text.as_ref().map(|t| t.get().into_owned())
    }

    /// Plans `composed` over the parts `names`, in the order `.part` lists them; the shape of `like` when its
    /// composition is this one. Refused (N022): a wire that names a port or part the record does not have.
    pub(super) fn build(
        composed: &Composed,
        text: Option<(&str, &Text)>,
        names: &[String],
        like: Option<&Plan>,
    ) -> Result<Plan, RunError> {
        let version = text.map(|(v, _)| v.to_string()).unwrap_or_default();
        let text = text.map(|(_, t)| t.clone());
        if let Some(like) = like.filter(|l| l.composed == *composed) {
            return Ok(Plan {
                shape: like.shape.clone(),
                text,
                version,
            });
        }
        let index = |n: &str| names.iter().position(|x| x == n);
        let order = composed.order.iter().filter_map(|n| index(n)).collect();
        let mut wires = Vec::new();
        for w in &composed.wires {
            let (Some((from, port)), Some((to, address))) = (handle(&w.from, "out"), handle(&w.to, "in")) else {
                return Err(refuse(
                    N022,
                    format!("the wire `{} -> {}` names no ports", w.from, w.to),
                ));
            };
            let (Some(from), Some(to)) = (index(from), index(to)) else {
                return Err(refuse(
                    N022,
                    format!("the wire `{} -> {}` names no parts", w.from, w.to),
                ));
            };
            wires.push(WirePlan {
                from,
                port: port.to_string(),
                to,
                address: address.to_string(),
                event: w.kind == "event",
                delay: w.delay,
                overflow: match w.overflow.as_deref() {
                    Some("keepLast") => Some(Overflow::KeepLast),
                    Some("keepFirst") => Some(Overflow::KeepFirst),
                    _ => None,
                },
                renames: w.renames.clone(),
                conversions: w.conversions.clone(),
                sets: w.sets.clone(),
                text: format!("{} -> {}", w.from, w.to),
            });
        }
        let mut params = Vec::new();
        for w in &composed.param_wires {
            let Some((from, port)) = handle(&w.from, "out") else {
                return Err(refuse(
                    N022,
                    format!("the param wire from `{}` names no output", w.from),
                ));
            };
            let readers = composed
                .params
                .iter()
                .find(|p| p.name == w.param)
                .map(|p| p.read_by.iter().filter_map(|n| index(n)).collect())
                .unwrap_or_default();
            params.push(ParamPlan {
                from: index(from).ok_or_else(|| refuse(N022, format!("no part `{from}`")))?,
                port: port.to_string(),
                slider: w.param.clone(),
                readers,
            });
        }
        Ok(Plan {
            shape: Rc::new(Shape {
                composed: composed.clone(),
                order,
                wires,
                params,
            }),
            text,
            version,
        })
    }

    /// Why `new` cannot be put in force in place of this plan's composition: what it changed, or
    /// `None` when it keeps the same parts and wires. A wire's own details (renames, constants,
    /// conversions, an overflow policy) may differ; which parts there are, which ports are wired and
    /// how (event or value, delayed), the sliders, the order and the clock source may not.
    pub(super) fn changed_by(&self, new: &Composed) -> Option<String> {
        let old = &self.composed;
        if old.clock != new.clock {
            return Some(format!(
                "the clock source changed from `{}` to `{}`",
                old.clock, new.clock
            ));
        }
        // a part of another package is another part: its build's key covers its package's files
        let names = |c: &Composed| {
            c.parts
                .iter()
                .map(|p| format!("{} ({})", p.name, p.package))
                .collect::<Vec<_>>()
        };
        if names(old) != names(new) {
            return Some(format!(
                "the parts changed from [{}] to [{}]",
                names(old).join(", "),
                names(new).join(", ")
            ));
        }
        if old.order != new.order {
            return Some("the order the parts step in changed".to_string());
        }
        let ends = |c: &Composed| {
            c.wires
                .iter()
                .map(|w| (w.from.clone(), w.to.clone(), w.kind, w.delay))
                .collect::<Vec<_>>()
        };
        if ends(old) != ends(new) {
            return Some("the wires changed".to_string());
        }
        let param_wires = |c: &Composed| {
            c.param_wires
                .iter()
                .map(|w| (w.from.clone(), w.param.clone()))
                .collect::<Vec<_>>()
        };
        if param_wires(old) != param_wires(new) {
            return Some("the param wires changed".to_string());
        }
        let sliders = |c: &Composed| {
            c.params
                .iter()
                .map(|p| (p.name.clone(), p.kind, p.read_by.clone()))
                .collect::<Vec<_>>()
        };
        if sliders(old) != sliders(new) {
            return Some("the sliders, or the parts that read them, changed".to_string());
        }
        None
    }

    /// Whether wire `w` of this plan and of `other` carry a value the same way.
    pub(super) fn carries_as(&self, other: &Plan, w: usize) -> bool {
        let (a, b) = (&self.wires[w], &other.wires[w]);
        a.renames == b.renames && a.conversions == b.conversions && a.sets == b.sets
    }
}
