//! Key paths (VIEWS.md `[path.*]`): an expression written in a place typed `Path<T>` is a path, not
//! a read. It starts at a builder value, goes down by fields and indexes (the shapes `site(<path>)`
//! takes, `[settle.site-paths]`) and may end in a param's `.value`.

use crate::checked::*;
use crate::codes;
use crate::cx::Cx;
use crate::sema::decl_of;
use crate::ty::*;
use bench_syntax::ast::*;

impl Cx<'_> {
    /// `e` written where a `Path<T>` goes (`[path.target]`). `None` when `to` is no path type, or
    /// `from` already is a path, so the ordinary rules judge it. Otherwise it is read as a path
    /// (`Res::Path`, typed `Path<T>` with `T` the read's, its range included) or refused
    /// (`[path.roots]`).
    pub(crate) fn coerce_path(&mut self, e: ExprId, from: TyId, to: TyId) -> Option<bool> {
        if !matches!(self.kind(to), TyKind::Path(_)) || matches!(self.kind(from), TyKind::Path(_)) {
            return None;
        }
        let Some(read) = self.path_read(e) else {
            let span = self.span(e);
            self.err(
                span,
                codes::PATH_PLACE,
                "A path place takes a key path, not a computed value.".to_string(),
                "Write the place as it is read from the Program: `p.<field>`, `p.<list>[<i>].<field>`, `p.<map>[<name>].<field>` or `p.<param>.value`.",
            );
            return Some(false);
        };
        let have = self.sema.types.intern(TyKind::Path(read));
        if !self.assignable(have, to) {
            let span = self.span(e);
            // only a Grip and its kin take a `Path<f64>`: say what an `int` can do instead
            let wants_f64 = matches!(self.kind(to), TyKind::Path(t) if *t == F64);
            if wants_f64 && matches!(self.kind(self.sema.types.decay(read)), TyKind::Int(_)) {
                let (to, have) = (self.show(to), self.show(have));
                self.err(
                    span,
                    codes::MISMATCH,
                    format!("Expected `{to}`, found `{have}`."),
                    "A drag moves an `f64`: make the target an `f64` (`step: 1.0` keeps it whole), or let a `.number` Control write it, which takes an `int`.",
                );
                return Some(false);
            }
            self.mismatch(span, to, have);
            return Some(false);
        }
        self.mark_path(e, have);
        Some(true)
    }

    /// `e` is a path of type `have`. Parentheses around a path are still the path: each level has
    /// the type, the innermost holds the resolution that tells the interpreter to make an address.
    pub(crate) fn mark_path(&mut self, e: ExprId, have: TyId) {
        let mut cur = e;
        self.record(cur, have, Res::Path);
        while let ExprKind::Paren(inner) = &self.ast()[cur].kind {
            cur = *inner;
            self.record(cur, have, Res::Path);
        }
    }

    /// `e` written where a generic `Path<T>` goes: the path's own type, `Path<read>`, or `None`
    /// (with the refusal made) when `e` is no path (`[path.roots]`).
    pub(crate) fn generic_path(&mut self, e: ExprId) -> Option<TyId> {
        let Some(read) = self.path_read(e) else {
            let span = self.span(e);
            self.err(
                span,
                codes::PATH_PLACE,
                "A path place takes a key path, not a computed value.".to_string(),
                "Write the place as it is read from the Program: `p.<field>`, `p.<list>[<i>].<field>`, `p.<map>[<name>].<field>` or `p.<param>.value`.",
            );
            return None;
        };
        let have = self.sema.types.intern(TyKind::Path(read));
        self.mark_path(e, have);
        Some(have)
    }

    /// The type the path `e` reads as, when `e` is a path (`[path.roots]`, `[path.param]`).
    fn path_read(&self, e: ExprId) -> Option<TyId> {
        let ast = self.ast();
        let mut cur = e;
        while let ExprKind::Paren(inner) = &ast[cur].kind {
            cur = *inner;
        }
        let info = self.info(cur)?;
        // A param as a whole is no target: its `.value` is.
        if self.is_param_record(info.ty) {
            return None;
        }
        // A map's lookup reads `T?` (the key may be absent); the place it names holds `T`.
        let mut read = self.range_of_expr(cur).unwrap_or(info.ty);
        if let ExprKind::Index { object, .. } = &ast[cur].kind
            && matches!(self.info(*object).map(|i| self.kind(i.ty)), Some(TyKind::Map(..)))
            && let Some(inner) = self.sema.types.optional_inner(read)
        {
            read = inner;
        }
        // A param is a target through its `.value`, and only there.
        let mut param = None;
        let mut walk = cur;
        if let ExprKind::Member {
            object,
            name,
            optional: false,
        } = &ast[cur].kind
            && name == "value"
            && let Some(o) = self.info(*object)
            && self.is_param_record(o.ty)
        {
            param = Some(*object);
            walk = *object;
        }
        let mut links = 0;
        loop {
            match &ast[walk].kind {
                ExprKind::Paren(inner) => walk = *inner,
                ExprKind::Member {
                    object,
                    optional: false,
                    ..
                } => {
                    if !self.link_object(*object, param, false) {
                        return None;
                    }
                    links += 1;
                    walk = *object;
                }
                ExprKind::Index {
                    object, default: None, ..
                } => {
                    if !self.link_object(*object, param, true) {
                        return None;
                    }
                    links += 1;
                    walk = *object;
                }
                ExprKind::Ident(_) => {
                    let (Res::Local(_), t) = self.info(walk).map(|i| (i.res.clone(), i.ty))? else {
                        return None;
                    };
                    let builder = matches!(self.kind(t), TyKind::Record(d) if matches!(decl_of(self.src, *d), Decl::Builder { .. }));
                    return (builder && links > 0).then_some(read);
                }
                _ => return None,
            }
        }
    }

    /// Whether a path may go down through `object`: a builder or a record item for a field, a list
    /// or a map for an index. A union item, a tuple, a lambda and a kit record stop it
    /// (`[settle.site-paths]`); the param a `.value` ends on is let through.
    fn link_object(&self, object: ExprId, param: Option<ExprId>, index: bool) -> bool {
        let mut o = object;
        while let ExprKind::Paren(inner) = &self.ast()[o].kind {
            o = *inner;
        }
        let Some(t) = self.info(o).map(|i| i.ty) else {
            return false;
        };
        if param == Some(o) {
            return !index;
        }
        match self.kind(t) {
            TyKind::List { .. } | TyKind::Map(..) => index,
            TyKind::Record(d) => !index && d.file != self.sema.core_file,
            _ => false,
        }
    }

    fn is_param_record(&self, t: TyId) -> bool {
        matches!(self.kind(t), TyKind::Record(d)
            if d.file == self.sema.core_file
                && matches!(decl_of(self.src, *d).head().name.as_str(), "ParamF64" | "ParamInt"))
    }
}

