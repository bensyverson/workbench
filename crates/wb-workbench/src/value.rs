//! The built `Workbench` value, read back as data: its parts, wires, renames, sets, edges, clock and
//! page, each with the site of the step that wrote it (bench-eval's README, "Handles"). Nothing is
//! checked here; a value that is not what the checker promised is `None`.

use bench_check::{Checked, DeclInfo, DeclRef, FileId};
use bench_eval::Program;
use bench_rt::value::{Rec, Val};
use bench_syntax::ast::{Decl, ExprKind};
use std::rc::Rc;
use wb_base::Span;
pub use wb_run::composed::{Cell, Hits, Layer};

/// The fields of the kit's `Workbench` builder, in the order `workbench.bench` declares them.
const PART: usize = 0;
const WIRE: usize = 1;
const RENAMES: usize = 2;
const SETS: usize = 3;
const EDGE: usize = 4;
const HIDE: usize = 5;
const CLOCK: usize = 6;
const SHOW: usize = 7;
const FIELDS: usize = 8;

/// Where a step was written.
pub type Site = Option<(FileId, Span)>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandleKind {
    Part,
    In,
    Out,
    Frame,
    /// `<part>.view.<view>`: `port` holds the view's name.
    View,
    /// `page.out.<control>`: `port` holds the Control's name.
    PageOut,
    InField,
    OutField,
}

/// A handle as bench-eval builds it: `(kind, part, port, name?, field?)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Handle {
    pub kind: HandleKind,
    pub part: String,
    /// The port's name, or a union case's; the frame's name for a frame.
    pub port: String,
    /// The declared name of a port per declared name.
    pub name: Option<String>,
    pub field: Option<String>,
}

impl Handle {
    /// The handle as the file writes it: `<part>.out.<port>.<name>.<field>`.
    pub fn text(&self) -> String {
        let mut s = self.part.clone();
        let word = match self.kind {
            HandleKind::Part => return s,
            HandleKind::In | HandleKind::InField => "in",
            HandleKind::Out | HandleKind::OutField => "out",
            HandleKind::Frame => "frame",
            HandleKind::View => "view",
            HandleKind::PageOut => "page.out",
        };
        s.push('.');
        s.push_str(word);
        s.push('.');
        s.push_str(&self.port);
        if let Some(n) = &self.name {
            s.push('.');
            s.push_str(n);
        }
        if let Some(f) = &self.field {
            s.push('.');
            s.push_str(f);
        }
        s
    }
    /// The input or output the handle is on, without a field.
    pub fn port_only(&self) -> Handle {
        Handle {
            kind: match self.kind {
                HandleKind::InField => HandleKind::In,
                HandleKind::OutField => HandleKind::Out,
                k => k,
            },
            field: None,
            ..self.clone()
        }
    }
}

/// Where a wire ends.
#[derive(Clone, Debug, PartialEq)]
pub enum Sink {
    Port(Handle),
    /// A slider, by its `let`'s name.
    Param {
        name: String,
        decl: DeclRef,
    },
}

#[derive(Clone, Debug)]
pub struct WireIn {
    pub from: Handle,
    pub to: Sink,
    pub delay: bool,
    pub overflow: Option<String>,
    pub site: Site,
}

/// A wire from a Control the page plays, `page.out.<control>` (`[wb.page-controls]`).
#[derive(Clone, Debug)]
pub struct PageWireIn {
    pub control: String,
    pub to: Sink,
    /// The options the wire was written with: a page wire takes none (S102), but one written says more than the automatic wire.
    pub delay: bool,
    pub overflow: Option<String>,
    pub site: Site,
}

#[derive(Clone, Debug)]
pub struct RenameIn {
    pub from: Handle,
    pub to: Handle,
    pub site: Site,
}

#[derive(Clone, Debug)]
pub struct SetIn {
    pub at: Handle,
    pub value: Val,
    pub site: Site,
}

