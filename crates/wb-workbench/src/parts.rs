//! A part, read from its built Program: its language's ports, value outputs and clock, through
//! wb-run's one port reader (`wb_run::language_at`, by the part's `let`).

use bench_check::{Checked, DeclRef, FileId, LanguageInfo, TyId};
use bench_eval::Program;
use bench_rt::Outcome;
use bench_rt::value::Val;
use bench_syntax::ast::TypeId;
use wb_run::{Clock, FirstState, Port};

/// A `step` port with the syntax node of its type, which carries a frame's tag.
#[derive(Clone, Debug)]
pub struct PortInfo {
    pub port: Port,
    pub file: FileId,
    pub node: Option<TypeId>,
}

/// A value output: a state's `out` field.
#[derive(Clone, Debug)]
pub struct OutInfo {
    pub name: String,
    pub ty: TyId,
    pub file: FileId,
    pub node: Option<TypeId>,
}

#[derive(Clone, Debug)]
pub struct PartInfo {
    pub name: String,
    pub language: LanguageInfo,
    /// The package the part's language is declared in.
    pub package: String,
    pub ports: Vec<PortInfo>,
    pub outs: Vec<OutInfo>,
    /// `None` when `clock` could not be read (S128).
    pub clock: Result<Clock, String>,
    /// The top-level params the part's chain holds (`[wb.params]`).
    pub holds: Vec<DeclRef>,
    /// The Controls its package's `ui` block declares: each one's name, and the text of its declaration after the `=`.
    pub controls: Vec<(String, String)>,
    /// The `KeyboardEvent.code`s each of those Controls claims, by Control (`[wb.page-controls]`, S121, S129).
    pub keys: Vec<(String, Vec<String>)>,
    /// The extent each of the package's frames has at the part's first state (`frame <F>(st, p) -> Extent` in its `ui`
    /// block), by frame name: what `fit`, `stretch` and an anchor read (S256).
    pub extents: Vec<(String, wb_ui::node::Extent)>,
    /// The part's first state, when reading its extents evaluated `init`: the run that starts on the same text takes it
    /// rather than evaluate `init` again (`WorkbenchRun::start_source_from`).
    pub first: Option<FirstState>,
}

/// The `control` entries of the `ui` blocks of the language rooted at `root`.
fn controls_of(ck: &Checked, root: DeclRef) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for u in ck.uis.iter().filter(|u| u.root == root) {
        let file = ck.file(u.decl.file);
        let Some(bench_syntax::ast::Decl::Ui { entries, .. }) = file.parsed.file.decls.get(u.decl.index as usize)
        else {
            continue;
        };
        for e in u.entries.iter().filter(|e| e.kind == bench_check::UiEntryKind::Control) {
            if let Some(bench_syntax::ast::UiEntry::Control { value, .. }) = entries.get(e.index as usize) {
                let span = file.parsed.ast[*value].span;
                let text = file.text.get(span.start..span.end).unwrap_or("").to_owned();
                out.push((e.name.clone(), text));
            }
        }
    }
    out
}

/// The key codes each of `controls` claims, read as the page reads them.
fn keys_of(
    ck: &Checked,
    program: &mut Program,
    root: DeclRef,
    controls: &[(String, String)],
) -> Vec<(String, Vec<String>)> {
    let declared = wb_ui::render_check::program_controls(ck, program, root).unwrap_or_default();
    controls
        .iter()
        .map(|(name, _)| {
            let codes = declared
                .iter()
                .find(|c| c.name == *name)
                .map(wb_ui::keys::claimed_codes)
                .unwrap_or_default();
            (name.clone(), codes)
        })
        .collect()
}

