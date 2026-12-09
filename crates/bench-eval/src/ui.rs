//! A built package's UI as values wb-ui reads (VIEWS.md "The `ui` block"): each view, panel, frame
//! extent and preview as a function to call with a state, the Program and a `View`; each Control as
//! its declaration, its kind's value and its Event input's record type. A Grip is no declaration:
//! it is the `grip(…)` gesture on a handle, which a view's nodes carry.

use crate::{Outcome, Program, RunError, with_stack};
use bench_check::{DeclInfo, DeclRef, FileId, TyId, UiEntryInfo, UiEntryKind};
use bench_rt::value::Val;
use bench_rt::{Budget, Flow};
use bench_syntax::ast::{Decl, UiEntry};
use std::rc::Rc;
use wb_base::Span;

/// One entry of a `ui` block: what it is, its label and note (`[ui.label]`) and, for a view, the
/// frame it draws in.
#[derive(Clone, Debug)]
pub struct UiItem {
    pub block: DeclRef,
    /// The root builder of the block's language: the part whose package declares the entry. A view, panel, frame or
    /// action name means one entry within a root, never across roots (`[frame.nominal]`).
    pub root: DeclRef,
    pub entry: UiEntryInfo,
    /// The first line of the entry's doc comment, else its name.
    pub label: String,
    /// The rest of the doc comment.
    pub note: Option<String>,
}

/// A Control as declared: its name, label, the value of its `.<kind>(…)` (a case of the kit's
/// `ControlKind`) and the record type it plays: its Event input's, or `Value<T>` for a `to:`.
#[derive(Clone, Debug)]
pub struct ControlDecl {
    pub item: UiItem,
    pub kind: Val,
    pub record: TyId,
    /// Where a Control with `to:` writes (`[control.to]`); `None` for one that plays an Event input.
    pub target: Option<ControlTarget>,
    /// The fields of the state a Control with `shows:` reads, outermost first (`[control.shows]`: `st.controls.focus` is
    /// `["controls", "focus"]`); `None` for one without. The checker holds the body to a field path, so it is read from
    /// the syntax, and a host reads the state at it.
    pub shows: Option<Vec<String>>,
    /// A choice's `label: <fn>` called for each member of its enum: the member and the text its option shows.
    pub labels: Vec<(String, String)>,
    /// The members whose `label:` call trapped: they have no label (the page reads the member as words) and the
    /// Control stays declared; each is a diagnostic at the label function.
    pub label_traps: Vec<LabelTrap>,
}

/// A `label:` function that trapped for one member of its enum.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LabelTrap {
    pub member: String,
    /// What a host shows: the member, the trap, the function and where it is (`<file> line <n>`).
    pub message: String,
    pub file: FileId,
    pub span: Span,
}

/// The place a Control's `to:` names: the address of a path in one built Program, and the type the
/// path reads as (its range included), which is what the Control plays.
#[derive(Clone, Debug)]
pub struct ControlTarget {
    pub address: String,
    pub ty: TyId,
}

/// A `ui` block's `page` (`[ui.page]`) as a host reads it: a pane is a view or panel of the block by name, a generated
/// pane (`controls`, `editor`, `diagnostics`) is named by its word, and a share is a plain number.
#[derive(Clone, Debug, PartialEq)]
pub enum PageTree {
    Pane(String),
    Generated(String),
    Row(Vec<(f64, PageTree)>),
    Column(Vec<(f64, PageTree)>),
    Tabs(Vec<PageTree>),
}

fn page_tree_of(ck: &bench_check::Checked, v: &Val) -> Option<PageTree> {
    let (Val::Case(r) | Val::Record(r)) = v else {
        return None;
    };
    let Some(DeclInfo::Union { cases }) = ck.decl(r.decl) else {
        return None;
    };
    let name = cases.get(r.index as usize)?.name.clone();
    let items = |v: &Val| -> Option<Vec<(f64, PageTree)>> {
        let Val::List(xs) = v else { return None };
        xs.iter()
            .map(|x| {
                let Val::Tuple(t) = x else { return None };
                Some((t.first()?.as_f64(), page_tree_of(ck, t.get(1)?)?))
            })
            .collect()
    };
    Some(match name.as_str() {
        // a `Pane` is a handle's tuple `(kind, block, view, …)`
        "pane" => {
            let Val::Tuple(t) = r.fields.first()? else { return None };
            let Val::Str(view) = t.get(2)? else { return None };
            PageTree::Pane((**view).clone())
        }
        "row" => PageTree::Row(items(r.fields.first()?)?),
        "column" => PageTree::Column(items(r.fields.first()?)?),
        "tabs" => {
            let Val::List(xs) = r.fields.first()? else { return None };
            PageTree::Tabs(xs.iter().map(|x| page_tree_of(ck, x)).collect::<Option<_>>()?)
        }
        generated => PageTree::Generated(generated.to_owned()),
    })
}

