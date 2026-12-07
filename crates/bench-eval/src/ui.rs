//! A built package's UI as values wb-ui reads (VIEWS.md "The `ui` block"): each view, panel, frame
//! extent and preview as a function to call with a state, the Program and a `View`; each Control as
//! its declaration, its kind's value and its Event input's record type. A Grip is no declaration:
//! it is the `grip(…)` gesture on a handle, which a view's nodes carry.

use crate::{Outcome, Program, RunError, with_stack};
use bench_check::{DeclRef, FileId, TyId, UiEntryInfo, UiEntryKind};
use bench_rt::value::Val;
use bench_rt::{Budget, Flow};
use bench_syntax::ast::{Decl, UiEntry};
use wb_base::Span;

/// One entry of a `ui` block: what it is, its label and note (`[ui.label]`) and, for a view, the
/// frame it draws in.
#[derive(Clone, Debug)]
pub struct UiItem {
    pub block: DeclRef,
    pub entry: UiEntryInfo,
    /// The first line of the entry's doc comment, else its name.
    pub label: String,
    /// The rest of the doc comment.
    pub note: Option<String>,
}

/// A Control as declared: its name, label, the value of its `.<kind>(…)` (a case of the kit's
/// `ControlKind`) and the record type of the Event input it plays.
#[derive(Clone, Debug)]
pub struct ControlDecl {
    pub item: UiItem,
    pub kind: Val,
    pub record: TyId,
}

fn split_doc(doc: Option<&str>, name: &str) -> (String, Option<String>) {
    let Some(doc) = doc.map(str::trim).filter(|d| !d.is_empty()) else {
        return (name.to_string(), None);
    };
    match doc.split_once('\n') {
        Some((first, rest)) => (
            first.trim().to_string(),
            Some(rest.trim().to_string()).filter(|r| !r.is_empty()),
        ),
        None => (doc.to_string(), None),
    }
}

impl Program<'_> {
    /// Every entry of the package's `ui` blocks, in source order.
    pub fn ui_items(&self) -> Vec<UiItem> {
        let ck = self.m.ck;
        let mut out = Vec::new();
        for ui in &ck.uis {
            let Decl::Ui { entries, .. } = &ck.file(ui.decl.file).parsed.file.decls[ui.decl.index as usize] else {
                continue;
            };
            for e in &ui.entries {
                let doc = match entries.get(e.index as usize) {
                    Some(UiEntry::Fn(f) | UiEntry::Frame(f) | UiEntry::Action(f)) => f.head.doc.as_deref(),
                    Some(UiEntry::Preview { f, .. }) => f.head.doc.as_deref(),
                    Some(UiEntry::Control { head, .. }) => head.doc.as_deref(),
                    _ => None,
                };
                let (label, note) = split_doc(doc, &e.name);
                out.push(UiItem {
                    block: ui.decl,
                    entry: e.clone(),
                    label,
                    note,
                });
            }
        }
        out
    }

    /// Calls the view, panel, frame extent or preview `name` of the `ui` block with `args`
    /// (`(st, p, v)` for a view or panel, `(st, p)` for an extent, none for a preview).
    pub fn call_ui(&mut self, kind: UiEntryKind, name: &str, args: Vec<Val>) -> Result<Outcome, RunError> {
        let budget = self.budget;
        self.call_ui_with_inouts(kind, name, args, budget).map(|(out, _)| out)
    }

    /// Calls the action `name` with `(st, p)`, or `(st, p, w)` for a sliced one, under `budget` (each call starts its counts
    /// over): what it gave, and the work record as the slice left it (`None` for an action with no `inout` work).
    pub fn call_action(
        &mut self,
        name: &str,
        args: Vec<Val>,
        budget: Budget,
    ) -> Result<(Outcome, Option<Val>), RunError> {
        self.call_ui_with_inouts(UiEntryKind::Action, name, args, budget)
            .map(|(out, mut inouts)| (out, inouts.pop().map(|(_, w)| w)))
    }

    fn call_ui_with_inouts(
        &mut self,
        kind: UiEntryKind,
        name: &str,
        args: Vec<Val>,
        budget: Budget,
    ) -> Result<(Outcome, Vec<(usize, Val)>), RunError> {
        let Some(item) = self.ui_items().into_iter().find(|i| {
            i.entry.name == name
                && match kind {
                    UiEntryKind::View | UiEntryKind::Panel => {
                        matches!(i.entry.kind, UiEntryKind::View | UiEntryKind::Panel)
                    }
                    k => i.entry.kind == k,
                }
        }) else {
            return Err(RunError::NoSuchFunction(name.to_string()));
        };
        let bytes = self.stack_bytes();
        let r = with_stack(bytes, || {
            self.m.reset(budget);
            self.m.set_stack_bytes(bytes);
            let called = self
                .m
                .call_ui(item.block, &item.entry, args, (FileId(0), Span::new(0, 0)));
            let inouts = called.inouts;
            match called.r {
                Ok(v) => Ok((Outcome::Value(v), inouts)),
                Err(Flow::Fail(v) | Flow::Raise(v)) => Ok((Outcome::Failed(v), inouts)),
                Err(Flow::Trap(t)) => Err(RunError::Trap(*t)),
                Err(Flow::Internal(i)) => Err(RunError::Internal(i)),
                Err(_) => Ok((Outcome::Value(Val::Unit), inouts)),
            }
        });
        r.map_err(|e| self.named(e))
    }

    /// The Control `name` as declared: its kind's value, evaluated now, and its record type.
    pub fn control_decl(&mut self, name: &str) -> Result<Option<ControlDecl>, RunError> {
        let Some(item) = self
            .ui_items()
            .into_iter()
            .find(|i| i.entry.kind == UiEntryKind::Control && i.entry.name == name)
        else {
            return Ok(None);
        };
        let Some(record) = item.entry.control.and_then(|t| match self.m.ck.types.kind(t) {
            bench_check::TyKind::Control(r) => Some(*r),
            _ => None,
        }) else {
            return Ok(None);
        };
        let Some(Decl::Ui { entries, .. }) =
            Some(&self.m.ck.file(item.block.file).parsed.file.decls[item.block.index as usize])
        else {
            return Ok(None);
        };
        let Some(UiEntry::Control { value, .. }) = entries.get(item.entry.index as usize) else {
            return Ok(None);
        };
        let value = *value;
        let kind = self.default_value(item.block, value)?;
        Ok(Some(ControlDecl { item, kind, record }))
    }
}
