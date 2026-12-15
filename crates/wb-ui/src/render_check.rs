//! The render check of a package's views and panels (`[render.check]`; the retired JS view module's README for what each code
//! means). Each view and panel of a `ui` block is run on each situation it is given (a part's `init` state and the
//! first instants of a run, and every `preview`) and what is left after the checker's share is reported: a trap
//! (W001), a misplaced attribute or a frame rule broken (W007), keys twice (G008), the drags' W009, W012 and W013, a bound input's W009 (its range outside its target's, or a target with no literal to write: `check_bind`),
//! and a panel's G codes.
//!
//! **Nothing is built per value.** A send is judged by its declared type and range (`check_drag`, `check_bind`), so this check
//! never builds a Program; whether a value builds is [`crate::send_judge`]'s, asked when it is sent. Results are
//! cached by the hash of the texts, the view, the situation's state and Program and the cell, so a recheck of an
//! unchanged text renders nothing (`RenderCheck::renders` counts what was rendered).

use crate::check_bind::{check_binds, never_writes, unwritable};
use crate::check_drag::check_drags;
use crate::controls::Control;
use crate::findings::{Finding, unhittable_transforms, visit_surfaces};
use crate::lower::Options;
use crate::measure::{Measurer, PANEL_FACE};
use crate::node::GestureKind;
use crate::panel_read::{BoxReader, PanelOptions};
use crate::read::Reader;
use crate::view::View;
use bench_check::{Checked, FileId, UiEntryKind};
use bench_eval::json::{json_to_val, val_to_json};
use bench_eval::{Outcome, Program, RunError, UiItem};
use bench_rt::Val;
use bench_rt::binary::state_hash;
use std::collections::HashMap;
use wb_abi::schema::VIEW_NODE_BASE;
use wb_base::{Span, Value, sha256};
use wb_panel::{DEFAULT_CELL, inspect};

/// A state and the Program it is a state of: what a view is run on.
#[derive(Clone, Debug)]
pub struct Situation {
    /// Said in a finding: `init`, `t=2`, or a `preview`'s name.
    pub name: String,
    pub state: Val,
    pub program: Val,
}

/// One finding of the render check and where it belongs: the view's name in its `ui` block's file.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub file: FileId,
    pub span: Span,
    pub view: String,
    pub situation: String,
    pub finding: Finding,
}

/// The check, with what it has already found.
#[derive(Default)]
pub struct RenderCheck {
    cache: HashMap<[u8; 32], Vec<Found>>,
    renders: usize,
    /// The views are drawn in a workbench's panes, which ask the GPU for no program: a surface in a view is
    /// said (W017, `[gpu.surface-workbench]`), for it draws nothing there.
    workbench: bool,
}

/// The W001 a trap or a run error is.
pub fn trap_finding(e: RunError) -> Finding {
    let message = match e {
        RunError::Trap(t) => format!("trap {}: {}", t.kind.code(), t.kind.message()),
        RunError::Internal(_) => "the interpreter does not run this form (a kit bug)".to_string(),
        e => format!("{e:?}"),
    };
    Finding {
        code: "W001",
        message,
        fix: "make the view total: a trap on a state a run can reach shows its part's text instead of the view".into(),
    }
}

fn hash_of(ck: &Checked, ty: bench_check::TyId, v: &Val) -> [u8; 32] {
    state_hash(ck, ty, v).unwrap_or_else(|_| sha256(v.show().as_bytes()))
}

impl RenderCheck {
    pub fn new() -> RenderCheck {
        RenderCheck::default()
    }

    /// The check of a workbench file's parts: their views are drawn in the workbench's panes, which ask the GPU
    /// for no program, so a surface in a view draws nothing and is said (W017). A Program run alone on the page
    /// draws its surfaces, and the check [`RenderCheck::new`] makes of it says nothing.
    pub fn for_workbench() -> RenderCheck {
        RenderCheck {
            workbench: true,
            ..Default::default()
        }
    }

    /// How many views and panels this check has rendered: a recheck of an unchanged text adds none.
    pub fn renders(&self) -> usize {
        self.renders
    }