#[derive(Clone, Debug)]
pub struct EdgeIn {
    pub from: Handle,
    pub to: Handle,
    pub scale: Vec<f64>,
    pub offset: Vec<f64>,
    /// `fit` or `stretch`: the scale and offset come from the two frames' extents.
    pub word: Option<String>,
    /// The places of `from`'s extent and of `to`'s that meet, by axis (one place stands for every axis).
    pub anchor: Option<(Vec<String>, Vec<String>)>,
    pub site: Site,
}

pub struct WorkbenchIn {
    pub name: String,
    pub parts: Vec<(String, Site)>,
    pub wires: Vec<WireIn>,
    /// The wires that start at a page Control.
    pub page_wires: Vec<PageWireIn>,
    /// The inputs `.hide` takes a Control away from.
    pub hides: Vec<(Handle, Site)>,
    pub renames: Vec<RenameIn>,
    pub sets: Vec<SetIn>,
    pub edges: Vec<EdgeIn>,
    /// The clock's member name (`display`, `none`) and the `.clock(...)` site.
    pub clock: (String, Site),
    pub show: Option<(Cell, Site)>,
    /// The `let` of the whole chain.
    pub site: Site,
}

fn handle(v: &Val) -> Option<Handle> {
    let Val::Tuple(t) = v else { return None };
    let s = |i: usize| match t.get(i)? {
        Val::Str(s) => Some(s.to_string()),
        _ => None,
    };
    let opt = |i: usize| match t.get(i)? {
        Val::Str(s) => Some(Some(s.to_string())),
        Val::None => Some(None),
        _ => None,
    };
    let kind = match s(0)?.as_str() {
        "part" => HandleKind::Part,
        "in" => HandleKind::In,
        "out" => HandleKind::Out,
        "frame" => HandleKind::Frame,
        "view" => HandleKind::View,
        "page.out" => HandleKind::PageOut,
        "in.field" => HandleKind::InField,
        "out.field" => HandleKind::OutField,
        _ => return None,
    };
    Some(Handle {
        kind,
        part: s(1)?,
        port: s(2)?,
        name: opt(3)?,
        field: opt(4)?,
    })
}

fn rec(v: &Val) -> Option<&Rc<Rec>> {
    match v {
        Val::Record(r) | Val::Case(r) => Some(r),
        _ => None,
    }
}

fn floats(v: &Val) -> Option<Vec<f64>> {
    let Val::List(xs) = v else { return None };
    Some(xs.iter().map(Val::as_f64).collect())
}

fn member(ck: &Checked, v: &Val) -> Option<String> {
    let Val::Enum(d, i) = v else { return None };
    let Some(DeclInfo::Enum { members }) = ck.decl(*d) else {
        return None;
    };
    members.get(*i as usize).cloned()
}

fn case_name(ck: &Checked, r: &Rec) -> Option<String> {
    let Some(DeclInfo::Union { cases }) = ck.decl(r.decl) else {
        return None;
    };
    cases.get(r.index as usize).map(|c| c.name.clone())
}

fn cell(ck: &Checked, v: &Val) -> Option<Cell> {
    let r = rec(v)?;
    let name = case_name(ck, r)?;
    let items = |v: &Val| -> Option<Vec<(f64, Cell)>> {
        let Val::List(xs) = v else { return None };
        xs.iter()
            .map(|x| {
                let Val::Tuple(t) = x else { return None };
                Some((t.first()?.as_f64(), cell(ck, t.get(1)?)?))
            })
            .collect()
    };
    Some(match name.as_str() {
        "part" => Cell::Part(handle(r.fields.first()?)?.part),
        "view" => {
            let h = handle(r.fields.first()?)?;
            Cell::PartView {
                part: h.part,
                view: h.port,
            }
        }
        "stack" => {
            let Val::List(xs) = r.fields.first()? else { return None };
            Cell::Stack(xs.iter().map(|x| layer(ck, x)).collect::<Option<_>>()?)
        }
        "row" => Cell::Row(items(r.fields.first()?)?),
        "column" => Cell::Column(items(r.fields.first()?)?),
        "tabs" => {
            let Val::List(xs) = r.fields.first()? else { return None };
            Cell::Tabs(xs.iter().map(|x| cell(ck, x)).collect::<Option<_>>()?)
        }
        generated => Cell::View(generated.to_string()),
    })
}