/// Whether `t` holds a `Path` anywhere: in a list, an optional, a map, a tuple, or a record's or
/// union case's field the program declares.
fn holds_path(src: &crate::source::Sources, sema: &mut crate::sema::Sema, t: TyId, seen: &mut Vec<DeclRef>) -> bool {
    match sema.types.kind(t).clone() {
        TyKind::Path(_) => true,
        TyKind::List { elem, .. } | TyKind::Set(elem) | TyKind::Optional(elem) => holds_path(src, sema, elem, seen),
        TyKind::Map(k, v, _) => holds_path(src, sema, k, seen) || holds_path(src, sema, v, seen),
        TyKind::Tuple(items) => items.iter().any(|i| holds_path(src, sema, *i, seen)),
        TyKind::Record(d) | TyKind::Union(d) if d.file != sema.core_file && !seen.contains(&d) => {
            seen.push(d);
            crate::decls::resolve_decl(src, sema, d);
            let fields: Vec<TyId> = match sema.info(d) {
                Some(DeclInfo::Record { fields }) => fields.iter().map(|f| f.ty).collect(),
                Some(DeclInfo::Union { cases }) => cases.iter().flat_map(|c| c.fields.iter().map(|f| f.ty)).collect(),
                _ => Vec::new(),
            };
            fields.into_iter().any(|f| holds_path(src, sema, f, seen))
        }
        _ => false,
    }
}

/// `[path.value]`: a path names a place in one built Program, so it is a value of one render. A
/// top-level `let` or a Program's state (`init`'s record) may not hold one.
pub(crate) fn check_path_kept(src: &crate::source::Sources, sema: &mut crate::sema::Sema) {
    let mut kept: Vec<(FileId, wb_base::Span, &'static str)> = Vec::new();
    for fi in 0..src.files.len() {
        let file = FileId(fi as u32);
        if file == sema.core_file || src.is_broken(file) {
            continue;
        }
        for di in 0..src.files[fi].parsed.file.decls.len() {
            let d = DeclRef { file, index: di as u32 };
            if let (Decl::Const { head, .. }, Some(DeclInfo::Const { ty })) = (decl_of(src, d), sema.info(d).cloned())
                && holds_path(src, sema, ty, &mut Vec::new())
            {
                kept.push((file, head.span, "a top-level `let`"));
            }
        }
    }
    for l in sema.languages.clone() {
        let Some(init) = l.hooks.iter().find(|h| h.name == "init") else {
            continue;
        };
        if holds_path(src, sema, init.sig.ret, &mut Vec::new()) {
            kept.push((l.decl.file, decl_of(src, l.decl).head().span, "a Program's state"));
        }
    }
    for (file, span, place) in kept {
        sema.err(
            file,
            codes::PATH_KEPT,
            span,
            format!("A `Path<T>` cannot be kept in {place}: it names a place in one built Program."),
            "Hold the path only while a view renders: build it where it is used, from `p`.",
        );
    }
}
