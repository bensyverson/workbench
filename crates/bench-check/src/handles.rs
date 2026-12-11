//! A workbench file's typed handles (WORKBENCH.md "Parts and handles"): `<part>`, `<part>.in.<port>`,
//! `.out.<port>`, `.in.<case>`, `.in.<port>.<name>`, `.frame.<frame>` and a port's `.<field>`, each
//! resolved from the part's own language (its `step` ports, its state's `out` fields, its frames) and
//! its own declared names, with the nearest name on a miss. No string names a port.

use crate::chain::nearest_tip;
use crate::checked::*;
use crate::codes;
use crate::cx::Cx;
use crate::expr::Out;
use crate::scope::Lookup;
use crate::sema::{Sema, decl_of};
use crate::source::Sources;
use crate::ty::*;
use bench_syntax::ast::*;
use wb_base::Span;

/// The package whose Workbench builder a workbench file chains.
const WORKBENCH_PACKAGE: &str = "workbench";

/// Whether the file `use`s the kit's `workbench` package: a workbench file (`[wb.file]`).
pub(crate) fn uses_workbench(src: &Sources, file: FileId) -> bool {
    src.files[file.0 as usize]
        .uses
        .iter()
        .flatten()
        .any(|u| src.files[u.0 as usize].pkg.as_deref() == Some(WORKBENCH_PACKAGE))
}

/// Whether `b` is the kit's `Workbench` builder.
pub(crate) fn is_workbench_builder(src: &Sources, b: DeclRef) -> bool {
    src.files[b.file.0 as usize].pkg.as_deref() == Some(WORKBENCH_PACKAGE) && decl_of(src, b).head().name == "Workbench"
}

/// How a port is read by a part (MODULES.md "Ports").
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum PortShape {
    /// An event input or output: a list of records or of a union.
    Event,
    /// A value input, or a state's `out` field.
    Value,
    /// `[<Name>: <T>]`: one value input per declared name of the kind.
    EachValue(DeclRef),
    /// `[<Name>: [<Rec> max <n>]]`: one event input per declared name of the kind.
    EachEvent(DeclRef),
}

/// One port of a language: a `step` parameter that is no `Time` or `Rng`, or a state `out` field.
#[derive(Clone, Debug)]
pub(crate) struct PortDesc {
    pub name: String,
    pub input: bool,
    pub shape: PortShape,
    /// What a field of the port's record is read from: the item of an event, the value, or the item
    /// of an each port.
    pub item: TyId,
}

pub(crate) fn is_core_record(src: &Sources, sema: &Sema, t: TyId, name: &str) -> bool {
    matches!(sema.types.kind(t), TyKind::Record(d) if d.file == sema.core_file && decl_of(src, *d).head().name == name)
}

/// The kind of name a map key is, when it is one the Program declares (`[port.each-kind]`).
pub(crate) fn each_kind(src: &Sources, sema: &Sema, key: TyId) -> Option<DeclRef> {
    match sema.types.kind(key) {
        TyKind::NameKind(d) => match decl_of(src, *d) {
            Decl::Name { kind, .. } if kind.from.is_none() => Some(*d),
            _ => None,
        },
        _ => None,
    }
}

