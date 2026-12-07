//! Making values: records, union cases, enum members by `.name`, conversions and the
//! built-in constructors (`[rec.record]`, `[rec.union]`, `[settle.construct]`, `[num.convert]`).

use crate::checked::*;
use crate::codes;
use crate::cx::Cx;
use crate::expr::Out;
use crate::sema::decl_name;
use crate::ty::*;
use bench_syntax::ast::*;
use wb_base::Span;

/// How a kit type that is opaque comes about (`[settle.kit-types]`): `Site` and `Rng` are not records
/// to a module, and a param's only field is read through `.value`.
pub(crate) fn opaque_kit(core: bool, name: &str) -> Option<&'static str> {
    if !core {
        return None;
    }
    match name {
        "Site" => Some("made by `site(<path>)`"),
        "Rng" => Some("given to `step` as `rng: inout Rng`"),
        "ParamF64" | "ParamInt" => Some("made by `param(<value>, in: <lo>...<hi>)`"),
        _ => None,
    }
}

impl Cx<'_> {
    /// `.name`, `.name(label: v, ...)`: an enum member or union case of the type the place gives.
    pub(crate) fn dot_expr(
        &mut self,
        _e: ExprId,
        name: &str,
        args: Option<&[Arg]>,
        span: Span,
        exp: Option<TyId>,
    ) -> Out {
        let target = exp.map(|t| self.sema.types.optional_inner(t).unwrap_or(t));
        let Some(t) = target else {
            return self.dot_needs_type(name, args, span);
        };
        match self.kind(t).clone() {
            TyKind::Enum(d) => {
                let Some(DeclInfo::Enum { members }) = self.sema.info(d).cloned() else {
                    return Out::plain(ERROR);
                };
                if args.is_some() {
                    self.err(
                        span,
                        codes::LABEL,
                        format!("`.{name}` is an enum member and takes no fields."),
                        "",
                    );
                    return Out::plain(ERROR);
                }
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
                        self.err(
                            span,
                            codes::NO_MEMBER,
                            format!("`{shown}` has no member `.{name}`."),
                            &format!("Members: {}.", members.join(", ")),
                        );
                        Out::plain(ERROR)
                    }
                }
            }
            TyKind::Union(_) => self.make_case(t, name, args.unwrap_or(&[]), span, args.is_some()),
            TyKind::NameKind(d) if args.is_none() && self.is_data_kind(d) => self.data_name(d, name, t, span),
            TyKind::Error => {
                if let Some(a) = args {
                    for x in a {
                        self.expr(x.value, None);
                    }
                }
                Out::plain(ERROR)
            }
            _ => {
                let shown = self.show(t);
                self.err(
                    span,
                    codes::MISMATCH,
                    format!("`.{name}` makes an enum member or union case, but this place wants `{shown}`."),
                    "",
                );
                if let Some(a) = args {
                    for x in a {
                        self.expr(x.value, None);
                    }
                }
                Out::plain(ERROR)
            }
        }
    }

    /// Whether `d` is a `name <Name> from <file>...` kind.
    pub(crate) fn is_data_kind(&self, d: DeclRef) -> bool {
        matches!(crate::sema::decl_of(self.src, d), Decl::Name { kind, .. } if kind.from.is_some())
    }

    fn dot_needs_type(&mut self, name: &str, args: Option<&[Arg]>, span: Span) -> Out {
        if let Some(a) = args {
            for x in a {
                self.expr(x.value, None);
            }
        }
        self.err(
            span,
            codes::NEEDS_TYPE,
            format!("`.{name}` needs a place that says its type."),
            &format!("Write the type: `<Type>.{name}`, or give the place a type."),
        );
        Out::plain(ERROR)
    }

    /// Makes a union case of union type `t`.
    pub(crate) fn make_case(&mut self, t: TyId, name: &str, args: &[Arg], span: Span, _parens: bool) -> Out {
        let TyKind::Union(d) = self.kind(t).clone() else {
            return Out::plain(ERROR);
        };
        let Some(DeclInfo::Union { cases }) = self.sema.info(d).cloned() else {
            return Out::plain(ERROR);
        };
        let Some(i) = cases.iter().position(|c| c.name == name) else {
            for a in args {
                self.expr(a.value, None);
            }
            let shown = self.show(t);
            let names: Vec<&str> = cases.iter().map(|c| c.name.as_str()).collect();
            self.err(
                span,
                codes::NO_MEMBER,
                format!("`{shown}` has no case `{name}`."),
                &format!("Cases: {}.", names.join(", ")),
            );
            return Out::plain(ERROR);
        };
        // A field left out takes its default, which may name a constant.
        self.sema.note_dep(self.decl, d);
        let fields = self.make_fields(&cases[i].fields, args, &format!("The case `{name}`"), span);
        Out::new(
            t,
            Res::Make(Make {
                kind: MakeKind::Case(d, i as u32),
                fields,
            }),
        )
    }

    /// `.(field: v, ...)`: a record of the type the place gives.
    pub(crate) fn anon_record(&mut self, args: &[Arg], span: Span, exp: Option<TyId>) -> Out {
        let target = exp.map(|t| self.sema.types.optional_inner(t).unwrap_or(t));
        if let Some(t) = target
            && let TyKind::Record(d) = self.kind(t).clone()
        {
            let Some(DeclInfo::Record { fields }) = self.sema.info(d).cloned() else {
                return Out::plain(ERROR);
            };
            let name = self.show(t);
            self.sema.note_dep(self.decl, d);
            let made = self.make_fields(&fields, args, &format!("`{name}`"), span);
            return Out::new(
                t,
                Res::Make(Make {
                    kind: MakeKind::Record(d),
                    fields: made,
                }),
            );
        }
        for a in args {
            self.expr(a.value, None);
        }
        if target.is_none() {
            self.err(
                span,
                codes::NEEDS_TYPE,
                "`.(...)` needs a place that says which record it makes.".to_string(),
                "Write the type: `<Record>(<field>: <value>, ...)`.",
            );
        } else if target != Some(ERROR) {
            let shown = self.show(target.unwrap_or(ERROR));
            self.err(
                span,
                codes::MISMATCH,
                format!("`.(...)` makes a record, but this place wants `{shown}`."),
                "",
            );
        }
        Out::plain(ERROR)
    }

    /// `<Record>(field: v, ...)`.
    pub(crate) fn record_call(&mut self, t: TyId, args: &[Arg], span: Span) -> Out {
        let TyKind::Record(d) = self.kind(t).clone() else {
            return Out::plain(ERROR);
        };
        let Some(DeclInfo::Record { fields }) = self.sema.info(d).cloned() else {
            for a in args {
                self.expr(a.value, None);
            }
            return Out::plain(t);
        };
        let name = self.show(t);
        if let Some(by) = opaque_kit(self.sema.is_core(d), decl_name(self.src, d)) {
            self.loose_args(args);
            self.err(
                span,
                codes::KIT_OPAQUE,
                format!("`{name}` is opaque: it is {by}."),
                "Take one from where it is given; it has no fields to write.",
            );
            return Out::plain(ERROR);
        }
        self.sema.note_dep(self.decl, d);
        let made = self.make_fields(&fields, args, &format!("`{name}`"), span);
        Out::new(
            t,
            Res::Make(Make {
                kind: MakeKind::Record(d),
                fields: made,
            }),
        )
    }

    /// Checks labeled arguments against a record's or case's fields: each label names a field,
    /// at most once; a field left out needs a default or an optional type.
    pub(crate) fn make_fields(
        &mut self,
        fields: &[FieldSig],
        args: &[Arg],
        what: &str,
        span: Span,
    ) -> Vec<(u32, ExprId)> {
        let mut out: Vec<(u32, ExprId)> = Vec::new();
        // A case that declares a name takes it first, by position (`[case.new-name]`).
        let lead = fields
            .iter()
            .position(|f| f.declares && !matches!(self.kind(f.ty), TyKind::List { .. } | TyKind::Map(..)));
        // `[case.type-var]`: the lambda that gives the new name's `<T>` fixes it by its result.
        let by_result = lead.and_then(|i| self.type_var_lambda(fields, i));
        let mut fixed: Option<usize> = None;
        let labels = self.effective_labels(fields, args, lead);
        for (n, a) in args.iter().enumerate() {
            let label = &labels[n];
            if a.label.is_none()
                && n == 0
                && self.chain_depth > 0
                && let Some(i) = lead
            {
                if let Some((g, kind)) = by_result
                    && let Some(l) = args
                        .iter()
                        .zip(&labels)
                        .find(|(_, b)| b.as_deref() == Some(fields[g].name.as_str()))
                        .map(|(b, _)| b)
                    && self.declare_by_result(kind, a, l.value, fields[g].ty)
                {
                    fixed = Some(g);
                } else {
                    self.case_field_value(&fields[i], a.value);
                }
                out.push((i as u32, a.value));
                continue;
            }
            let Some(label) = label else {
                // No field is left for it: the call has more values than fields.
                self.loose_args(std::slice::from_ref(a));
                self.err(
                    a.span,
                    codes::LABEL,
                    format!("{what} has no field left for this value."),
                    "Each value is given with its field's label.",
                );
                continue;
            };
            if a.label.is_none() {
                let at = self.span(a.value).start;
                self.err_edits(
                    a.span,
                    codes::LABEL,
                    format!("{what} takes the field `{label}` with its label."),
                    &format!("Write `{label}: <value>`."),
                    vec![wb_base::Edit {
                        range: Span::new(at, at),
                        text: format!("{label}: "),
                    }],
                    wb_base::Applicability::Suggested,
                );
            }
            let Some(i) = fields.iter().position(|f| &f.name == label) else {
                self.expr(a.value, None);
                let names: Vec<&str> = fields.iter().map(|f| f.name.as_str()).collect();
                self.err(
                    a.span,
                    codes::LABEL,
                    format!("{what} has no field `{label}`."),
                    &format!(
                        "Fields: {}.",
                        if names.is_empty() {
                            "none".to_string()
                        } else {
                            names.join(", ")
                        }
                    ),
                );
                continue;
            };
            if out.iter().any(|(j, _)| *j as usize == i) {
                self.expr(a.value, None);
                self.err(a.span, codes::LABEL, format!("The field `{label}` is given twice."), "");
                continue;
            }
            if fields[i].derived.is_some() {
                self.err(
                    a.span,
                    codes::LABEL,
                    format!("`{label}` reads a path of the state; it is not given."),
                    "Remove it: an `out <port> = <path>` field is read from the path (`[port.out-path]`).",
                );
            }
            if a.inout {
                self.err(
                    a.span,
                    codes::INOUT_MARK,
                    "`&` marks an `inout` argument; a field is given by value.".to_string(),
                    "Remove the `&`.",
                );
            }
            if lead == Some(i) && self.chain_depth > 0 {
                self.err(
                    a.span,
                    codes::LABEL,
                    format!("`{label}:` is not written: the name is the first argument, with no label."),
                    "Write the new name first: `.<step>(<name>, <field>: <value>)`.",
                );
            }
            if fixed != Some(i) && !self.control_target(label, a.value) {
                self.case_field_value(&fields[i], a.value);
            }
            out.push((i as u32, a.value));
        }
        for (i, f) in fields.iter().enumerate() {
            let given = out.iter().any(|(j, _)| *j as usize == i);
            if !given && f.derived.is_none() && f.default.is_none() && self.sema.types.optional_inner(f.ty).is_none() {
                self.err(
                    span,
                    codes::LABEL,
                    format!("{what} needs the field `{}`.", f.name),
                    &format!("Add `{}: <value>`.", f.name),
                );
            }
        }
        out
    }

    /// The label each argument is given by: the one written, or for a value written without one the
    /// first field no label and no earlier value takes (a required one before a defaulted one), so a
    /// value left unlabeled is one finding that names its field, and the value is still checked
    /// against that field. The first argument of a case that declares a name is the name.
    fn effective_labels(&self, fields: &[FieldSig], args: &[Arg], lead: Option<usize>) -> Vec<Option<String>> {
        let mut taken: Vec<usize> = args
            .iter()
            .filter_map(|a| a.label.as_deref())
            .filter_map(|l| fields.iter().position(|f| f.name == l))
            .collect();
        let lead_arg = self.chain_depth > 0 && args.first().is_some_and(|a| a.label.is_none());
        if let (true, Some(i)) = (lead_arg, lead) {
            taken.push(i);
        }
        let mut out = Vec::new();
        for (n, a) in args.iter().enumerate() {
            if a.label.is_some() || (n == 0 && lead_arg && lead.is_some()) {
                out.push(a.label.clone());
                continue;
            }
            let free = |i: usize, f: &FieldSig| !taken.contains(&i) && f.derived.is_none();
            let required = |f: &FieldSig, c: &Self| f.default.is_none() && c.sema.types.optional_inner(f.ty).is_none();
            let pick = fields
                .iter()
                .enumerate()
                .find(|(i, f)| free(*i, f) && required(f, self))
                .or_else(|| fields.iter().enumerate().find(|(i, f)| free(*i, f)));
            match pick {
                Some((i, f)) => {
                    taken.push(i);
                    out.push(Some(f.name.clone()));
                }
                None => out.push(None),
            }
        }
        out
    }

    /// For a case whose name field is typed `new <Name><T>`: the field of a lambda giving that
    /// `<T>`, with the name's kind (`[case.type-var]`).
    pub(crate) fn type_var_lambda(&mut self, fields: &[FieldSig], lead: usize) -> Option<(usize, TyId)> {
        let TyKind::TypedName(d, x) = self.kind(fields[lead].ty).clone() else {
            return None;
        };
        if !matches!(self.kind(x), TyKind::Entry(_)) {
            return None;
        }
        let g = fields.iter().position(|f| match self.kind(f.ty).clone() {
            TyKind::Func { ret, .. } => {
                let ret = self.sema.types.optional_inner(ret).unwrap_or(ret);
                matches!(self.kind(ret), TyKind::Entry(e) if *e == d)
            }
            _ => false,
        })?;
        let kind = self.sema.types.intern(TyKind::NameKind(d));
        Some((g, kind))
    }

    /// `<r>.with(field: v, ...)` on a record or a vector.
    pub(crate) fn with_call(&mut self, recv: ExprId, rt: TyId, args: &[Arg], span: Span) -> (TyId, CallTarget) {
        let fields: Vec<(String, TyId)> = match self.kind(rt).clone() {
            TyKind::Record(d) => match self.sema.info(d) {
                Some(DeclInfo::Record { fields }) => fields.iter().map(|f| (f.name.clone(), f.ty)).collect(),
                _ => Vec::new(),
            },
            TyKind::Vec(n) => ["x", "y", "z", "w"]
                .iter()
                .take(n as usize)
                .map(|s| (s.to_string(), F64))
                .collect(),
            TyKind::VecF(n) => ["x", "y", "z", "w"]
                .iter()
                .take(n as usize)
                .map(|s| (s.to_string(), F32))
                .collect(),
            _ => Vec::new(),
        };
        let _ = recv;
        let mut made: Vec<(u32, ExprId)> = Vec::new();
        for a in args {
            let Some(label) = &a.label else {
                self.expr(a.value, None);
                self.err(a.span, codes::LABEL, "`with` takes `<field>: <value>`.".to_string(), "");
                continue;
            };
            let Some(i) = fields.iter().position(|(n, _)| n == label) else {
                self.expr(a.value, None);
                let shown = self.show(rt);
                self.err(a.span, codes::LABEL, format!("`{shown}` has no field `{label}`."), "");
                continue;
            };
            if made.iter().any(|(j, _)| *j as usize == i) {
                self.expr(a.value, None);
                self.err(a.span, codes::LABEL, format!("The field `{label}` is given twice."), "");
                continue;
            }
            if let TyKind::Record(d) = self.kind(rt).clone()
                && let Some(DeclInfo::Record { fields: sigs }) = self.sema.info(d)
                && sigs.get(i).is_some_and(|f| f.derived.is_some())
            {
                self.err(
                    a.span,
                    codes::PORT,
                    format!("`{label}` reads a path of the state, so `with` cannot give it."),
                    "Give the field the path ends at (`[port.out-path]`).",
                );
            }
            self.expr_as(a.value, fields[i].1);
            made.push((i as u32, a.value));
        }
        let _ = span;
        (rt, CallTarget::With(made))
    }

    /// `int(x)`, `f64(x)`, ...: a conversion by naming the type (`[num.convert]`).
    pub(crate) fn convert_call(&mut self, target: TyId, args: &[Arg], span: Span) -> Out {
        if args.len() != 1 || args[0].label.is_some() {
            for a in args {
                self.expr(a.value, None);
            }
            let shown = self.show(target);
            self.err(span, codes::ARITY, format!("`{shown}(...)` takes one value."), "");
            return Out::plain(target);
        }
        let v = args[0].value;
        let t = self.expr(v, None);
        let t = self.open(v, t);
        if !self.sema.types.is_numeric(t) && t != ERROR && t != NEVER {
            let (a, b) = (self.show(t), self.show(target));
            let tip = match (t, target) {
                (STRING, INT) => "Parse it with `<s>.toInt()`, which gives an optional.".to_string(),
                (STRING, F64) | (STRING, F32) => "Parse it with `<s>.toF64()`, which gives an optional.".to_string(),
                (CHAR, _) => "A Char's number is `<c>.code`.".to_string(),
                _ => String::new(),
            };
            self.err(
                span,
                codes::MISMATCH,
                format!("Cannot convert `{a}` to `{b}`: only numbers convert by naming the type."),
                &tip,
            );
        }
        let call = CallInfo {
            target: CallTarget::Convert(target),
            args: vec![CallArg { expr: v, inout: false }],
            ufcs: false,
            type_args: Vec::new(),
            fails: Fails::No,
        };
        Out::new(target, Res::Call(Box::new(call)))
    }

    /// `Char`, `String`, `Bytes`, `Set`, `vec2` ... : constructors with rules of their own. `None`
    /// when `name` is not one.
    pub(crate) fn builtin_ctor(&mut self, name: &str, args: &[Arg], span: Span, exp: Option<TyId>) -> Option<Out> {
        if !matches!(
            name,
            "Char" | "String" | "Bytes" | "Set" | "vec2" | "vec3" | "vec4" | "vec2f" | "vec3f" | "vec4f"
        ) {
            return None;
        }
        Some(
            self.builtin_ctor_inner(name, args, span, exp)
                .unwrap_or(Out::plain(ERROR)),
        )
    }

    fn builtin_ctor_inner(&mut self, name: &str, args: &[Arg], span: Span, exp: Option<TyId>) -> Option<Out> {
        let (ty, target, ids): (TyId, CallTarget, Vec<ExprId>) = match name {
            "Char" => {
                let ids = self.plain_args(args, &[INT], "Char", span)?;
                (self.sema.types.optional(CHAR)?, CallTarget::CharOf, ids)
            }
            "String" => {
                let (label, want, result_opt, from) = match args.first().and_then(|a| a.label.as_deref()) {
                    Some("utf8") => ("utf8", BYTES, true, StringFrom::Utf8),
                    Some("units") => {
                        let l = self.sema.types.list(U16);
                        ("units", l, true, StringFrom::Units)
                    }
                    _ => {
                        let l = self.sema.types.list(CHAR);
                        ("", l, false, StringFrom::Chars)
                    }
                };
                if args.len() == 1 && args[0].label.is_none() {
                    // `String(<name>)` is the name's text; anything else is a list of Chars.
                    let t = self.expr(args[0].value, Some(want));
                    // A name in an optional place that a test opened is a name (`[name.text]`).
                    let t = match self.sema.types.optional_inner(t) {
                        Some(inner) if matches!(self.kind(inner), TyKind::NameKind(_) | TyKind::TypedName(..)) => {
                            self.open(args[0].value, t)
                        }
                        _ => t,
                    };
                    let from = if matches!(self.kind(t), TyKind::NameKind(_) | TyKind::TypedName(..)) {
                        StringFrom::Name
                    } else if self.coerce(args[0].value, t, want) {
                        StringFrom::Chars
                    } else {
                        return Some(Out::plain(STRING));
                    };
                    let call = CallInfo {
                        target: CallTarget::StringFrom(from),
                        args: vec![CallArg {
                            expr: args[0].value,
                            inout: false,
                        }],
                        ufcs: false,
                        type_args: Vec::new(),
                        fails: Fails::No,
                    };
                    return Some(Out::new(STRING, Res::Call(Box::new(call))));
                }
                if args.len() != 1 || (args[0].label.is_some() && label.is_empty()) {
                    for a in args {
                        self.expr(a.value, None);
                    }
                    self.err(
                        span,
                        codes::ARITY,
                        "`String(...)` takes a list of Chars, `utf8:` Bytes or `units:` UTF-16 units.".to_string(),
                        "",
                    );
                    return Some(Out::plain(STRING));
                }
                self.expr_as(args[0].value, want);
                let ty = if result_opt {
                    self.sema.types.optional(STRING)?
                } else {
                    STRING
                };
                (ty, CallTarget::StringFrom(from), vec![args[0].value])
            }
            "Bytes" => {
                let l = self.sema.types.list(U8);
                let ids = self.plain_args(args, &[l], "Bytes", span)?;
                (BYTES, CallTarget::BytesOf, ids)
            }
            "Set" => {
                let want_elem = exp.and_then(|t| match self.kind(self.sema.types.optional_inner(t).unwrap_or(t)) {
                    TyKind::Set(e) => Some(*e),
                    _ => None,
                });
                if args.len() != 1 || args[0].label.is_some() {
                    for a in args {
                        self.expr(a.value, None);
                    }
                    self.err(span, codes::ARITY, "`Set(...)` takes one list.".to_string(), "");
                    return Some(Out::plain(ERROR));
                }
                let lexp = want_elem.map(|e| self.sema.types.list(e));
                let lt = self.expr(args[0].value, lexp);
                let lt = self.open(args[0].value, lt);
                let elem = match self.kind(lt).clone() {
                    TyKind::List { elem, .. } => elem,
                    TyKind::Bytes => U8,
                    TyKind::Error => return Some(Out::plain(ERROR)),
                    _ => {
                        let shown = self.show(lt);
                        self.err(
                            span,
                            codes::MISMATCH,
                            format!("`Set(...)` takes a list, found `{shown}`."),
                            "",
                        );
                        return Some(Out::plain(ERROR));
                    }
                };
                let ty = self.sema.types.set(elem);
                (ty, CallTarget::SetOf, vec![args[0].value])
            }
            "vec2" | "vec3" | "vec4" | "vec2f" | "vec3f" | "vec4f" => {
                let n: u8 = name[3..4].parse().unwrap_or(2);
                let f32s = name.ends_with('f');
                if args.len() == 1 && args[0].label.is_none() {
                    // `vec3f(<v>)` of a `vec3` and `vec3(<w>)` of a `vec3f` (`[decide.vectors-f32]`).
                    let (from, to, target) = if f32s {
                        (vec_ty(n, false), vec_ty(n, true), CallTarget::VecToF32(n))
                    } else {
                        (vec_ty(n, true), vec_ty(n, false), CallTarget::VecToF64(n))
                    };
                    let t = self.expr(args[0].value, Some(from));
                    let t = self.open(args[0].value, t);
                    if t == ERROR {
                        return Some(Out::plain(ERROR));
                    }
                    if t != from {
                        let (shown, want) = (self.show(t), self.show(from));
                        self.err(
                            span,
                            codes::ARITY,
                            format!("`{name}(...)` takes {n} number(s), or one `{want}` to convert; found `{shown}`."),
                            "",
                        );
                        return Some(Out::plain(ERROR));
                    }
                    let call = CallInfo {
                        target,
                        args: vec![CallArg {
                            expr: args[0].value,
                            inout: false,
                        }],
                        ufcs: false,
                        type_args: Vec::new(),
                        fails: Fails::No,
                    };
                    return Some(Out::new(to, Res::Call(Box::new(call))));
                }
                let wants = vec![if f32s { F32 } else { F64 }; n as usize];
                let ids = self.plain_args(args, &wants, name, span)?;
                (
                    vec_ty(n, f32s),
                    if f32s {
                        CallTarget::VectorF(n)
                    } else {
                        CallTarget::Vector(n)
                    },
                    ids,
                )
            }
            _ => return None,
        };
        let call = CallInfo {
            target,
            args: ids.into_iter().map(|e| CallArg { expr: e, inout: false }).collect(),
            ufcs: false,
            type_args: Vec::new(),
            fails: Fails::No,
        };
        Some(Out::new(ty, Res::Call(Box::new(call))))
    }

    /// Positional arguments of exactly the given types. `None` after reporting a wrong count.
    fn plain_args(&mut self, args: &[Arg], wants: &[TyId], name: &str, span: Span) -> Option<Vec<ExprId>> {
        if args.len() != wants.len() || args.iter().any(|a| a.label.is_some()) {
            for a in args {
                self.expr(a.value, None);
            }
            self.err(
                span,
                codes::ARITY,
                format!("`{name}(...)` takes {} value(s), found {}.", wants.len(), args.len()),
                "",
            );
            return None;
        }
        let mut ids = Vec::new();
        for (a, w) in args.iter().zip(wants) {
            self.expr_as(a.value, *w);
            ids.push(a.value);
        }
        Some(ids)
    }
}

/// The vector type of a size (2 to 4) and component type.
fn vec_ty(n: u8, f32s: bool) -> TyId {
    match (n, f32s) {
        (2, false) => VEC2,
        (3, false) => VEC3,
        (4, false) => VEC4,
        (2, true) => VEC2F,
        (3, true) => VEC3F,
        _ => VEC4F,
    }
}