    /// Checks every view and panel of the `ui` blocks whose root is `root` on each of `situations`. `text` is the
    /// hash of every text the package is made of: when it changes, what was found is dropped.
    pub fn check(
        &mut self,
        ck: &Checked,
        program: &mut Program,
        text: [u8; 32],
        root: bench_check::DeclRef,
        situations: &[Situation],
        cell: Option<(f64, f64)>,
    ) -> Vec<Found> {
        let cell = cell.unwrap_or(DEFAULT_CELL);
        let items = program.ui_items();
        let mut out = Vec::new();
        for item in items
            .iter()
            .filter(|i| matches!(i.entry.kind, UiEntryKind::View | UiEntryKind::Panel))
        {
            let Some(ui) = ck.uis.iter().find(|u| u.decl == item.block) else {
                continue;
            };
            if ui.root != root {
                continue;
            }
            let Some(sig) = item.entry.sig.as_ref() else { continue };
            let (Some(st_ty), Some(p_ty)) = (sig.params.first().map(|q| q.ty), sig.params.get(1).map(|q| q.ty)) else {
                continue;
            };
            for s in situations {
                let mut key = Vec::new();
                key.extend_from_slice(&text);
                key.extend_from_slice(item.entry.name.as_bytes());
                key.push(0);
                key.extend_from_slice(&hash_of(ck, st_ty, &s.state));
                key.extend_from_slice(&hash_of(ck, p_ty, &s.program));
                key.extend_from_slice(&cell.0.to_bits().to_le_bytes());
                key.extend_from_slice(&cell.1.to_bits().to_le_bytes());
                let key = sha256(&key);
                let found = match self.cache.get(&key) {
                    Some(f) => f.clone(),
                    None => {
                        self.renders += 1;
                        let f = run_one(ck, program, &items, item, s, cell, self.workbench);
                        self.cache.insert(key, f.clone());
                        f
                    }
                };
                out.extend(found.into_iter().map(|mut f| {
                    f.situation = s.name.clone();
                    f
                }));
            }
        }
        out
    }
}

/// Where a finding about `item` is placed: the view's name in its block's file.
pub fn place(ck: &Checked, item: &UiItem) -> (FileId, Span) {
    let file = ck.file(item.block.file);
    let span = match file.parsed.file.decls.get(item.block.index as usize) {
        Some(bench_syntax::ast::Decl::Ui { entries, .. }) => match entries.get(item.entry.index as usize) {
            Some(bench_syntax::ast::UiEntry::Fn(f)) => f.head.span,
            _ => Span::new(0, 0),
        },
        _ => Span::new(0, 0),
    };
    (item.block.file, span)
}