/// A language's ports, in the order its `step` and its state declare them. Read from the checked
/// signatures, so it does not depend on the language's own findings.
pub(crate) fn language_ports(src: &Sources, sema: &Sema, lang: &LanguageInfo) -> Vec<PortDesc> {
    let mut out = Vec::new();
    let Some(Decl::Language { hooks, .. }) = src.files[lang.decl.file.0 as usize]
        .parsed
        .file
        .decls
        .get(lang.decl.index as usize)
    else {
        return out;
    };
    if let Some(h) = lang.hooks.iter().find(|h| h.name == "step")
        && let Some(f) = hooks.get(h.index as usize)
    {
        for (p, ps) in f.params.iter().zip(&h.sig.params).skip(2) {
            if ps.ty == ERROR || is_core_record(src, sema, ps.ty, "Time") || is_core_record(src, sema, ps.ty, "Rng") {
                continue;
            }
            let (shape, item) = match sema.types.kind(ps.ty).clone() {
                TyKind::List { elem, .. } if matches!(sema.types.kind(elem), TyKind::Record(_) | TyKind::Union(_)) => {
                    (PortShape::Event, elem)
                }
                TyKind::Map(k, v, _) if each_kind(src, sema, k).is_some() => {
                    let kind = each_kind(src, sema, k).unwrap_or(lang.root);
                    let inner = sema.types.optional_inner(v).unwrap_or(v);
                    match sema.types.kind(inner).clone() {
                        TyKind::List { elem, .. }
                            if matches!(sema.types.kind(elem), TyKind::Record(_) | TyKind::Union(_)) =>
                        {
                            (PortShape::EachEvent(kind), elem)
                        }
                        _ => (PortShape::EachValue(kind), inner),
                    }
                }
                _ => (PortShape::Value, ps.ty),
            };
            out.push(PortDesc {
                name: p.name.clone(),
                input: !p.inout,
                shape,
                item,
            });
        }
    }
    if let Some(h) = lang.hooks.iter().find(|h| h.name == "init")
        && let TyKind::Record(r) = sema.types.kind(h.sig.ret).clone()
        && let Decl::Record { fields, .. } = decl_of(src, r)
        && let Some(DeclInfo::Record { fields: sigs }) = sema.info(r)
    {
        for f in fields.iter().filter(|f| f.out) {
            if let Some(s) = sigs.iter().find(|s| s.name == f.name) {
                out.push(PortDesc {
                    name: f.name.clone(),
                    input: false,
                    shape: PortShape::Value,
                    item: s.ty,
                });
            }
        }
    }
    out
}

/// The top-level fields of a port's record: a record's, a list's item's, an optional's inner's.
fn record_fields(sema: &Sema, t: TyId) -> Option<Vec<(String, TyId)>> {
    match sema.types.kind(t) {
        TyKind::Record(d) => match sema.info(*d) {
            Some(DeclInfo::Record { fields }) => Some(fields.iter().map(|f| (f.name.clone(), f.ty)).collect()),
            _ => None,
        },
        TyKind::List { elem, .. } | TyKind::Optional(elem) => record_fields(sema, *elem),
        _ => None,
    }
}

/// An input a part's `.in` names: a port, or one case of a union port (`[port.union]`).
struct InEntry {
    name: String,
    port: usize,
    /// The union case this entry is, with its fields.
    case: Option<Vec<(String, TyId)>>,
}

/// The frames and units a part's language can name: the frames its package declares and the
/// frames its files import (`[frame.decl]`, `[frame.unit]`).
pub(crate) fn part_frames(src: &Sources, lang: &LanguageInfo) -> Vec<String> {
    let files = &src.files;
    let pkg = files[lang.decl.file.0 as usize].pkg.clone();
    let mut names: Vec<String> = Vec::new();
    for (fi, f) in files.iter().enumerate() {
        let same = fi == lang.decl.file.0 as usize || (pkg.is_some() && f.pkg == pkg);
        if !same {
            continue;
        }
        let scope = &src.scopes[fi];
        for (n, d) in scope.own.iter() {
            if matches!(decl_of(src, *d), Decl::Frame { .. }) && !names.contains(n) {
                names.push(n.clone());
            }
        }
        for (n, ds) in scope.imports.iter() {
            if ds.iter().any(|d| matches!(decl_of(src, *d), Decl::Frame { .. })) && !names.contains(n) {
                names.push(n.clone());
            }
        }
        // A unit imported qualified (`use units`, no braces) is named by its bare spelling, as one
        // imported by name is: `<part>.frame.<frame>` has no qualifier. A `use` with braces gives
        // only the names it lists, though it gives its qualifier too.
        for (u, target) in f.parsed.file.uses.iter().zip(&f.uses) {
            let Some(q) = target.filter(|_| u.names.is_none()) else {
                continue;
            };
            for (n, d) in src.scopes[q.0 as usize].own.iter() {
                let exported = matches!(decl_of(src, *d), Decl::Frame { head, .. } if head.export);
                if exported && !names.contains(n) {
                    names.push(n.clone());
                }
            }
        }
    }
    names
}