/// The extents of the frames the language's `ui` blocks give one, called on the part's first state, and that state as a run
/// takes it. A frame whose extent cannot be called or read has none; a language that gives no frame one evaluates no
/// `init`.
fn extents_of(
    ck: &Checked,
    program: &mut Program,
    language: &LanguageInfo,
    state_ty: Option<TyId>,
    value: Option<&Val>,
) -> (Vec<(String, wb_ui::node::Extent)>, Option<FirstState>) {
    let (Some(value), Some(state_ty)) = (value, state_ty) else {
        return (Vec::new(), None);
    };
    let names: Vec<String> = ck
        .uis
        .iter()
        .filter(|u| u.root == language.root)
        .flat_map(|u| &u.entries)
        .filter(|e| e.kind == bench_check::UiEntryKind::Frame)
        .map(|e| e.name.clone())
        .collect();
    if names.is_empty() {
        return (Vec::new(), None);
    }
    let Some((state, first)) = FirstState::evaluate(ck, program, language.decl, state_ty, value.clone()) else {
        return (Vec::new(), None);
    };
    let reader = wb_ui::read::Reader::new(ck);
    let extents = names
        .into_iter()
        .filter_map(|name| {
            let got = program
                .call_ui(
                    language.root,
                    bench_check::UiEntryKind::Frame,
                    &name,
                    vec![state.clone(), value.clone()],
                )
                .ok()?;
            let Outcome::Value(v) = got else { return None };
            let extent = reader.extent_of(&v, language.root, &name).ok()?;
            Some((name, extent))
        })
        .collect();
    (extents, first)
}

/// A part's clock as the composition schedules it: an audio part steps on its block grid and plays nothing
/// (WORKBENCH.md `[wb.audio]`), so it is a tick of one block.
fn grid_clock(c: Clock) -> Clock {
    match c.period() {
        Some(p) => Clock::Tick(p),
        None => c,
    }
}

/// Reads the part `name`.
pub fn read(ck: &Checked, program: &mut Program, name: &str) -> Result<PartInfo, String> {
    let decl = program
        .program_decl(name)
        .ok_or_else(|| format!("`{name}` is no Program"))?;
    let lang = wb_run::language_at(ck, program, decl).ok_or_else(|| format!("`{name}` has no language"))?;
    let language = lang.info.clone();
    let file = ck.file(language.decl.file);
    let package = file.pkg.clone().unwrap_or_else(|| file.path.clone());
    let ports = lang
        .ports
        .iter()
        .map(|p| PortInfo {
            port: p.clone(),
            file: language.decl.file,
            node: Some(p.node),
        })
        .collect();
    let outs = lang
        .outputs
        .iter()
        .map(|o| OutInfo {
            name: o.name.clone(),
            ty: o.ty,
            file: o.file,
            node: Some(o.node),
        })
        .collect();
    let value = program.program_value(name).cloned();
    let clock = match (lang.has_clock, value.clone()) {
        (false, _) => Ok(Clock::Demand),
        (true, Some(v)) => match program.hook_of(language.decl, "clock", vec![v]) {
            Ok(r) => match r.outcome {
                Outcome::Value(v) => wb_run::clock_of(ck, &v).map_err(|e| e.message).map(grid_clock),
                Outcome::Failed(_) => Err("`clock` failed".to_string()),
            },
            Err(e) => Err(format!("`clock` stopped: {e:?}")),
        },
        _ => Err("the part has no value".to_string()),
    };
    let mut holds = Vec::new();
    if let Some(v) = &value {
        held_params(ck, v, &mut holds, 0);
    }
    let controls = controls_of(ck, language.root);
    let keys = keys_of(ck, program, language.root, &controls);
    let (extents, first) = extents_of(ck, program, &language, lang.state_ty, value.as_ref());
    Ok(PartInfo {
        controls,
        keys,
        extents,
        first,
        name: name.to_string(),
        language,
        package,
        ports,
        outs,
        clock,
        holds,
    })
}

/// The top-level params a value holds, found by walking it (a `Param` held in a field is an id).
fn held_params(ck: &Checked, v: &Val, out: &mut Vec<DeclRef>, depth: usize) {
    if depth > 64 {
        return;
    }
    match v {
        Val::Param(id, _) => {
            if let Some(d) = ck.const_order.get(id.index())
                && !out.contains(d)
            {
                out.push(*d);
            }
        }
        Val::Record(r) | Val::Case(r) => r.fields.iter().for_each(|f| held_params(ck, f, out, depth + 1)),
        Val::List(xs) | Val::Tuple(xs) => xs.iter().for_each(|f| held_params(ck, f, out, depth + 1)),
        _ => {}
    }
}