/// One layer of a stack: a view, or `.over(view:, hits:)`. Its frame and place are the composition's to fill.
fn layer(ck: &Checked, v: &Val) -> Option<Layer> {
    let r = rec(v)?;
    let (h, hits) = match case_name(ck, r)?.as_str() {
        "view" => (handle(r.fields.first()?)?, Hits::Marked),
        "over" => {
            let hits = match member(ck, r.fields.get(1)?)?.as_str() {
                "all" => Hits::All,
                "none" => Hits::None,
                _ => Hits::Marked,
            };
            (handle(r.fields.first()?)?, hits)
        }
        _ => return None,
    };
    Some(Layer {
        part: h.part,
        view: h.port,
        hits,
        frame: None,
        place: None,
    })
}

/// The `.rename(...)` and `.set(...)` steps of the workbench's chain, in the order written, with the
/// span of each call from its dot to its closing parenthesis. They are exported step functions, not
/// builder fields, so the build records no site for them; the chain's syntax gives it.
fn function_steps(ck: &Checked, decl: DeclRef) -> (FileId, Vec<(String, Span)>) {
    let file = ck.file(decl.file);
    let ast = &file.parsed.ast;
    let mut steps = Vec::new();
    if let Some(Decl::Const { value, .. }) = file.parsed.file.decls.get(decl.index as usize) {
        let mut e = *value;
        while let ExprKind::Call { callee, .. } = &ast[e].kind {
            let ExprKind::Member { object, name, .. } = &ast[*callee].kind else {
                break;
            };
            let end = ast[e].span.end;
            let start = ast[*callee].span.end.saturating_sub(name.len() + 1);
            steps.push((name.clone(), Span::new(start, end)));
            e = *object;
        }
    }
    steps.reverse();
    (decl.file, steps)
}

/// The Programs of a built file that are workbenches (a value of the kit's `Workbench` builder), in
/// declaration order. A part is a Program too, and is not one.
pub fn workbenches(ck: &Checked, program: &Program) -> Vec<String> {
    program
        .programs()
        .into_iter()
        .filter(|name| {
            matches!(
                program.program_value(name),
                Some(Val::Record(r)) if ck.file(r.decl.file).package && ck.file(r.decl.file).path == "workbench"
            ) && read(ck, program, name).is_some()
        })
        .collect()
}