/// The views and panels a part's package declares in its `ui` block (`[ui.view]`, `[ui.panel]`), in the order the
/// block declares them: what `<part>.view.<view>` can name. Read from the syntax, so it does not depend on the order
/// the checker reaches the block in.
pub(crate) fn part_views(src: &Sources, lang: &LanguageInfo) -> Vec<String> {
    let pkg = src.files[lang.decl.file.0 as usize].pkg.clone();
    let mut names: Vec<String> = Vec::new();
    for (fi, f) in src.files.iter().enumerate() {
        let same = fi == lang.decl.file.0 as usize || (pkg.is_some() && f.pkg == pkg);
        if !same {
            continue;
        }
        for d in &f.parsed.file.decls {
            let Decl::Ui { head, entries } = d else { continue };
            let of = crate::modui::language_of(src, FileId(fi as u32), &head.name);
            if of.map(|(l, _)| l) != Some(lang.decl) {
                continue;
            }
            for e in entries {
                if let UiEntry::Fn(f) = e
                    && !names.contains(&f.head.name)
                {
                    names.push(f.head.name.clone());
                }
            }
        }
    }
    names
}

fn inputs(sema: &Sema, ports: &[PortDesc]) -> Vec<InEntry> {
    let mut v = Vec::new();
    for (i, p) in ports.iter().enumerate().filter(|(_, p)| p.input) {
        match (sema.types.kind(p.item), &p.shape) {
            (TyKind::Union(u), PortShape::Event | PortShape::EachEvent(_)) => {
                if let Some(DeclInfo::Union { cases }) = sema.info(*u) {
                    for c in cases {
                        v.push(InEntry {
                            name: c.name.clone(),
                            port: i,
                            case: Some(c.fields.iter().map(|f| (f.name.clone(), f.ty)).collect()),
                        });
                    }
                }
            }
            _ => v.push(InEntry {
                name: p.name.clone(),
                port: i,
                case: None,
            }),
        }
    }
    v
}

