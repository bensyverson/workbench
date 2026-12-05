//! The `inout` rule that needs more than one argument: one place, one name per call
//! (`[inout.one-place]`, with `[decide.capture]`'s captured reads). The marks themselves (`&` at
//! both ends, `[inout.call-on-value]`) are the typing's; storing or returning an `inout`
//! parameter copies its value (`[decide.inout-copies]`), so nothing here refuses it.

use super::place::{Mode, Place, Root};
use super::{Cx, codes};
use crate::checked::*;
use crate::visit::{Visitor, walk_expr};
use bench_syntax::ast::*;
use wb_base::Span;

/// Every place an expression reads: its names and paths, and the whole variable for each one a
/// lambda captures.
struct Reads<'c, 'a> {
    cx: &'c Cx<'a>,
    out: Vec<Place>,
    skip: Vec<Span>,
}

impl Visitor for Reads<'_, '_> {
    fn expr(&mut self, id: ExprId) {
        let span = self.cx.ast()[id].span;
        if self.skip.iter().any(|s| s.start <= span.start && span.end <= s.end) {
            return;
        }
        if let Some(ExprInfo {
            res: Res::Lambda(l), ..
        }) = self.cx.f.expr(id)
        {
            for &c in &l.captures {
                self.out.push(Place {
                    root: Root::Local(c),
                    segs: Vec::new(),
                });
            }
            self.skip.push(span);
        } else if let Some(p) = self.cx.place_of(id, Mode::Change) {
            self.out.push(p);
            self.skip.push(span);
        }
    }
}

impl Cx<'_> {
    pub(crate) fn reads_of(&self, e: ExprId) -> Vec<Place> {
        let mut r = Reads {
            cx: self,
            out: Vec::new(),
            skip: Vec::new(),
        };
        walk_expr(&self.f.parsed, e, &mut r);
        r.out
    }

    /// A change to a place ends the narrowings it may change.
    pub(crate) fn kill(&mut self, p: Place) {
        self.st.kill(&p);
        self.kill_log.push(p);
    }

    /// `[inout.one-place]`: a place passed `inout` is the only name for it in the call; then the
    /// places passed `inout` end their narrowings (`[settle.narrowing-ends]`).
    pub(crate) fn inout_checks(&mut self, c: &CallInfo) {
        if !c.args.iter().any(|a| a.inout) {
            return;
        }
        let changed: Vec<Option<Place>> = c
            .args
            .iter()
            .map(|a| if a.inout { self.change_place(a.expr) } else { None })
            .collect();
        let reads: Vec<Vec<Place>> = c.args.iter().map(|a| self.reads_of(a.expr)).collect();
        'pairs: for i in 0..c.args.len() {
            let Some(ci) = &changed[i] else {
                continue;
            };
            // `[decide.changing-call-reads]`: a core changing call reads its arguments first.
            if i == 0 && c.ufcs && matches!(c.target, CallTarget::Core(_)) {
                continue;
            }
            for j in 0..c.args.len() {
                if i != j && reads[j].iter().any(|r| r.touched_by(ci)) {
                    let (a, b) = (self.render(c.args[i].expr), self.render(c.args[j].expr));
                    let span = self.ast()[c.args[j].expr].span;
                    self.err(
                        span,
                        codes::OVERLAPPING_PLACES,
                        format!("`{a}` is changed by this call, and `{b}` reads the same place in it."),
                        "A call gets one name for a place it changes. Copy the other value into a `let` first, or pass only one of them; to swap two items, use `<xs>.swapAt(<i>, <j>)`.",
                    );
                    break 'pairs;
                }
            }
        }
        for p in changed.into_iter().flatten() {
            self.kill(p);
        }
    }
}