fn run_one(
    ck: &Checked,
    program: &mut Program,
    items: &[UiItem],
    item: &UiItem,
    s: &Situation,
    cell: (f64, f64),
    workbench: bool,
) -> Vec<Found> {
    let (file, span) = place(ck, item);
    let name = item.entry.name.clone();
    let found = |finding: Finding| Found {
        file,
        span,
        view: name.clone(),
        situation: String::new(),
        finding,
    };
    let say = |code: &'static str, message: String, fix: &str| {
        found(Finding {
            code,
            message,
            fix: fix.into(),
        })
    };
    let Some(sig) = item.entry.sig.as_ref() else {
        return Vec::new();
    };
    let Some(view_ty) = sig.params.get(2).map(|q| q.ty) else {
        return Vec::new();
    };
    // The View a host would hand it: no time, a live run, the extent of its frame.
    let mut fields = vec![
        ("time", Value::Number(0.0)),
        ("paused", Value::Bool(false)),
        ("live", Value::Bool(true)),
    ];
    let mut extent_val = None;
    if let Some(frame) = &item.entry.frame
        && let Some(f) = items
            .iter()
            .find(|i| i.root == item.root && i.entry.kind == UiEntryKind::Frame && &i.entry.name == frame)
    {
        let got = program.call_ui(
            item.root,
            UiEntryKind::Frame,
            frame,
            vec![s.state.clone(), s.program.clone()],
        );
        match got {
            Ok(Outcome::Value(v)) => {
                if let Some(ret) = f.entry.sig.as_ref().map(|g| g.ret)
                    && let Ok(j) = val_to_json(ck, ret, &v)
                {
                    fields.push(("extent", j));
                }
                extent_val = Some(v);
            }
            Ok(Outcome::Failed(v)) => return vec![say("W001", format!("frame `{frame}` failed: {}", v.show()), "")],
            Err(e) => return vec![found(trap_finding(e))],
        }
    }
    let Ok(view_val) = json_to_val(ck, view_ty, &Value::object(fields)) else {
        return Vec::new();
    };
    let args = vec![s.state.clone(), s.program.clone(), view_val];
    let val = match program.call_ui(item.root, item.entry.kind, &name, args) {
        Ok(Outcome::Value(v)) => v,
        Ok(Outcome::Failed(v)) => return vec![say("W001", format!("`{name}` failed: {}", v.show()), "")],
        Err(e) => return vec![found(trap_finding(e))],
    };
    if item.entry.kind == UiEntryKind::Panel {
        return panel(ck, &val, cell, program, &found, &say);
    }
    let reader = Reader::new(ck);
    let node = match reader.node(&val) {
        Ok(n) => n,
        Err(e) => return vec![say("W007", format!("the nodes cannot be read: {e:?}"), "")],
    };
    let extent = extent_val
        .as_ref()
        .zip(item.entry.frame.as_deref())
        .and_then(|(v, frame)| reader.extent_of(v, item.root, frame).ok());
    let mut view = View::new(1, VIEW_NODE_BASE, 100_000);
    let mut out: Vec<Found> = Vec::new();
    match view.render(&node, extent.as_ref(), &Options::default()) {
        Ok(r) => out.extend(r.findings.into_iter().map(found)),
        Err(t) => out.push(say(
            "W007",
            format!("the view makes {} nodes, more than a view may hold", t.nodes),
            "",
        )),
    }
    out.extend(unhittable_transforms(&node).into_iter().map(found));
    // a workbench's panes ask the GPU for no program (`[gpu.surface-workbench]`), so a surface here draws
    // nothing: the check says so, where the page shows a blank canvas
    if workbench {
        visit_surfaces(&node, &mut |_| {
            out.push(say(
                "W017",
                "a surface in a workbench's view draws nothing: a workbench's panes ask the GPU for no program".into(),
                "compute the picture's pixels in the Program and show them with `image(<w>, <h>, <rgba>)`, which a workbench's panes draw",
            ));
        });
    }
    if let Val::Record(r) = &s.program {
        out.extend(check_binds(ck, &view, program, r.decl).into_iter().map(found));
    }
    if let Some(controls) = program_controls(ck, program, item.root) {
        out.extend(
            check_drags(ck, &view, &controls, extent.as_ref())
                .findings
                .into_iter()
                .map(found),
        );
        // a `label:` function that traps leaves its Control in the form with the member read as words; the trap is a W001
        for t in controls.iter().flat_map(|c| &c.label_traps) {
            out.push(say("W001", format!("label function: {}", t.message), ""));
        }
    }
    out
}

fn panel(
    ck: &Checked,
    val: &Val,
    cell: (f64, f64),
    program: &mut Program,
    found: &dyn Fn(Finding) -> Found,
    say: &dyn Fn(&'static str, String, &str) -> Found,
) -> Vec<Found> {
    let read = match BoxReader::new(ck).read(val, &PanelOptions::default()) {
        Ok(r) => r,
        Err(e) => return vec![say("G001", format!("the panel returned no Box: {e:?}"), "")],
    };
    let mut out: Vec<Found> = Vec::new();
    // a `bind` slider writes its target (leaf VJYWgS): a target the Program never writes as a literal is
    // refused, or the slider's write lands in silence
    for g in &read.gestures {
        if g.gesture.kind == GestureKind::Bind
            && let Some(problem) = unwritable(ck, program, &g.target)
        {
            out.push(found(never_writes(&g.target, problem)));
        }
    }
    let measurer = Measurer::monospace();
    let Ok(inspected) = inspect(&read.node, cell.0, cell.1, &measurer.probe(PANEL_FACE)) else {
        return out;
    };
    out.extend(inspected.solved.diagnostics.iter().map(|d| {
        let code = wb_panel::codes::CODES
            .iter()
            .find(|c| c.code == d.code)
            .map_or("G001", |c| c.code);
        found(Finding {
            code,
            message: format!("{} (at {})", d.message, d.path),
            fix: d.fix.clone(),
        })
    }));
    out
}

/// Every Control of the `ui` blocks of the language rooted at `root`, read as the page does (`None` when one cannot be
/// read). Another package's Control of the same name is not it.
pub fn program_controls(ck: &Checked, program: &mut Program, root: bench_check::DeclRef) -> Option<Vec<Control>> {
    let names: Vec<String> = program
        .ui_items_of(root)
        .iter()
        .filter(|i| i.entry.kind == UiEntryKind::Control)
        .map(|i| i.entry.name.clone())
        .collect();
    let mut out = Vec::new();
    for n in names {
        let d = program.control_decl(root, &n).ok()??;
        out.push(Control::read(ck, &d)?);
    }
    Some(out)
}
