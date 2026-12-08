//! What part of its state a view reads (leaf loRuJ5): the field paths written off the view's first parameter, in its
//! body and in its frame's, or the whole state when the parameter is used any other way (passed on whole, matched,
//! bound). A host keys a view's redraw on those parts of the state, so a view whose parts did not move is not drawn
//! again; the rest of what a view reads is the text (its Program value and every function it calls).

use crate::checked::*;
use crate::visit::{Visitor, walk_block};
use bench_syntax::ast::{Decl, ExprId, ExprKind, UiEntry};

/// The parts of the state a view reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StateReads {
    /// The whole state, or a view the checker does not know.
    Whole,
    /// Field paths (each a record field's index at each step), sorted, none under another; empty when the view reads
    /// none of the state.
    Paths(Vec<Vec<u32>>),
}

impl Checked {
    /// What the view or panel `name` of a `ui` block reads of its state, with the frame it draws in. A name in more than
    /// one block reads what each reads.
    pub fn view_reads(&self, name: &str) -> StateReads {
        let mut paths: Vec<Vec<u32>> = Vec::new();
        let mut found = false;
        for ui in &self.uis {
            let file = self.file(ui.decl.file);
            let Some(Decl::Ui { entries, .. }) = file.parsed.file.decls.get(ui.decl.index as usize) else {
                continue;
            };
            let Some(view) = ui
                .entries
                .iter()
                .find(|e| e.name == name && matches!(e.kind, UiEntryKind::View | UiEntryKind::Panel))
            else {
                continue;
            };
            found = true;
            let frame = view
                .frame
                .as_ref()
                .and_then(|f| ui.entries.iter().find(|e| e.kind == UiEntryKind::Frame && &e.name == f));
            for e in std::iter::once(view).chain(frame) {
                let body = match entries.get(e.index as usize) {
                    Some(UiEntry::Fn(f) | UiEntry::Frame(f)) => f.body,
                    _ => return StateReads::Whole,
                };
                let mut r = Reads {
                    file,
                    state: LocalId(e.first_local),
                    seen: Vec::new(),
                    paths: Vec::new(),
                };
                walk_block(&file.parsed, body, &mut r);
                paths.extend(r.paths);
            }
        }
        if !found || paths.iter().any(Vec::is_empty) {
            return StateReads::Whole;
        }
        paths.sort();
        paths.dedup();
        let kept: Vec<Vec<u32>> = paths
            .iter()
            .filter(|p| !paths.iter().any(|q| q.len() < p.len() && p.starts_with(q)))
            .cloned()
            .collect();
        StateReads::Paths(kept)
    }
}

/// Every use of the state parameter: the longest field path written off it (empty for a use of the whole).
struct Reads<'a> {
    file: &'a CheckedFile,
    state: LocalId,
    /// The nodes of the paths already taken (a walk meets a path's outermost node first).
    seen: Vec<ExprId>,
    paths: Vec<Vec<u32>>,
}

impl Reads<'_> {
    /// The field path `id` reads off the state, and its nodes; `None` when it reads none.
    fn path(&self, id: ExprId) -> Option<(Vec<u32>, Vec<ExprId>)> {
        let kind = &self.file.parsed.ast[id].kind;
        let Some(info) = self.file.expr(id) else {
            // a name the checker never resolved might be the state: read as the whole of it
            return matches!(kind, ExprKind::Ident(_)).then(|| (Vec::new(), vec![id]));
        };
        match (kind, &info.res) {
            (ExprKind::Ident(_), Res::Local(l)) if *l == self.state => Some((Vec::new(), vec![id])),
            (ExprKind::Member { object, .. }, Res::Field(i)) => {
                let (mut path, mut ids) = self.path(*object)?;
                path.push(*i);
                ids.push(id);
                Some((path, ids))
            }
            _ => None,
        }
    }
}

impl Visitor for Reads<'_> {
    fn expr(&mut self, id: ExprId) {
        if self.seen.contains(&id) {
            return;
        }
        if let Some((path, ids)) = self.path(id) {
            self.paths.push(path);
            self.seen.extend(ids);
        }
    }
}
