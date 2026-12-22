//! `<a>.<name>`, `<a>?.<name>`, `<a>[<i>]` and qualified names: `[settle.properties]`,
//! `[rec.record]`, `[rec.enum]`, `[map.read-write]`, `[decide.optional-chain]`.

use crate::checked::*;
use crate::codes;
use crate::cx::Cx;
use crate::expr::Out;
use crate::scope::{Lookup, exported};
use crate::sema::decl_of;
use crate::ty::*;
use bench_syntax::ast::*;
use wb_base::Span;

/// What an expression that is not a value names.
pub(crate) enum Named {
    /// A file or package qualifier.
    Qualifier(FileId),
    /// A record, enum or union type (an alias already resolved).
    Type(TyId),
}

impl Cx<'_> {
    /// Whether `e` is a qualifier or a type name rather than a value. Records it when it is.
    pub(crate) fn named(&mut self, e: ExprId) -> Option<Named> {
        let ast = self.ast();
        let span = ast[e].span;
        match &ast[e].kind {
            ExprKind::Ident(name) => {
                if self.find_local(name).is_some() {
                    return None;
                }
                match self.src.scopes[self.file.0 as usize].lookup(name) {
                    Lookup::One(d) => {
                        if crate::scope::is_type_decl(decl_of(self.src, d)) {
                            let t = crate::typeres::decl_type(self.src, self.sema, d, self.file, name, span);
                            return self.named_type(e, t);
                        }
                        return None;
                    }
                    Lookup::Clash => return None,
                    Lookup::None => {}
                }
                if name == "core" {
                    let f = self.sema.core_file;
                    self.record(e, ERROR, Res::Qualifier(f));
                    return Some(Named::Qualifier(f));
                }
                if let Some(fs) = self.src.scopes[self.file.0 as usize].qualifiers.get(name).cloned() {
                    if fs.len() > 1 {
                        self.err(
                            span,
                            codes::CLASH,
                            format!("`{name}` names more than one imported file."),
                            "Rename one with `as`... or import fewer files under one name.",
                        );
                    }
                    self.record(e, ERROR, Res::Qualifier(fs[0]));
                    return Some(Named::Qualifier(fs[0]));
                }
                None
            }
            ExprKind::Member {
                object,
                name,
                optional: false,
            } => {
                let Some(Named::Qualifier(f)) = self.named_peek(*object) else {
                    return None;
                };
                if f == self.sema.core_file {
                    return None;
                }
                let d = exported(&self.src.files, &self.src.scopes, self.file, f, name)?;
                if crate::scope::is_type_decl(decl_of(self.src, d)) {
                    // Record the qualifier too.
                    self.named(*object);
                    let t = crate::typeres::decl_type(self.src, self.sema, d, self.file, name, span);
                    return self.named_type(e, t);
                }
                None
            }
            _ => None,
        }
    }

    /// Like `named` but for a qualifier only, and without recording.
    pub(crate) fn named_peek(&mut self, e: ExprId) -> Option<Named> {
        let ExprKind::Ident(name) = &self.ast()[e].kind else {
            return None;
        };
        if self.find_local(name).is_some() {
            return None;
        }
        if !matches!(self.src.scopes[self.file.0 as usize].lookup(name), Lookup::None) {
            return None;
        }
        if name == "core" {
            return Some(Named::Qualifier(self.sema.core_file));
        }
        let fs = self.src.scopes[self.file.0 as usize].qualifiers.get(name)?;
        Some(Named::Qualifier(fs[0]))
    }

    fn named_type(&mut self, e: ExprId, t: TyId) -> Option<Named> {
        if t == ERROR {
            self.record(e, ERROR, Res::Ctor);
            return Some(Named::Type(ERROR));
        }
        self.record(e, t, Res::Ctor);
        Some(Named::Type(t))
    }

    pub(crate) fn member(&mut self, e: ExprId, object: ExprId, name: &str, optional: bool, span: Span) -> Out {
        if !optional && let Some(o) = self.handle_path(e) {
            return o;
        }
        match self.named(object) {
            Some(Named::Type(t)) => return self.type_member(t, name, span),
            Some(Named::Qualifier(f)) => return self.qualified_value(f, name, span),
            None => {}
        }
        let _ = e;
        let ot = self.expr(object, None);
        let chain_in = self.info(object).is_some_and(|i| i.short);
        let (base, short) = match self.optional_base(object, ot, optional, chain_in, span) {
            Some(x) => x,
            None => return Out::plain(ERROR),
        };
        if base == ERROR {
            return Out::plain(ERROR);
        }
        let Some((ty, res)) = self.value_member(base, name, span) else {
            return Out::plain(ERROR);
        };
        self.wrap_chain(ty, res, short, span)
    }

    /// The type a member is read from. `?.` and a link after one open the optional without a
    /// test (the chain short-circuits); a plain `.` opens only what a test can open.
    pub(crate) fn optional_base(
        &mut self,
        object: ExprId,
        ot: TyId,
        optional: bool,
        chain_in: bool,
        span: Span,
    ) -> Option<(TyId, bool)> {
        if ot == ERROR || ot == NEVER {
            return Some((ERROR, false));
        }
        if optional || chain_in {
            return match self.sema.types.optional_inner(ot) {
                Some(i) => Some((i, true)),
                None if optional => {
                    let shown = self.show(ot);
                    self.err(
                        span,
                        codes::NOT_OPTIONAL,
                        format!("`?.` needs an optional, found `{shown}`."),
                        "A value that is never `none` takes a plain `.`.",
                    );
                    None
                }
                None => Some((ot, true)),
            };
        }
        if self.sema.types.optional_inner(ot).is_some() {
            let opened = self.open(object, ot);
            if opened == ot {
                let shown = self.show(ot);
                let is_list_element = matches!(self.ast()[object].kind, ExprKind::Index { .. })
                    && matches!(
                        self.info(object).map(|i| &i.res),
                        Some(Res::Index(IndexKind::List | IndexKind::Bytes))
                    );
                let tip = if is_list_element {
                    "A list element is no place a test can open: put the element in a `let` first (`let item = <xs>[<i>]`), then test and use `item`."
                } else {
                    "Test it first (`if <x> != none { ... }`), put the call in a `let` and test that, or chain with `?.`."
                };
                self.err(
                    span,
                    codes::MISMATCH,
                    format!("`{shown}` may be `none`, so it has no members until it is opened."),
                    tip,
                );
                return None;
            }
            return Some((opened, false));
        }
        Some((ot, false))
    }

    /// Wraps a chain link's result: `R?` for a short-circuiting link, refusing an `R` that is
    /// already optional.
    pub(crate) fn wrap_chain(&mut self, ty: TyId, res: Res, short: bool, span: Span) -> Out {
        if !short || ty == ERROR {
            return Out::new(ty, res);
        }
        match self.sema.types.optional(ty) {
            Some(o) => Out {
                ty: o,
                res,
                short: true,
            },
            None => {
                let shown = self.show(ty);
                self.err(
                    span,
                    codes::NESTED_OPTIONAL,
                    format!("`?.` here would give `{shown}?`, an optional of an optional."),
                    "Read the member from a plain value, or give a fallback with `??` first.",
                );
                Out::plain(ERROR)
            }
        }
    }

    fn type_member(&mut self, t: TyId, name: &str, span: Span) -> Out {
        match self.kind(t).clone() {
            TyKind::Enum(d) => {
                let Some(DeclInfo::Enum { members }) = self.sema.info(d) else {
                    return Out::plain(ERROR);
                };
                match members.iter().position(|m| m == name) {
                    Some(i) => Out::new(
                        t,
                        Res::EnumMember {
                            decl: d,
                            index: i as u32,
                        },
                    ),
                    None => {
                        let shown = self.show(t);
                        self.err(span, codes::NO_MEMBER, format!("`{shown}` has no member `{name}`."), "");
                        Out::plain(ERROR)
                    }
                }
            }
            TyKind::Union(d) => {
                let Some(DeclInfo::Union { cases }) = self.sema.info(d) else {
                    return Out::plain(ERROR);
                };
                match cases.iter().position(|c| c.name == name) {
                    Some(i) if cases[i].fields.is_empty() => Out::new(
                        t,
                        Res::Make(Make {
                            kind: MakeKind::Case(d, i as u32),
                            fields: Vec::new(),
                        }),
                    ),
                    Some(_) => {
                        self.err(
                            span,
                            codes::LABEL,
                            format!("The case `{name}` carries fields: write `{name}(<field>: <value>, ...)`."),
                            "",
                        );
                        Out::plain(ERROR)
                    }
                    None => {
                        let shown = self.show(t);
                        self.err(span, codes::NO_MEMBER, format!("`{shown}` has no case `{name}`."), "");
                        Out::plain(ERROR)
                    }
                }
            }
            TyKind::Error => Out::plain(ERROR),
            TyKind::NameKind(d) if self.is_data_kind(d) => self.data_name(d, name, t, span),
            _ => {
                let shown = self.show(t);
                self.err(
                    span,
                    codes::NO_MEMBER,
                    format!("`{shown}.{name}`: a record type has no members of its own."),
                    &format!("Make one with `{shown}(<field>: <value>, ...)`."),
                );
                Out::plain(ERROR)
            }
        }
    }

    fn qualified_value(&mut self, f: FileId, name: &str, span: Span) -> Out {
        if f == self.sema.core_file {
            if let Some(&d) = self.sema.core.consts.get(name) {
                let ty = self.const_ty(d);
                return Out::new(ty, Res::Const(d));
            }
            if let Some(c) = self.sema.core.fns.get(name).cloned() {
                self.err(
                    span,
                    codes::FN_VALUE,
                    format!("`core.{name}` is overloaded: call it, as in `core.{name}(...)`."),
                    "",
                );
                let _ = c;
                return Out::plain(ERROR);
            }
            self.err(span, codes::UNKNOWN_NAME, format!("The core has no `{name}`."), "");
            return Out::plain(ERROR);
        }
        match exported(&self.src.files, &self.src.scopes, self.file, f, name) {
            Some(d) => self.decl_value(d, name, span, None),
            None => {
                let (msg, tip) = self.unexported(f, name);
                self.err(span, codes::UNKNOWN_NAME, msg, &tip);
                Out::plain(ERROR)
            }
        }
    }

    /// A field, tuple item, vector component or property of a value of type `base`.
    pub(crate) fn value_member(&mut self, base: TyId, name: &str, span: Span) -> Option<(TyId, Res)> {
        match self.kind(base).clone() {
            TyKind::RecordOf(..) => {
                if let Some((_, fields)) = self.record_fields(base)
                    && let Some(i) = fields.iter().position(|f| f.name == name)
                {
                    return Some((fields[i].ty, Res::Field(i as u32)));
                }
            }
            // its fields were never read, and its file's own findings are the ones to fix
            TyKind::Record(d) if self.src.is_broken(d.file) => return None,
            TyKind::Record(d) => {
                let kit = decl_of(self.src, d).head().name.clone();
                if crate::ctor::opaque_kit(self.sema.is_core(d), &kit).is_some()
                    && !(name == "value" && kit.starts_with("Param"))
                {
                    let shown = self.show(base);
                    self.err(
                        span,
                        codes::KIT_OPAQUE,
                        format!("`{shown}` is opaque: it has no member `{name}`."),
                        "Compare it with `==`, or pass it on.",
                    );
                    return None;
                }
                if let Some((_, fields)) = self.record_fields(base)
                    && let Some(i) = fields.iter().position(|f| f.name == name)
                {
                    return Some((fields[i].ty, Res::Field(i as u32)));
                }
                if name == "name" && matches!(decl_of(self.src, d), Decl::Builder { .. }) {
                    return Some((STRING, Res::Property(Prop::Name)));
                }
            }
            TyKind::Tuple(items) => {
                if let Ok(i) = name.parse::<usize>() {
                    if i < items.len() {
                        return Some((items[i], Res::TupleItem(i as u32)));
                    }
                    let shown = self.show(base);
                    self.err(span, codes::NO_MEMBER, format!("`{shown}` has no item {i}."), "");
                    return None;
                }
            }
            TyKind::Vec(n) => {
                let idx = match name {
                    "x" => Some(0u8),
                    "y" => Some(1),
                    "z" => Some(2),
                    "w" => Some(3),
                    _ => None,
                };
                if let Some(i) = idx
                    && i < n
                {
                    return Some((F64, Res::VecComponent(i)));
                }
            }
            TyKind::VecF(n) => {
                let idx = match name {
                    "x" => Some(0u8),
                    "y" => Some(1),
                    "z" => Some(2),
                    "w" => Some(3),
                    _ => None,
                };
                if let Some(i) = idx
                    && i < n
                {
                    return Some((F32, Res::VecComponent(i)));
                }
            }
            TyKind::NameKind(d) if name == "entry" => {
                crate::decls::resolve_decl(self.src, self.sema, d);
                if let Some(&t) = self.sema.data_entry.get(&d) {
                    return Some((t, Res::NameEntry));
                }
                let shown = self.show(base);
                self.err(
                    span,
                    codes::NO_MEMBER,
                    format!("`{shown}` has no `entry`: only a name read from a data file has one."),
                    "Declare the kind from a file: `name <Name> from <file>.<path>`.",
                );
                return None;
            }
            TyKind::Param(_) => {
                self.err(span, codes::OPAQUE, format!("A type parameter has no member `{name}`."), "Inside a generic function a value can only be moved and compared; take a function parameter for more.");
                return None;
            }
            TyKind::Error | TyKind::Never => return None,
            _ => {}
        }
        if let Some((ty, p)) = self.property(base, name, span) {
            return Some((ty, Res::Property(p)));
        }
        if name == "length" && matches!(self.kind(base), TyKind::String) {
            self.err(
                span,
                codes::STRING_LENGTH,
                "A string has no `length`: say which unit you mean.".to_string(),
                "Use `<s>.chars.count` for code points or `<s>.units.count` for UTF-16 units.",
            );
            return None;
        }
        let shown = self.show(base);
        if self.core_call_needs_nothing_more(base, name) {
            let edit = wb_base::Edit {
                range: Span::new(span.end, span.end),
                text: "()".to_string(),
            };
            self.err_edits(
                span,
                codes::NO_MEMBER,
                format!("`{shown}` has no member `{name}`, but a function `{name}` takes it."),
                "Call it: write `()` after the name.",
                vec![edit],
                wb_base::Applicability::Suggested,
            );
        } else {
            self.err(span, codes::NO_MEMBER, format!("`{shown}` has no member `{name}`."), "");
        }
        None
    }

    /// Whether a core function `name` takes a `base` and nothing else, so `<x>.<name>()` is the
    /// call a bare `<x>.<name>` was meant to be.
    fn core_call_needs_nothing_more(&mut self, base: TyId, name: &str) -> bool {
        let Some(cands) = self.sema.core.fns.get(name).cloned() else {
            return false;
        };
        cands.into_iter().any(|d| {
            self.core_first_fits(d, base)
                && matches!(self.sema.info(d), Some(DeclInfo::Fn(sig)) if crate::sigcall::required_args(sig) <= 1)
        })
    }

    /// `[settle.properties]`. `None` when `name` is not a property of the type; a refused
    /// result (`first` of `[T?]`) comes back as an `Error` property.
    fn property(&mut self, base: TyId, name: &str, span: Span) -> Option<(TyId, Prop)> {
        let k = self.kind(base).clone();
        let ty = &mut self.sema.types;
        let r = match (&k, name) {
            (TyKind::List { .. } | TyKind::Bytes | TyKind::Map(..) | TyKind::Set(_), "count") => (INT, Prop::Count),
            (TyKind::List { elem, .. }, "first" | "last") => {
                (*elem, if name == "first" { Prop::First } else { Prop::Last })
            }
            (TyKind::Bytes, "first" | "last") => (U8, if name == "first" { Prop::First } else { Prop::Last }),
            (TyKind::String, "chars") => (ty.list(CHAR), Prop::Chars),
            (TyKind::String, "units") => (ty.list(U16), Prop::Units),
            (TyKind::String, "utf8") => (BYTES, Prop::Utf8),
            (TyKind::Map(kk, _, _), "keys") => (ty.list(*kk), Prop::Keys),
            (TyKind::Map(k, v, _), "values") => {
                let v = match ty.kind(*k).clone() {
                    TyKind::NameKind(d) if ty.has_entry(*v, d) => {
                        let with = ty.intern(TyKind::NameValue(d));
                        ty.subst_entry(*v, d, with)
                    }
                    _ => *v,
                };
                (ty.list(v), Prop::Values)
            }
            (TyKind::Set(t), "items") => (ty.list(*t), Prop::Items),
            (TyKind::Char, "code") => (INT, Prop::Code),
            (TyKind::Char, "isSpace") => (BOOL, Prop::IsSpace),
            (TyKind::Char, "isDigit") => (BOOL, Prop::IsDigit),
            (TyKind::Float(_), "isNan") => (BOOL, Prop::IsNan),
            (TyKind::Float(_), "isFinite") => (BOOL, Prop::IsFinite),
            _ => return None,
        };
        if matches!(r.1, Prop::First | Prop::Last) {
            return match self.sema.types.optional(r.0) {
                Some(o) => Some((o, r.1)),
                None => {
                    let shown = self.show(base);
                    self.err(
                        span,
                        codes::NESTED_OPTIONAL,
                        format!("`.{name}` of `{shown}` would be an optional of an optional."),
                        "Read it with `<xs>.get(<i>)` after testing `count`, or use a list of non-optional items.",
                    );
                    Some((ERROR, r.1))
                }
            };
        }
        Some(r)
    }

    pub(crate) fn index_expr(&mut self, object: ExprId, index: ExprId, default: Option<ExprId>, span: Span) -> Out {
        let ot = self.expr(object, None);
        let chain_in = self.info(object).is_some_and(|i| i.short);
        let (base, short) = if chain_in {
            (self.sema.types.optional_inner(ot).unwrap_or(ot), true)
        } else {
            (self.open(object, ot), false)
        };
        let (ty, kind) = match self.kind(base).clone() {
            TyKind::Error | TyKind::Never => {
                self.expr(index, None);
                if let Some(d) = default {
                    self.expr(d, None);
                }
                return Out::plain(ERROR);
            }
            TyKind::List { elem, .. } => (elem, IndexKind::List),
            TyKind::Bytes => (U8, IndexKind::Bytes),
            TyKind::Vec(_) => (F64, IndexKind::Vec),
            TyKind::VecF(_) => (F32, IndexKind::Vec),
            TyKind::Map(k, v, _) => {
                let it = self.expr(index, Some(k));
                let v = self.entry_read(k, v, it);
                self.coerce(index, it, k);
                return match default {
                    Some(d) => {
                        self.expr_as(d, v);
                        Out {
                            ty: v,
                            res: Res::Index(IndexKind::Map),
                            short,
                        }
                        .shorten(self, span)
                    }
                    None if self.plain_name_read(object) || self.each_port_read(object) => Out {
                        ty: v,
                        res: Res::Index(IndexKind::MapKnown),
                        short,
                    },
                    None => match self.sema.types.optional(v) {
                        Some(o) => Out {
                            ty: o,
                            res: Res::Index(IndexKind::Map),
                            short,
                        }
                        .shorten_opt(),
                        None => {
                            let shown = self.show(base);
                            self.err(
                                span,
                                codes::NESTED_OPTIONAL,
                                format!("A read of `{shown}` would give an optional of an optional."),
                                "Use `<m>[<k>, default: <v>]`, or keep the values non-optional.",
                            );
                            Out::plain(ERROR)
                        }
                    },
                };
            }
            TyKind::String => {
                self.expr(index, None);
                self.err(
                    span,
                    codes::BAD_OPERAND,
                    "A string cannot be indexed.".to_string(),
                    "Index its code points: `<s>.chars[<i>]`.",
                );
                return Out::plain(ERROR);
            }
            _ => {
                self.expr(index, None);
                let shown = self.show(base);
                self.err(span, codes::BAD_OPERAND, format!("`{shown}` cannot be indexed."), "");
                return Out::plain(ERROR);
            }
        };
        self.expr_as(index, INT);
        if let Some(d) = default {
            self.expr(d, None);
            self.err(span, codes::BAD_OPERAND, "`default:` is for map reads.".to_string(), "");
            return Out::plain(ERROR);
        }
        self.wrap_chain(ty, Res::Index(kind), short, span)
    }
}

impl Out {
    fn shorten(self, cx: &mut Cx, span: Span) -> Out {
        if !self.short {
            return self;
        }
        cx.wrap_chain(self.ty, self.res, true, span)
    }
    fn shorten_opt(self) -> Out {
        self
    }
}