/// The fields of the state a Control entry's `shows: (st) => st.<a>.<b>` reads, from its syntax (`[control.shows]`).
fn shows_path(ast: &bench_syntax::ast::Ast, value: bench_syntax::ast::ExprId) -> Option<Vec<String>> {
    use bench_syntax::ast::{Body, ExprKind};
    let ExprKind::Dot { args: Some(args), .. } = &ast[value].kind else {
        return None;
    };
    let shows = args.iter().find(|a| a.label.as_deref() == Some("shows"))?;
    let ExprKind::Lambda {
        body: Body::Expr(first),
        ..
    } = &ast[shows.value].kind
    else {
        return None;
    };
    let mut cur = *first;
    let mut path = Vec::new();
    loop {
        match &ast[cur].kind {
            ExprKind::Paren(inner) => cur = *inner,
            ExprKind::Member { object, name, .. } => {
                path.push(name.clone());
                cur = *object;
            }
            ExprKind::Ident(_) => {
                path.reverse();
                return (!path.is_empty()).then_some(path);
            }
            _ => return None,
        }
    }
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
                    root: ui.root,
                    entry: e.clone(),
                    label,
                    note,
                });
            }
        }
        out
    }

    /// The entries of the `ui` blocks of the language whose root builder is `root`: what a part of that builder names.
    /// Two packages that each declare an entry of one name stay apart; this is the one lookup of an entry by name.
    pub fn ui_items_of(&self, root: DeclRef) -> Vec<UiItem> {
        let mut items = self.ui_items();
        items.retain(|i| i.root == root);
        items
    }

    /// Calls the view, panel, frame extent or preview `name` of the `ui` blocks of `root`'s language with `args`
    /// (`(st, p, v)` for a view or panel, `(st, p)` for an extent, none for a preview).
    pub fn call_ui(
        &mut self,
        root: DeclRef,
        kind: UiEntryKind,
        name: &str,
        args: Vec<Val>,
    ) -> Result<Outcome, RunError> {
        let budget = self.budget;
        self.call_ui_with_inouts(root, kind, name, args, budget)
            .map(|(out, _)| out)
    }

    /// Calls the action `name` with `(st, p)`, or `(st, p, w)` for a sliced one, under `budget` (each call starts its counts
    /// over): what it gave, and the work record as the slice left it (`None` for an action with no `inout` work).
    pub fn call_action(
        &mut self,
        root: DeclRef,
        name: &str,
        args: Vec<Val>,
        budget: Budget,
    ) -> Result<(Outcome, Option<Val>), RunError> {
        self.call_ui_with_inouts(root, UiEntryKind::Action, name, args, budget)
            .map(|(out, mut inouts)| (out, inouts.pop().map(|(_, w)| w)))
    }

    fn call_ui_with_inouts(
        &mut self,
        root: DeclRef,
        kind: UiEntryKind,
        name: &str,
        args: Vec<Val>,
        budget: Budget,
    ) -> Result<(Outcome, Vec<(usize, Val)>), RunError> {
        let Some(item) = self.ui_items_of(root).into_iter().find(|i| {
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

    /// The `page` entry of the `ui` block whose language's root builder is `root` (`[ui.page]`), evaluated now; `None` when
    /// the block has none.
    pub fn page_tree(&mut self, root: DeclRef) -> Result<Option<PageTree>, RunError> {
        let ck = self.m.ck;
        let Some(ui) = ck.uis.iter().find(|u| u.root == root) else {
            return Ok(None);
        };
        let block = ui.decl;
        let Some(entry) = ui.entries.iter().find(|e| e.kind == UiEntryKind::Page) else {
            return Ok(None);
        };
        let Decl::Ui { entries, .. } = &ck.file(block.file).parsed.file.decls[block.index as usize] else {
            return Ok(None);
        };
        let Some(UiEntry::Page { value, .. }) = entries.get(entry.index as usize) else {
            return Ok(None);
        };
        let v = self.default_value(block, *value)?;
        Ok(page_tree_of(ck, &v))
    }

    /// The Control `name` of the `ui` blocks of `root`'s language as declared: its kind's value, evaluated now, and its
    /// record type. A Control with `to:` takes the first Program of the block's builder as its `p`.
    pub fn control_decl(&mut self, root: DeclRef, name: &str) -> Result<Option<ControlDecl>, RunError> {
        self.control_decl_in(root, name, None)
    }

    /// The Control `name` as declared, its `to:` read over the Program `program` (`None` when the
    /// package has no such Program, or it is of another builder).
    pub fn control_decl_for(&mut self, name: &str, program: &str) -> Result<Option<ControlDecl>, RunError> {
        let Some(root) = self.root_of(program) else {
            return Ok(None);
        };
        self.control_decl_in(root, name, Some(program))
    }

    fn control_decl_in(
        &mut self,
        root: DeclRef,
        name: &str,
        program: Option<&str>,
    ) -> Result<Option<ControlDecl>, RunError> {
        let Some(item) = self
            .ui_items_of(root)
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
        let mut kind = self.default_value(item.block, value)?;
        let mut target = None;
        if let Some(ty) = item.entry.target {
            let Some(address) = self.target_address(&item, &mut kind, program)? else {
                return Ok(None);
            };
            target = Some(ControlTarget { address, ty });
        }
        let (labels, label_traps) = self.option_labels(&kind, record, target.as_ref().map(|t| t.ty));
        let shows = shows_path(&self.m.ck.file(item.block.file).parsed.ast, value);
        Ok(Some(ControlDecl {
            item,
            kind,
            record,
            target,
            shows,
            labels,
            label_traps,
        }))
    }

    /// The text a choice's `label:` function gives each member of the enum it plays (`[gesture.options]`); none without one.
    fn option_labels(
        &mut self,
        kind: &Val,
        record: TyId,
        target: Option<TyId>,
    ) -> (Vec<(String, String)>, Vec<LabelTrap>) {
        let ck = self.m.ck;
        let Val::Case(rec) = kind else {
            return (Vec::new(), Vec::new());
        };
        let Some(DeclInfo::Union { cases }) = ck.decl(rec.decl) else {
            return (Vec::new(), Vec::new());
        };
        let Some(at) = cases
            .get(rec.index as usize)
            .and_then(|c| c.fields.iter().position(|f| f.name == "label"))
        else {
            return (Vec::new(), Vec::new());
        };
        let Some(f @ Val::Func(_)) = rec.fields.get(at).cloned() else {
            return (Vec::new(), Vec::new());
        };
        let played = target.or_else(|| match ck.types.kind(record) {
            bench_check::TyKind::Record(d) => match ck.decl(*d) {
                Some(DeclInfo::Record { fields }) => fields.iter().find(|x| x.name == "value").map(|x| x.ty),
                _ => None,
            },
            _ => None,
        });
        let Some(played) = played else {
            return (Vec::new(), Vec::new());
        };
        let bench_check::TyKind::Enum(ed) = ck.types.kind(ck.types.decay(played)).clone() else {
            return (Vec::new(), Vec::new());
        };
        let Some(DeclInfo::Enum { members }) = ck.decl(ed) else {
            return (Vec::new(), Vec::new());
        };
        let budget = self.budget;
        let bytes = self.stack_bytes();
        let mut out = Vec::new();
        let mut traps = Vec::new();
        for (i, m) in members.iter().enumerate() {
            let r = with_stack(bytes, || {
                self.m.reset(budget);
                self.m.set_stack_bytes(bytes);
                self.m
                    .call_value(&f, vec![Val::Enum(ed, i as u32)], (FileId(0), Span::new(0, 0)))
            });
            match r {
                Ok(Val::Str(ref t)) => out.push((m.clone(), (**t).clone())),
                Err(Flow::Trap(t)) => {
                    let t = t.name_function(ck);
                    let file = ck.file(t.file);
                    let line = file.text.get(..t.span.start).map_or(1, |s| s.matches('\n').count() + 1);
                    let name = if t.function.is_empty() {
                        "the label function"
                    } else {
                        &t.function
                    };
                    traps.push(LabelTrap {
                        member: m.clone(),
                        message: format!(
                            "`{name}` stopped for `{m}` ({}), at {} line {line}; the option shows the member as words",
                            t.kind.message(),
                            file.path
                        ),
                        file: t.file,
                        span: t.span,
                    });
                }
                _ => {}
            }
        }
        (out, traps)
    }

    /// The address a Control's `to:` lambda gives when called with the Program `program` (else the
    /// first of the block's builder), which also takes the lambda's place in `kind`'s `to` field.
    fn target_address(
        &mut self,
        item: &UiItem,
        kind: &mut Val,
        program: Option<&str>,
    ) -> Result<Option<String>, RunError> {
        let ck = self.m.ck;
        let Some(root) = ck.uis.iter().find(|u| u.decl == item.block).map(|u| u.root) else {
            return Ok(None);
        };
        let Val::Case(rec) = kind else { return Ok(None) };
        let Some(DeclInfo::Union { cases }) = ck.decl(rec.decl) else {
            return Ok(None);
        };
        let Some(at) = cases
            .get(rec.index as usize)
            .and_then(|c| c.fields.iter().position(|f| f.name == "to"))
        else {
            return Ok(None);
        };
        let Some(Val::Func(_)) = rec.fields.get(at) else {
            return Ok(None);
        };
        let names = self.programs();
        let chosen = names.iter().find(|n| {
            program.is_none_or(|p| p == n.as_str())
                && matches!(self.program_value(n), Some(Val::Record(r)) if r.decl == root)
        });
        let Some(pv) = chosen.and_then(|n| self.program_value(n)).cloned() else {
            return Ok(None);
        };
        let f = rec.fields[at].clone();
        let budget = self.budget;
        let bytes = self.stack_bytes();
        let r = with_stack(bytes, || {
            self.m.reset(budget);
            self.m.set_stack_bytes(bytes);
            self.m.call_value(&f, vec![pv], (FileId(0), Span::new(0, 0)))
        });
        match &r {
            Ok(Val::Str(address)) => {
                Rc::make_mut(rec).fields[at] = Val::Str(address.clone());
                Ok(Some(address.to_string()))
            }
            Ok(_) => Ok(None),
            Err(Flow::Trap(t)) => Err(self.named(RunError::Trap((**t).clone()))),
            Err(_) => Ok(None),
        }
    }
}