/// The workbench `name`, read back from its built value.
pub fn read(ck: &Checked, program: &Program, name: &str) -> Option<WorkbenchIn> {
    let Val::Record(r) = program.program_value(name)? else {
        return None;
    };
    let n = r.fields.len().checked_sub(3)?;
    if n != FIELDS {
        return None;
    }
    let Val::Tuple(item_sites) = &r.fields[n + 2] else {
        return None;
    };
    let span = |id: &Val| -> Site {
        match id {
            Val::Int(i) => program.site_span(*i),
            _ => None,
        }
    };
    let sites = |field: usize| -> Vec<Site> {
        match item_sites.get(field) {
            Some(Val::List(xs)) => xs.iter().map(span).collect(),
            Some(one) => vec![span(one)],
            None => Vec::new(),
        }
    };
    let at = |field: usize, i: usize| -> Site { sites(field).get(i).cloned().flatten() };
    let list = |field: usize| -> Option<&Vec<Val>> {
        match &r.fields[field] {
            Val::List(xs) => Some(&**xs),
            _ => None,
        }
    };
    let chain = span(&r.fields[n + 1]);
    let (fn_file, fn_steps) = program
        .program_decl(name)
        .map_or((FileId(0), Vec::new()), |d| function_steps(ck, d));
    let nth = |step: &str, i: usize| -> Site {
        fn_steps
            .iter()
            .filter(|(n, _)| n == step)
            .nth(i)
            .map(|(_, sp)| (fn_file, *sp))
    };
    let mut parts = Vec::new();
    for (i, v) in list(PART)?.iter().enumerate() {
        let s = at(PART, i);
        parts.push((handle(v)?.part, s));
    }
    let mut wires = Vec::new();
    let mut page_wires = Vec::new();
    for (i, v) in list(WIRE)?.iter().enumerate() {
        let s = at(WIRE, i);
        let w = rec(v)?;
        let to = rec(w.fields.get(1)?)?;
        let sink = match case_name(ck, to)?.as_str() {
            "port" => Sink::Port(handle(to.fields.first()?)?),
            _ => {
                let Val::Param(id, _) = to.fields.first()? else {
                    return None;
                };
                let decl = *ck.const_order.get(id.index())?;
                let bench_syntax::ast::Decl::Const { head, .. } =
                    ck.file(decl.file).parsed.file.decls.get(decl.index as usize)?
                else {
                    return None;
                };
                Sink::Param {
                    name: head.name.clone(),
                    decl,
                }
            }
        };
        let source = rec(w.fields.first()?)?;
        let delay = matches!(w.fields.get(2)?, Val::Bool(true));
        let overflow = match w.fields.get(3)? {
            Val::None => None,
            v => member(ck, v),
        };
        if case_name(ck, source)? == "page" {
            page_wires.push(PageWireIn {
                control: handle(source.fields.first()?)?.port,
                to: sink,
                delay,
                overflow,
                site: s,
            });
            continue;
        }
        wires.push(WireIn {
            from: handle(source.fields.first()?)?,
            to: sink,
            delay,
            overflow,
            site: s,
        });
    }
    let mut renames = Vec::new();
    for (i, v) in list(RENAMES)?.iter().enumerate() {
        let s = at(RENAMES, i).or(nth("rename", i));
        let x = rec(v)?;
        renames.push(RenameIn {
            from: handle(x.fields.first()?)?,
            to: handle(x.fields.get(1)?)?,
            site: s,
        });
    }
    let mut sets = Vec::new();
    for (i, v) in list(SETS)?.iter().enumerate() {
        let s = at(SETS, i).or(nth("set", i));
        let x = rec(v)?;
        sets.push(SetIn {
            at: handle(x.fields.first()?)?,
            value: x.fields.get(1)?.clone(),
            site: s,
        });
    }
    let mut edges = Vec::new();
    for (i, v) in list(EDGE)?.iter().enumerate() {
        let s = at(EDGE, i);
        let x = rec(v)?;
        edges.push(EdgeIn {
            from: handle(x.fields.first()?)?,
            to: handle(x.fields.get(1)?)?,
            scale: floats(x.fields.get(2)?)?,
            offset: floats(x.fields.get(3)?)?,
            word: match x.fields.get(4)? {
                Val::None => None,
                v => Some(member(ck, v)?),
            },
            anchor: match x.fields.get(5)? {
                Val::None => None,
                v => {
                    let a = rec(v)?;
                    let places = |v: &Val| -> Option<Vec<String>> {
                        let Val::List(xs) = v else { return None };
                        xs.iter().map(|p| member(ck, p)).collect()
                    };
                    Some((places(a.fields.first()?)?, places(a.fields.get(1)?)?))
                }
            },
            site: s,
        });
    }
    let mut hides = Vec::new();
    for (i, v) in list(HIDE)?.iter().enumerate() {
        hides.push((handle(v)?, at(HIDE, i)));
    }
    let clock_site = sites(CLOCK).first().cloned().flatten();
    let show_site = sites(SHOW).first().cloned().flatten();
    Some(WorkbenchIn {
        name: name.to_string(),
        parts,
        wires,
        page_wires,
        hides,
        renames,
        sets,
        edges,
        clock: (member(ck, &r.fields[CLOCK])?, clock_site),
        show: cell(ck, &r.fields[SHOW]).map(|c| (c, show_site)),
        site: chain,
    })
}