impl Cx<'_> {
    pub(crate) fn is_workbench_file(&self, file: FileId) -> bool {
        uses_workbench(self.src, file)
    }

    pub(crate) fn is_workbench_builder(&self, b: DeclRef) -> bool {
        is_workbench_builder(self.src, b)
    }

    /// `<port>[<n>]` of a `step` parameter that is a port per declared name: the host gives every
    /// declared name its entry, so the read never fails (`[port.each-read]`).
    pub(crate) fn each_port_read(&self, object: ExprId) -> bool {
        let ExprKind::Ident(name) = &self.ast()[object].kind else {
            return false;
        };
        let Some(id) = self.find_local(name) else {
            return false;
        };
        let local = &self.locals[id.0 as usize];
        self.sema.current_hook == Some("step")
            && local.kind == LocalKind::Param
            && matches!(self.sema.types.kind(local.ty), TyKind::Map(k, _, _) if each_kind(self.src, self.sema, *k).is_some())
    }

    /// The top-level `let` of a Program that `e` names, when it does: a part (`[wb.part-let]`).
    fn part_let(&mut self, e: ExprId) -> Option<DeclRef> {
        let ExprKind::Ident(name) = self.ast()[e].kind.clone() else {
            return None;
        };
        if self.find_local(&name).is_some() {
            return None;
        }
        let Lookup::One(d) = self.src.scopes[self.file.0 as usize].lookup(&name) else {
            return None;
        };
        if !matches!(decl_of(self.src, d), Decl::Const { .. }) {
            return None;
        }
        crate::decls::resolve_decl(self.src, self.sema, d);
        let Some(DeclInfo::Const { ty }) = self.sema.info(d) else {
            return None;
        };
        let TyKind::Record(b) = self.sema.types.kind(*ty) else {
            return None;
        };
        self.is_root_builder(*b).then_some(d)
    }

    /// Whether `e` is the bare word `page` of a workbench file, which no declaration of the file takes (`[wb.page-controls]`).
    fn is_page_root(&self, e: ExprId) -> bool {
        matches!(&self.ast()[e].kind, ExprKind::Ident(n) if n == "page")
            && self.find_local("page").is_none()
            && matches!(self.src.scopes[self.file.0 as usize].lookup("page"), Lookup::None)
            && uses_workbench(self.src, self.file)
    }

    /// `page.out.<control>`: a Control the page plays. Which part declares it is the composition's to find (S111).
    fn page_handle(&mut self, e: ExprId, root: ExprId, segs: &[(ExprId, String)]) -> Out {
        let span = self.span(e);
        self.record(root, ERROR, Res::HandlePrefix);
        for (n, _) in &segs[..segs.len() - 1] {
            self.record(*n, ERROR, Res::HandlePrefix);
        }
        if !self.in_wb_chain {
            self.err(
                span,
                codes::HANDLE_USE,
                "`page.out.<control>` is read only by the workbench's `.wire`.".to_string(),
                "A page Control is named where a wire takes it, never kept in a function, a `let` or a string.",
            );
        }
        if segs[0].1 != "out" {
            let at = self.span(segs[0].0);
            self.err(
                at,
                codes::HANDLE_MISS,
                format!(
                    "`page.{}` is no handle: the page only plays, so it has `page.out`.",
                    segs[0].1
                ),
                "Write `page.out.<control>`, the Control a person plays.",
            );
            return Out::plain(ERROR);
        }
        let Some((_, control)) = segs.get(1) else {
            self.err(
                span,
                codes::HANDLE_MISS,
                "`page.out` names no Control.".to_string(),
                "Write `page.out.<control>`: a Control some part's `ui` block declares.",
            );
            return Out::plain(ERROR);
        };
        if segs.len() > 2 {
            let at = self.span(segs[2].0);
            self.err(
                at,
                codes::HANDLE_MISS,
                format!("A page Control has no member `{}`.", segs[2].1),
                "A page Control goes whole into `.wire(from:, to:)`.",
            );
            return Out::plain(ERROR);
        }
        let draft = HandleInfo {
            part: DeclRef {
                file: self.file,
                index: 0,
            },
            kind: HandleKind::PageOut,
            port: control.clone(),
            name: None,
            field: None,
        };
        let ty = self.sema.types.intern(TyKind::Handle(Handle::PageOut));
        Out::new(ty, Res::Handle(Box::new(draft)))
    }

    /// `page.out["<part>.<control>"]`: a part's own Control, named by its page name so a wire can feed another part from it
    /// (`[wb.page-controls]`). `None` when `e` is no index of `page.out`.
    pub(crate) fn page_index(
        &mut self,
        e: ExprId,
        object: ExprId,
        index: ExprId,
        default: Option<ExprId>,
    ) -> Option<Out> {
        if default.is_some() {
            return None;
        }
        let ExprKind::Member {
            object: root,
            name,
            optional: false,
        } = self.ast()[object].kind.clone()
        else {
            return None;
        };
        if name != "out" || !self.is_page_root(root) {
            return None;
        }
        let text = match &self.ast()[index].kind {
            ExprKind::String(parts) => match parts.as_slice() {
                [] => Some(String::new()),
                [bench_syntax::ast::StringPart::Text { value, .. }] => Some(value.clone()),
                _ => None,
            },
            _ => None,
        };
        let Some(text) = text else {
            self.expr(index, None);
            let at = self.span(index);
            self.err(
                at,
                codes::HANDLE_MISS,
                "`page.out[...]` names a Control by a plain string.".to_string(),
                "Write `page.out[\"<part>.<control>\"]`: a part's own Control, by its page name.",
            );
            return Some(Out::plain(ERROR));
        };
        self.expr(index, None);
        Some(self.page_handle(e, root, &[(object, "out".to_owned()), (e, text)]))
    }

    /// The root builder of a Program `let`.
    fn program_root(&self, d: DeclRef) -> Option<DeclRef> {
        match self.sema.info(d) {
            Some(DeclInfo::Const { ty }) => match self.sema.types.kind(*ty) {
                TyKind::Record(b) => Some(*b),
                _ => None,
            },
            _ => None,
        }
    }

    /// The `let` whose chain a part is: itself, or the package Program it names (`let <part> =
    /// <package>.<program>`, `[pkg.per-program]`).
    fn program_source(&self, d: DeclRef) -> DeclRef {
        let Decl::Const { value, .. } = decl_of(self.src, d) else {
            return d;
        };
        let ast = &self.src.files[d.file.0 as usize].parsed.ast;
        let ExprKind::Member { object, name, .. } = &ast[*value].kind else {
            return d;
        };
        let ExprKind::Ident(q) = &ast[*object].kind else {
            return d;
        };
        let scope = &self.src.scopes[d.file.0 as usize];
        match scope.qualifiers.get(q).map(Vec::as_slice) {
            Some([f]) => crate::scope::exported(&self.src.files, &self.src.scopes, d.file, *f, name).unwrap_or(d),
            _ => d,
        }
    }

    /// The language whose root builder is `root`, checking its block first when it is not yet.
    fn language_of_root(&mut self, root: DeclRef) -> Option<LanguageInfo> {
        let find = |s: &Sema| s.languages.iter().find(|l| l.root == root).cloned();
        if let Some(l) = find(self.sema) {
            return Some(l);
        }
        for (fi, f) in self.src.files.iter().enumerate() {
            for (di, d) in f.parsed.file.decls.iter().enumerate() {
                if let Decl::Language { head, .. } = d
                    && self.src.scopes[fi].own.get(&head.name).copied() == Some(root)
                {
                    let ld = DeclRef {
                        file: FileId(fi as u32),
                        index: di as u32,
                    };
                    crate::decls::check_decl(self.src, self.sema, ld);
                }
            }
        }
        find(self.sema)
    }

    /// The names a part's Program declares, by kind.
    fn part_names(&mut self, part: DeclRef) -> Vec<(TyId, String)> {
        let src_decl = self.program_source(part);
        crate::decls::check_decl(self.src, self.sema, src_decl);
        self.sema.program_names.get(&src_decl).cloned().unwrap_or_default()
    }

    /// `e` as a handle path (`<part>.in.<port>...`), when it is one: its type, or `None` when `e` is
    /// an ordinary member read.
    pub(crate) fn handle_path(&mut self, e: ExprId) -> Option<Out> {
        // Flatten `<root>.<a>.<b>...`.
        let mut segs: Vec<(ExprId, String)> = Vec::new();
        let mut cur = e;
        let root = loop {
            match self.ast()[cur].kind.clone() {
                ExprKind::Member {
                    object,
                    name,
                    optional: false,
                } => {
                    segs.push((cur, name));
                    cur = object;
                }
                ExprKind::Ident(_) => break cur,
                _ => return None,
            }
        };
        segs.reverse();
        let (_, first) = segs.first()?;
        if !matches!(first.as_str(), "in" | "out" | "frame" | "view") {
            return None;
        }
        if self.is_page_root(root) {
            return Some(self.page_handle(e, root, &segs));
        }
        let part = self.part_let(root)?;
        let root_b = self.program_root(part)?;
        // The root and the prefixes are recorded where they stand.
        self.expr(root, None);
        for (n, _) in &segs[..segs.len() - 1] {
            self.record(*n, ERROR, Res::HandlePrefix);
        }
        let span = self.span(e);
        if !self.in_wb_chain {
            self.err(
                span,
                codes::HANDLE_USE,
                "A handle is read only by the workbench's steps: `.part`, `.wire`, `.rename`, `.set`, `.edge` and `.show`."
                    .to_string(),
                "A port, field or frame is named where a step takes it, never kept in a function, a `let` or a string.",
            );
        }
        let mut draft = HandleInfo {
            part,
            kind: HandleKind::Part,
            port: String::new(),
            name: None,
            field: None,
        };
        let ty = self.resolve_handle(part, root_b, &segs, span, &mut draft);
        let res = if ty == ERROR {
            Res::None
        } else {
            Res::Handle(Box::new(draft))
        };
        Some(Out::new(ty, res))
    }

    fn miss(&mut self, span: Span, what: String, name: &str, names: &[String]) -> TyId {
        let tip = if names.is_empty() {
            "The part's language has none: its package declares them (`[frame.decl]`, `[port.params]`).".to_string()
        } else {
            nearest_tip(name, names)
        };
        self.err(span, codes::HANDLE_MISS, what, &tip);
        ERROR
    }

    fn resolve_handle(
        &mut self,
        part: DeclRef,
        root_b: DeclRef,
        segs: &[(ExprId, String)],
        span: Span,
        draft: &mut HandleInfo,
    ) -> TyId {
        let part_name = decl_of(self.src, part).head().name.clone();
        if self.is_workbench_builder(root_b) {
            self.err(
                span,
                codes::HANDLE_MISS,
                format!("`{part_name}` is a workbench: it has no ports, fields or frames."),
                "A handle is made from a part, a Program of another package (`[wb.part]`).",
            );
            return ERROR;
        }
        let Some(lang) = self.language_of_root(root_b) else {
            return ERROR;
        };
        let dir = segs[0].1.as_str();
        let seg_span = |c: &Self, i: usize| c.span(segs[i].0);
        if dir == "frame" {
            let frames = part_frames(self.src, &lang);
            let Some((_, f)) = segs.get(1) else {
                return self.miss(span, format!("`{part_name}.frame` names no frame."), "", &frames);
            };
            if !frames.contains(f) {
                let at = seg_span(self, 1);
                return self.miss(at, format!("`{part_name}` has no frame `{f}`."), f, &frames);
            }
            if segs.len() > 2 {
                let at = seg_span(self, 2);
                self.err(
                    at,
                    codes::HANDLE_MISS,
                    format!("A frame has no member `{}`.", segs[2].1),
                    "A frame handle goes whole into `.edge(from:, to:)`.",
                );
                return ERROR;
            }
            draft.kind = HandleKind::Frame;
            draft.port = f.clone();
            return self.sema.types.intern(TyKind::Handle(Handle::Frame));
        }
        if dir == "view" {
            let views = part_views(self.src, &lang);
            let Some((_, v)) = segs.get(1) else {
                let what = format!("`{part_name}.view` names no view.");
                return self.miss(span, what, "", &views);
            };
            if !views.contains(v) {
                let at = seg_span(self, 1);
                let what = if views.is_empty() {
                    format!("`{part_name}` has no view: its package declares no `ui` block.")
                } else {
                    format!("`{part_name}` has no view `{v}`.")
                };
                return self.miss(at, what, v, &views);
            }
            if segs.len() > 2 {
                let at = seg_span(self, 2);
                self.err(
                    at,
                    codes::HANDLE_MISS,
                    format!("A view has no member `{}`.", segs[2].1),
                    "A view handle goes whole into `.show(...)`.",
                );
                return ERROR;
            }
            draft.kind = HandleKind::View;
            draft.port = v.clone();
            return self.sema.types.intern(TyKind::Handle(Handle::PartView));
        }
        let input = dir == "in";
        let ports = language_ports(self.src, self.sema, &lang);
        let entries: Vec<InEntry> = if input {
            inputs(self.sema, &ports)
        } else {
            ports
                .iter()
                .enumerate()
                .filter(|(_, p)| !p.input)
                .map(|(i, p)| InEntry {
                    name: p.name.clone(),
                    port: i,
                    case: None,
                })
                .collect()
        };
        let names: Vec<String> = entries.iter().map(|e| e.name.clone()).collect();
        let Some((_, port_name)) = segs.get(1) else {
            return self.miss(span, format!("`{part_name}.{dir}` names no port."), "", &names);
        };
        let Some(entry) = entries.iter().find(|e| &e.name == port_name) else {
            let at = seg_span(self, 1);
            let what = format!(
                "`{part_name}` has no {} `{port_name}`.",
                if input { "input" } else { "output" }
            );
            return self.miss(at, what, port_name, &names);
        };
        let port = &ports[entry.port];
        let handle = if input { Handle::In } else { Handle::Out };
        draft.kind = if input { HandleKind::In } else { HandleKind::Out };
        draft.port = port_name.clone();
        let mut at = 2;
        let each = matches!(port.shape, PortShape::EachValue(_) | PortShape::EachEvent(_));
        if each {
            let kind = match port.shape {
                PortShape::EachValue(k) | PortShape::EachEvent(k) => k,
                _ => return ERROR,
            };
            let declared: Vec<String> = self
                .part_names(part)
                .into_iter()
                .filter(|(k, _)| matches!(self.sema.types.kind(*k), TyKind::NameKind(d) if *d == kind))
                .map(|(_, n)| n)
                .collect();
            let Some((_, name)) = segs.get(2) else {
                let at = seg_span(self, 1);
                self.err(
                    at,
                    codes::HANDLE_MISS,
                    format!("`{port_name}` is an input per declared name: write `{part_name}.in.{port_name}.<name>`."),
                    &nearest_tip("", &declared),
                );
                return ERROR;
            };
            if !declared.contains(name) {
                let sp = seg_span(self, 2);
                let what = format!("`{part_name}` declares no name `{name}` for `{port_name}`.");
                return self.miss(sp, what, name, &declared);
            }
            draft.name = Some(name.clone());
            at = 3;
        }
        if segs.len() == at {
            return self.sema.types.intern(TyKind::Handle(handle));
        }
        // A top-level field of the port's record (`[wb.handles]`).
        let fields = match &entry.case {
            Some(f) => Some(f.clone()),
            None => record_fields(self.sema, port.item),
        };
        let (_, field) = &segs[at];
        let sp = seg_span(self, at);
        let Some(fields) = fields else {
            self.err(
                sp,
                codes::HANDLE_MISS,
                format!("`{port_name}` carries no record, so it has no field `{field}`."),
                "A field handle names a top-level field of an Event's record, a record value or a list's item.",
            );
            return ERROR;
        };
        let names: Vec<String> = fields.iter().map(|(n, _)| n.clone()).collect();
        let Some((_, t)) = fields.iter().find(|(n, _)| n == field) else {
            return self.miss(sp, format!("`{port_name}` has no field `{field}`."), field, &names);
        };
        if segs.len() > at + 1 {
            let sp = seg_span(self, at + 1);
            self.err(
                sp,
                codes::HANDLE_MISS,
                format!("A field handle has no member `{}`.", segs[at + 1].1),
                "A field names a top-level field: nest by renaming the field, not by a path.",
            );
            return ERROR;
        }
        let t = self.sema.types.decay(*t);
        draft.kind = HandleKind::Field { input };
        draft.field = Some(field.clone());
        self.sema.types.intern(TyKind::Handle(Handle::Field(Some(t))))
    }

    /// A part, a bare handle or a slider written where a handle or a union holding one goes
    /// (`[wb.part]`, `[wb.bare-handles]`). `None` when `to` is none of those, so the ordinary mismatch
    /// stands.
    pub(crate) fn coerce_handle(&mut self, e: ExprId, from: TyId, to: TyId) -> Option<bool> {
        let part_ty = self.sema.types.intern(TyKind::Handle(Handle::Part));
        let part = self.part_let(e);
        // What `e` is as a handle: a part let is a `Part`.
        let eff = if part.is_some() { part_ty } else { from };
        let into = |this: &mut Self, target: TyId| -> bool {
            if let Some(d) = part
                && target == part_ty
            {
                this.record(
                    e,
                    part_ty,
                    Res::Handle(Box::new(HandleInfo {
                        part: d,
                        kind: HandleKind::Part,
                        port: String::new(),
                        name: None,
                        field: None,
                    })),
                );
            }
            true
        };
        if let TyKind::Handle(Handle::Part) = self.kind(to) {
            let Some(d) = part else {
                if matches!(self.kind(from), TyKind::Record(b) if self.is_root_builder(*b)) {
                    let span = self.span(e);
                    self.err(
                        span,
                        codes::HANDLE_TYPE,
                        "A part is a top-level `let` of a Program.".to_string(),
                        "Write the `let` that holds the Program, `let <part> = <B>()...`, and hand that to `.part(...)`.",
                    );
                    return Some(false);
                }
                return None;
            };
            if let Some(b) = self.program_root(d)
                && self.is_workbench_builder(b)
            {
                let span = self.span(e);
                self.err(
                    span,
                    codes::PART_IS_WORKBENCH,
                    "A workbench is no part.".to_string(),
                    "A part is a Program of another package; a workbench is what holds parts.",
                );
                return Some(false);
            }
            if !self.sema.parted.contains(&d) {
                self.sema.parted.push(d);
            }
            return Some(into(self, part_ty));
        }
        // A bare handle or slider in a union's place picks its case (`[wb.bare-handles]`): no other
        // value does, or an ordinary file's plain value would turn into a case unasked.
        let is_slider = is_core_record(self.src, self.sema, eff, "ParamF64")
            || is_core_record(self.src, self.sema, eff, "ParamInt");
        if !(is_slider || matches!(self.kind(eff), TyKind::Handle(_))) {
            return None;
        }
        let TyKind::Union(u) = self.kind(to).clone() else {
            return None;
        };
        let Some(DeclInfo::Union { cases }) = self.sema.info(u).cloned() else {
            return None;
        };
        let hits: Vec<usize> = cases
            .iter()
            .enumerate()
            .filter(|(_, c)| matches!(c.fields.as_slice(), [f] if self.assignable(eff, f.ty)))
            .map(|(i, _)| i)
            .collect();
        let [case] = hits.as_slice() else { return None };
        let field_ty = cases[*case].fields[0].ty;
        if let Some(d) = part {
            if let Some(b) = self.program_root(d)
                && self.is_workbench_builder(b)
            {
                return None;
            }
            if !self.sema.parted.contains(&d) {
                self.sema.parted.push(d);
            }
        }
        let inner = if part.is_some() {
            into(self, field_ty);
            self.info(e).map(|i| i.res.clone()).unwrap_or(Res::None)
        } else {
            self.info(e).map(|i| i.res.clone()).unwrap_or(Res::None)
        };
        self.record(
            e,
            to,
            Res::HandleCase {
                case: *case as u32,
                union: u,
                inner: Box::new(inner),
            },
        );
        Some(true)
    }
}

