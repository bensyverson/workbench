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
        if let Some(dots) = &mut self.untyped_dots {
            dots.push(span);
            return Out::plain(ERROR);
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
        let place = self.case_place.take();
        let what = format!("The case `{name}`");
        let fields = match self.key_path_binders(&cases[i].fields) {
            Some(vars) => self.make_key_path_case(&cases[i].fields, vars, place, args, &what, span),
            None => self.make_fields(&cases[i].fields, args, &what, span),
        };
        Out::new(
            t,
            Res::Make(Make {
                kind: MakeKind::Case(d, i as u32),
                fields,
            }),
        )
    }

    /// A record type's declaration and fields: a record's own, or the generic record's (`Value<T>`)
    /// with its type parameter read as the type argument.
    pub(crate) fn record_fields(&mut self, t: TyId) -> Option<(DeclRef, Vec<FieldSig>)> {
        let (d, arg) = match self.kind(t).clone() {
            TyKind::Record(d) => (d, None),
            TyKind::RecordOf(d, x) => (d, Some(x)),
            _ => return None,
        };
        crate::decls::resolve_decl(self.src, self.sema, d);
        let Some(DeclInfo::Record { fields }) = self.sema.info(d).cloned() else {
            return None;
        };
        let Some(x) = arg else { return Some((d, fields)) };
        let fields = fields
            .into_iter()
            .map(|f| FieldSig {
                ty: self.sema.types.replace_params(f.ty, x),
                ..f
            })
            .collect();
        Some((d, fields))
    }

    /// `<Generic>(field: v, ...)`: the generic record (`Value<T>`) called by name; its type argument is
    /// the type of the value given for the field its parameter types (`[gen.functions-only]`).
    pub(crate) fn generic_record_call(&mut self, d: DeclRef, args: &[Arg], span: Span) -> Out {
        crate::decls::resolve_decl(self.src, self.sema, d);
        let Some(DeclInfo::Record { fields }) = self.sema.info(d).cloned() else {
            self.loose_args(args);
            return Out::plain(ERROR);
        };
        let by = fields
            .iter()
            .find(|f| matches!(self.kind(f.ty), TyKind::Param(_)))
            .and_then(|f| args.iter().find(|a| a.label.as_deref() == Some(f.name.as_str())));
        let arg = match by {
            Some(a) => {
                let snap = self.snapshot();
                let t = self.expr(a.value, None);
                self.restore(&snap);
                self.sema.types.decay(t)
            }
            None => ERROR,
        };
        if arg == ERROR {
            self.loose_args(args);
            let name = decl_name(self.src, d).to_string();
            self.err(
                span,
                codes::CANNOT_INFER,
                format!("`{name}(...)` takes its type from its value, and none is given."),
                &format!("Give the value: `{name}(value: <v>)`, or write `.(value: <v>)` where a `{name}<T>` goes."),
            );
            return Out::plain(ERROR);
        }
        let t = self.sema.types.intern(TyKind::RecordOf(d, arg));
        self.record_call(t, args, span)
    }

    /// `.(field: v, ...)`: a record of the type the place gives.
    pub(crate) fn anon_record(&mut self, args: &[Arg], span: Span, exp: Option<TyId>) -> Out {
        let target = exp.map(|t| self.sema.types.optional_inner(t).unwrap_or(t));
        if let Some(t) = target
            && let Some((d, fields)) = self.record_fields(t)
        {
            // The kit-opaque types (1j3grZ): `.(...)` is a constructor too, so it refuses
            // `Rng`, `Site` and the param records exactly as `record_call` does (`[settle.kit-types]`).
            if let Some(by) = opaque_kit(self.sema.is_core(d), decl_name(self.src, d)) {
                let name = self.show(t);
                self.loose_args(args);
                self.err(
                    span,
                    codes::KIT_OPAQUE,
                    format!("`{name}` is opaque: it is {by}."),
                    "Take one from where it is given; it has no fields to write.",
                );
                return Out::plain(ERROR);
            }
            if self.is_host_blob(t) {
                self.loose_args(args);
                self.blob_made(span);
                return Out::plain(ERROR);
            }
            let name = self.show(t);
            self.sema.note_dep(self.decl, d);
            self.note_destination(d, span);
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

    /// Whether `t` is the `host` package's `Blob`, which only the host makes (`[host.blob]`).
    pub(crate) fn is_host_blob(&self, t: TyId) -> bool {
        match self.kind(t) {
            TyKind::Record(d) => {
                decl_name(self.src, *d) == "Blob" && self.src.files[d.file.0 as usize].pkg.as_deref() == Some("host")
            }
            _ => false,
        }
    }

    /// A100: code wrote a `Blob`, by a call, an anonymous record or a field.
    pub(crate) fn blob_made(&mut self, span: Span) {
        self.err(
            span,
            codes::BLOB_MADE,
            "A `Blob` is made by the host, never by code.".to_string(),
            "Take one from a `File` the host gave, or from a `.file` Control; its fields are read, never written.",
        );
    }

    /// `<Record>(field: v, ...)`.
    pub(crate) fn record_call(&mut self, t: TyId, args: &[Arg], span: Span) -> Out {
        let Some(d) = (match self.kind(t) {
            TyKind::Record(d) | TyKind::RecordOf(d, _) => Some(*d),
            _ => None,
        }) else {
            return Out::plain(ERROR);
        };
        let Some((_, fields)) = self.record_fields(t) else {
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
        if self.is_host_blob(t) {
            self.loose_args(args);
            self.blob_made(span);
            return Out::plain(ERROR);
        }
        self.sema.note_dep(self.decl, d);
        self.note_destination(d, span);
        let made = self.make_fields(&fields, args, &format!("`{name}`"), span);
        Out::new(
            t,
            Res::Make(Make {
                kind: MakeKind::Record(d),
                fields: made,
            }),
        )
    }

    /// A case's key-path field, `<f>: ((<B>) -> Path<<T>>)?` (`[case.type-var]`): its index and the
    /// binders `<B>` and `<T>`.
    fn key_path_binders(&self, fields: &[FieldSig]) -> Option<(usize, TyId, TyId)> {
        fields.iter().enumerate().find_map(|(i, f)| {
            let t = self.sema.types.optional_inner(f.ty).unwrap_or(f.ty);
            let TyKind::Func { params, ret, .. } = self.kind(t) else {
                return None;
            };
            let (&[b], TyKind::Path(x)) = (params.as_slice(), self.kind(*ret)) else {
                return None;
            };
            (matches!(self.kind(b), TyKind::Param(_)) && matches!(self.kind(*x), TyKind::Param(_)))
                .then_some((i, b, *x))
        })
    }

    /// A case whose fields hold a key path `((<B>) -> Path<<T>>)?` (`[case.type-var]`): the place fixes
    /// `<B>` (and `<T>`, when it knows it); otherwise the lambda's path fixes `<T>` by the type it reads
    /// as, so the target decides it. The other fields are then checked as written, `<T>` replaced.
    fn make_key_path_case(
        &mut self,
        fields: &[FieldSig],
        (at, root, value): (usize, TyId, TyId),
        place: Option<crate::cx::CasePlace>,
        args: &[Arg],
        what: &str,
        span: Span,
    ) -> Vec<(u32, ExprId)> {
        // `shows: ((<S>) -> <T>)?`: the place fixes `<S>` to the state.
        let shows_state = fields.iter().find(|f| f.name == "shows").and_then(|f| {
            let t = self.sema.types.optional_inner(f.ty).unwrap_or(f.ty);
            match self.kind(t) {
                TyKind::Func { params, .. } => params.first().copied(),
                _ => None,
            }
        });
        let mut vars = vec![root, value];
        vars.extend(shows_state);
        let mut s = crate::infer::Subst::new(&vars);
        if let Some(p) = place {
            s.set(root, p.root);
            if let Some(v) = p.value {
                s.set(value, v);
            }
            if let (Some(sp), Some(st)) = (shows_state, p.state) {
                s.set(sp, st);
            }
        }
        let mut done: Vec<usize> = Vec::new();
        let path_arg = args
            .iter()
            .position(|a| a.label.as_deref() == Some(fields[at].name.as_str()));
        if let Some(n) = path_arg {
            let e = args[n].value;
            let mut nested = false;
            let place_ty = self.apply(&s, fields[at].ty, &mut nested);
            let inner = self.sema.types.optional_inner(place_ty).unwrap_or(place_ty);
            let have = if self.is_lambda(e) {
                self.lambda_arg(e, inner, false)
            } else {
                self.expr(e, Some(place_ty))
            };
            if !self.unify(fields[at].ty, have, &mut s) {
                let want = self.apply(&s, fields[at].ty, &mut nested);
                let espan = self.span(e);
                self.mismatch(espan, want, have);
            }
            done.push(n);
        }
        if shows_state.is_some()
            && let Some(n) = args.iter().position(|a| a.label.as_deref() == Some("shows"))
            && let Some(st) = place.and_then(|p| p.state)
        {
            self.check_shows(args[n].value, st, s.get(value));
            done.push(n);
        }
        // A field `<T>` is still open in (a `label:` with no target and no input's value) takes it from its value.
        for (n, a) in args.iter().enumerate() {
            let Some(f) = a.label.as_deref().and_then(|l| fields.iter().find(|f| f.name == l)) else {
                continue;
            };
            let mut nested = false;
            let want = self.apply(&s, f.ty, &mut nested);
            if done.contains(&n) || !self.has_free_param(want) {
                continue;
            }
            let snap = self.snapshot();
            let have = self.expr(a.value, None);
            self.restore(&snap);
            self.unify(f.ty, have, &mut s);
        }
        let fixed: Vec<FieldSig> = fields
            .iter()
            .map(|f| {
                let mut nested = false;
                FieldSig {
                    ty: self.apply(&s, f.ty, &mut nested),
                    ..f.clone()
                }
            })
            .collect();
        self.make_fields_in(&fixed, args, what, span, &done)
    }

    /// A Control's `shows: (st) => st.<path>` (`[control.shows]`): a key path on the state `st`, whose type is
    /// the one the Control's record plays, `want` (when that is known).
    fn check_shows(&mut self, e: ExprId, state: TyId, want: Option<TyId>) {
        let ast = self.ast();
        let ExprKind::Lambda { params, body, .. } = &ast[e].kind else {
            self.expr(e, None);
            let span = self.span(e);
            self.err(
                span,
                codes::MISMATCH,
                "`shows:` takes a lambda over the state.".to_string(),
                "Write `shows: (st) => st.<field>`.",
            );
            return;
        };
        let (params, body) = (params.clone(), *body);
        let ret = self.sema.types.fresh_param("R");
        let exp = self.sema.types.func_gpu(vec![state], ret, Fails::No, false);
        let have = self.lambda_arg(e, exp, false);
        let span = self.span(e);
        let mut path = false;
        let mut read_at = None;
        if let (Body::Expr(b), [p]) = (body, params.as_slice()) {
            read_at = Some(b);
            let mut cur = b;
            let mut links = 0;
            loop {
                match &self.ast()[cur].kind {
                    ExprKind::Paren(inner) => cur = *inner,
                    ExprKind::Member {
                        object,
                        optional: false,
                        ..
                    } => {
                        links += 1;
                        cur = *object;
                    }
                    ExprKind::Ident(n) => {
                        path = *n == p.name && links > 0;
                        break;
                    }
                    _ => break,
                }
            }
        }
        if !path {
            self.err(
                span,
                codes::PATH_PLACE,
                "`shows:` takes a key path on the state, not a computed value.".to_string(),
                "Write the place as it is read from the state: `shows: (st) => st.<field>` or `st.<record>.<field>`.",
            );
            return;
        }
        let TyKind::Func { ret: read, .. } = self.kind(have).clone() else {
            return;
        };
        // a field's range is part of what it reads as; the Control's own range only clamps what it shows
        let read = read_at.and_then(|b| self.range_of_expr(b)).unwrap_or(read);
        // an optional target's `shows:` is the Program's pick, a value of its inner type (`[control.auto]`)
        let want = want.map(|w| self.sema.types.optional_inner(w).unwrap_or(w));
        let (read_base, want_base) = (self.sema.types.decay(read), want.map(|w| self.sema.types.decay(w)));
        if let Some(want) = want
            && read != ERROR
            && !self.assignable(read, want)
            && want_base.is_none_or(|w| !self.assignable(read_base, w))
        {
            let (read, plays) = (self.show(read), self.show(want));
            self.err(
                span,
                codes::CONTROL,
                format!("`shows:` reads `{read}` and the Control plays `{plays}`."),
                &format!("Point `shows:` at a state field of type `{plays}`, the type of the record's `value`."),
            );
        }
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
        self.make_fields_in(fields, args, what, span, &[])
    }

    /// [`Self::make_fields`], the arguments at `checked` already checked against their fields.
    fn make_fields_in(
        &mut self,
        fields: &[FieldSig],
        args: &[Arg],
        what: &str,
        span: Span,
        checked: &[usize],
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
                    &if fields.len() == 1 {
                        // The step form (`[arg.one-field]`) is what a reader sees written bare; here it does not apply.
                        let (kind, made) = what.strip_prefix("The case ").map_or_else(
                            || ("record", what.trim_matches('`').to_string()),
                            |c| ("case", format!(".{}", c.trim_matches('`'))),
                        );
                        format!(
                            "Outside a builder step a one-field {kind} keeps its label ([settle.construct]; [arg.one-field] is for steps): write `{made}({label}: <value>)`."
                        )
                    } else {
                        format!("Write `{label}: <value>`.")
                    },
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
            if fixed != Some(i) && !checked.contains(&n) {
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
        if target == F32 && matches!(self.kind(t), TyKind::Int(i) if i.past_f64()) {
            let shown = self.show(t);
            self.err(
                span,
                codes::MISMATCH,
                format!("`f32(<{shown}>)` is not offered: rounding a 64-bit integer twice (to `f64`, then to `f32`) can differ from rounding once."),
                "Convert to `f64` first: `f64(<n>)` when it is exact, or `f64RoundHalfEven(<n>)`; then `f32(...)` of that.",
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
            "Bytes" if args.len() == 1 && args[0].label.as_deref() == Some("count") => {
                self.expr_as(args[0].value, INT);
                (BYTES, CallTarget::BytesCount, vec![args[0].value])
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