/// B020: every part `let` of a workbench file is handed to some `.part` (`[wb.every-part]`).
pub(crate) fn check_every_part(src: &Sources, sema: &mut Sema) {
    for (fi, f) in src.files.iter().enumerate() {
        let file = FileId(fi as u32);
        if file == sema.core_file || src.is_broken(file) || !uses_workbench(src, file) {
            continue;
        }
        for (di, d) in f.parsed.file.decls.iter().enumerate() {
            let refused = match d {
                Decl::Language { .. } => Some("language"),
                Decl::Builder { .. } => Some("builder"),
                Decl::Name { .. } => Some("name"),
                Decl::Frame { .. } => Some("frame"),
                Decl::File { .. } => Some("file"),
                _ if d.head().export => Some("export"),
                _ => None,
            };
            if let Some(word) = refused {
                sema.err(
                    file,
                    codes::WB_FILE,
                    d.head().span,
                    format!("A workbench file holds no `{word}`: it is no package."),
                    "A workbench file has parts, sliders, functions and records its chains use, and the workbenches (`pub let`); a `language`, `builder`, `name`, `frame`, `file` or `export` belongs in a package (`[wb.several]`).",
                );
            }
            let Decl::Const { head, .. } = d else { continue };
            let r = DeclRef { file, index: di as u32 };
            let Some(DeclInfo::Const { ty }) = sema.info(r) else {
                continue;
            };
            let TyKind::Record(b) = sema.types.kind(*ty) else {
                continue;
            };
            let b = *b;
            if sema.roots.contains(&b) && !is_workbench_builder(src, b) && !sema.parted.contains(&r) {
                sema.err(
                    file,
                    codes::PART_UNUSED,
                    head.span,
                    format!("`{}` is a Program no workbench takes as a part.", head.name),
                    "Hand it to a workbench, `.part(<part>)`, or remove it: nothing would run it (`[wb.every-part]`).",
                );
            }
        }
    }
}
