//! Statements and assignable places (`[var.let-var]`, `[rec.change]`, `[loop.forms]`,
//! `[decide.for-sources]`, `[map.default]`, `[decide.shadowing]`).

use crate::checked::*;
use crate::codes;
use crate::cx::Cx;
use crate::sema::decl_of;
use crate::ty::*;
use bench_syntax::ast::*;
use wb_base::Span;

impl Cx<'_> {
    /// A block in a scope of its own.
    pub(crate) fn block_stmts(&mut self, b: BlockId) {
        self.push_frame();
        self.stmts_in_scope(b);
        self.pop_frame();
    }

    /// The statements of a block in the current scope (a function body shares its parameters').
    pub(crate) fn stmts_in_scope(&mut self, b: BlockId) {
        let ast = self.ast();
        for &s in &ast[b].stmts {
            self.stmt(s);
        }
    }

    fn set_stmt(&mut self, s: StmtId, info: StmtInfo) {
        self.sema.files[self.file.0 as usize].stmts[s.index()] = Some(info);
    }

    pub(crate) fn stmt(&mut self, s: StmtId) {
        if self.nest >= crate::cx::MAX_NEST {
            let span = self.ast()[s].span;
            self.err(
                span,
                codes::TOO_DEEP,
                "This is nested more than 150 levels deep.".to_string(),
                "Move the inner part into a function.",
            );
            return;
        }
        self.nest += 1;
        self.stmt_inner(s);
        self.nest -= 1;
    }

    fn stmt_inner(&mut self, s: StmtId) {
        let ast = self.ast();
        let span = ast[s].span;
        match &ast[s].kind {
            StmtKind::Let {
                mutable,
                pattern,
                decl_type,
                value,
            } => self.let_stmt(s, *mutable, pattern, *decl_type, *value, span),
            StmtKind::Assign { op, target, value } => self.assign(*op, *target, *value, span),
            StmtKind::If { cond, then, otherwise } => {
                self.expect_bool(*cond);
                self.block_stmts(*then);
                match otherwise {
                    Some(Else::Block(b)) => self.block_stmts(*b),
                    Some(Else::If(i)) => self.stmt(*i),
                    None => {}
                }
            }
            StmtKind::Match { subject, arms } => {
                let subj = self.match_subject(*subject);
                let mut cov = crate::pat::Coverage::default();
                for arm in arms {
                    self.push_frame();
                    self.arm_patterns(&subj, arm, &mut cov);
                    match arm.body {
                        Body::Expr(x) => {
                            self.expr(x, None);
                        }
                        Body::Block(b) => self.stmts_in_scope(b),
                    }
                    self.pop_frame();
                }
                self.match_cover(&subj, &cov, span);
                self.set_stmt(s, StmtInfo::Match(subj.kind));
            }
            StmtKind::For { binding, iter, body } => self.for_stmt(s, binding, *iter, *body),
            StmtKind::While { cond, body } => {
                self.expect_bool(*cond);
                self.cur_fn().loop_depth += 1;
                self.block_stmts(*body);
                self.cur_fn().loop_depth -= 1;
            }
            StmtKind::Break | StmtKind::Continue => {
                if self.cur_fn().loop_depth == 0 {
                    let w = if matches!(ast[s].kind, StmtKind::Break) {
                        "break"
                    } else {
                        "continue"
                    };
                    self.err(
                        span,
                        codes::LOOP_CONTROL,
                        format!("`{w}` is only allowed inside a loop."),
                        "",
                    );
                }
            }
            StmtKind::Return(v) => self.return_stmt(*v, span),
            StmtKind::Expr(e) => {
                self.expr(*e, None);
                if !self.is_call_statement(*e) {
                    self.not_a_call(*e, span);
                }
            }
        }
    }

    /// A call, a `try` of one, `fail(...)`, or those in parentheses (`[decide.expression-statements]`).
    fn is_call_statement(&self, e: ExprId) -> bool {
        match &self.ast()[e].kind {
            ExprKind::Call { .. } | ExprKind::Fail(_) => true,
            ExprKind::Try(inner) | ExprKind::Paren(inner) => self.is_call_statement(*inner),
            _ => false,
        }
    }

    /// Refuses an expression statement that is no call, with an edit that removes it: its whole
    /// line when it has the line to itself, else just the expression.
    fn not_a_call(&mut self, e: ExprId, stmt_span: Span) {
        let text = &self.src.files[self.file.0 as usize].text;
        let (start, end) = (stmt_span.start, stmt_span.end);
        let range = match (text.get(..start), text.get(end..)) {
            (Some(before), Some(after)) => {
                let line_start = before.rfind('\n').map_or(0, |i| i + 1);
                let lead_blank = before[line_start..].chars().all(|c| c == ' ' || c == '\t');
                let line_end = after.find('\n').map_or(text.len(), |i| end + i + 1);
                let trail_blank = after.split('\n').next().is_some_and(|t| t.trim().is_empty());
                if lead_blank && trail_blank && line_end <= text.len() {
                    Span::new(line_start, line_end)
                } else {
                    stmt_span
                }
            }
            _ => stmt_span,
        };
        let span = self.span(e);
        let message = "This expression stands alone and its value is thrown away.".to_string();
        let tip = "Only a call may stand as a statement; remove this line, or use its value.";
        if self.holds_call(e) {
            // Removing the line would drop the call's effects: the choice is the author's.
            self.err(span, codes::NOT_A_CALL, message, tip);
            return;
        }
        self.err_edits(
            span,
            codes::NOT_A_CALL,
            message,
            tip,
            vec![wb_base::Edit {
                range,
                text: String::new(),
            }],
            wb_base::Applicability::Suggested,
        );
    }

    /// Whether a call (or `fail`) is anywhere inside `e`.
    fn holds_call(&self, e: ExprId) -> bool {
        struct Calls<'a> {
            ast: &'a bench_syntax::ast::Ast,
            found: bool,
        }
        impl crate::visit::Visitor for Calls<'_> {
            fn expr(&mut self, id: ExprId) {
                if matches!(self.ast[id].kind, ExprKind::Call { .. } | ExprKind::Fail(_)) {
                    self.found = true;
                }
            }
        }
        let parsed = &self.src.files[self.file.0 as usize].parsed;
        let mut v = Calls {
            ast: &parsed.ast,
            found: false,
        };
        crate::visit::walk_expr(parsed, e, &mut v);
        v.found
    }

    /// The one finding for the leading-dot cases of a `let`'s value that no place types (`A034`): the local
    /// has no type, so every `.case` in its value follows from that one place.
    fn untyped_dots_finding(&mut self, pattern: &BindingPattern, dots: &[Span]) {
        let (at, who, tip) = match pattern {
            BindingPattern::Name(b) => (
                b.span,
                format!("`{}`", b.name),
                format!("Give the local a type: `let {}: <Type> = ...`.", b.name),
            ),
            BindingPattern::Tuple { span, items } => {
                let names: Vec<&str> = items.iter().map(|b| b.name.as_str()).collect();
                (
                    *span,
                    format!("`({})`", names.join(", ")),
                    format!(
                        "Give the locals a type: `let ({}): ({}) = ...`.",
                        names.join(", "),
                        vec!["<Type>"; names.len()].join(", ")
                    ),
                )
            }
        };
        // The cases may sit anywhere in the value (an argument of a call, a tuple member), so the value is not
        // called a case itself.
        let holds = match dots.len() {
            1 => "1 leading-dot case, which needs".to_string(),
            n => format!("{n} leading-dot cases, which need"),
        };
        let message = format!("{who} has no type: its value holds {holds} a place that says its type.");
        self.err(at, codes::NEEDS_TYPE, message, &tip);
    }

    fn let_stmt(
        &mut self,
        s: StmtId,
        mutable: bool,
        pattern: &BindingPattern,
        decl_type: Option<TypeId>,
        value: Option<ExprId>,
        span: Span,
    ) {
        let declared = decl_type.map(|t| self.resolve_type(t));
        let ty = match (declared, value) {
            (Some(d), Some(v)) => {
                self.expr_as(v, d);
                d
            }
            (Some(d), None) => d,
            (None, Some(v)) => {
                let outer = self.untyped_dots.replace(Vec::new());
                let t = self.expr(v, None);
                let dots = std::mem::replace(&mut self.untyped_dots, outer).unwrap_or_default();
                if !dots.is_empty() {
                    self.untyped_dots_finding(pattern, &dots);
                }
                if t == UNIT {
                    let vs = self.span(v);
                    self.err(
                        vs,
                        codes::MISMATCH,
                        "This call returns nothing, so there is no value to keep.".to_string(),
                        "",
                    );
                    ERROR
                } else if t == NEVER {
                    ERROR
                } else {
                    t
                }
            }
            (None, None) => {
                self.err(
                    span,
                    codes::NEEDS_TYPE,
                    "A `let` with no value needs a type.".to_string(),
                    "Write `let <x>: <T>`.",
                );
                ERROR
            }
        };
        if mutable && ty != ERROR && crate::typeres::holds_function(self.src, self.sema, ty) {
            self.func_stored_here(span);
        }
        let kind = if mutable { LocalKind::Var } else { LocalKind::Let };
        let mut locals = Vec::new();
        match pattern {
            BindingPattern::Name(b) => {
                let id = self.declare(&b.name, ty, kind, mutable, b.span);
                if value.is_none() {
                    self.locals[id.0 as usize].late_init = true;
                }
                if !mutable && let Some(c) = value.and_then(|v| self.read_key(v)) {
                    self.name_reads.insert(id, c);
                }
                locals.push(id);
            }
            BindingPattern::Tuple { span: ps, items } => {
                let item_tys: Vec<TyId> = match self.kind(ty).clone() {
                    TyKind::Tuple(ts) if ts.len() == items.len() => ts,
                    TyKind::Error => vec![ERROR; items.len()],
                    _ => {
                        let shown = self.show(ty);
                        self.err(
                            *ps,
                            codes::MISMATCH,
                            format!("This takes apart a tuple of {} items, found `{shown}`.", items.len()),
                            "",
                        );
                        vec![ERROR; items.len()]
                    }
                };
                for (b, t) in items.iter().zip(item_tys) {
                    let id = self.declare(&b.name, t, kind, mutable, b.span);
                    // [settle.definite] per component, as for a name binder: a `_` is skipped,
                    // so it is never read and needs no assignment.
                    if value.is_none() && b.name != "_" {
                        self.locals[id.0 as usize].late_init = true;
                    }
                    locals.push(id);
                }
            }
        }
        self.set_stmt(s, StmtInfo::Let(locals));
    }

    fn return_stmt(&mut self, v: Option<ExprId>, span: Span) {
        let ret = self.cur_fn().ret;
        match (ret, v) {
            (Some(r), Some(v)) => {
                if r == UNIT {
                    self.expr(v, None);
                    self.err(
                        span,
                        codes::MISMATCH,
                        "This function returns nothing, so `return` takes no value.".to_string(),
                        "Declare a return type: `fn <name>(...) -> <T>`.",
                    );
                } else {
                    self.expr_as(v, r);
                }
            }
            (Some(r), None) => {
                if r != UNIT {
                    let shown = self.show(r);
                    self.err(
                        span,
                        codes::MISMATCH,
                        format!("This function returns `{shown}`; `return` needs a value."),
                        "",
                    );
                }
            }
            (None, Some(v)) => {
                // A lambda whose return is still being inferred may give nothing: a bare
                // `return none` is that giving nothing, and the name's type comes from the
                // lambda's other results (`[typed.declaring-field]`).
                let giving = self.cur_fn().giving;
                let mut inner = v;
                while let ExprKind::Paren(i) = &self.ast()[inner].kind {
                    inner = *i;
                }
                if matches!(self.ast()[inner].kind, ExprKind::None)
                    && giving.is_some_and(|g| matches!(self.kind(g), TyKind::Optional(_)))
                {
                    self.expr_as(v, giving.unwrap());
                } else {
                    let t = self.expr(v, None);
                    let t = if t == NEVER { ERROR } else { t };
                    self.cur_fn().ret = Some(t);
                }
            }
            (None, None) => self.cur_fn().ret = Some(UNIT),
        }
    }

    fn for_stmt(&mut self, s: StmtId, binding: &BindingPattern, iter: ExprId, body: BlockId) {
        let ast = self.ast();
        let (item, source): (TyId, ForSource) = if let ExprKind::Range { start, end } = &ast[iter].kind {
            self.expr_as(*start, INT);
            self.expr_as(*end, INT);
            self.record(iter, INT, Res::None);
            (INT, ForSource::Range)
        } else {
            let t = self.expr(iter, None);
            let t = self.open(iter, t);
            match self.kind(t).clone() {
                TyKind::List { elem, .. } => (elem, ForSource::List),
                TyKind::Bytes => (U8, ForSource::Bytes),
                TyKind::Map(k, v, _) => {
                    // A name and its value that come out together keep their type (`[typed.together]`).
                    // A bare value of a bag is a `<Name>.Value`, as `.values` gives (`[settle.typed-values]`).
                    let mut v = v;
                    if let (TyKind::NameKind(d), TyKind::Entry(e)) = (self.kind(k).clone(), self.kind(v).clone())
                        && d == e
                    {
                        v = self.sema.types.intern(TyKind::NameValue(d));
                    }
                    let k = match self.kind(k).clone() {
                        TyKind::NameKind(d) if self.sema.types.has_entry(v, d) => {
                            let e = self.sema.types.intern(TyKind::Entry(d));
                            self.sema.types.intern(TyKind::TypedName(d, e))
                        }
                        _ => k,
                    };
                    (self.sema.types.tuple(vec![k, v]), ForSource::Map)
                }
                TyKind::Error | TyKind::Never => (ERROR, ForSource::List),
                other => {
                    let shown = self.show(t);
                    let sp = self.span(iter);
                    let tip = match other {
                        TyKind::Set(_) => "A set is not ordered by position: loop over `<s>.items`.",
                        TyKind::String => "Loop over its code points: `<s>.chars`.",
                        _ => "A `for` takes a list, a map, a range `0 ..< <n>` or a list of tuples.",
                    };
                    self.err(
                        sp,
                        codes::FOR_SOURCE,
                        format!("A `for` cannot loop over `{shown}`."),
                        tip,
                    );
                    (ERROR, ForSource::List)
                }
            }
        };
        self.push_frame();
        let mut locals = Vec::new();
        match binding {
            BindingPattern::Name(b) => locals.push(self.declare(&b.name, item, LocalKind::ForName, false, b.span)),
            BindingPattern::Tuple { span, items } => {
                let tys: Vec<TyId> = match self.kind(item).clone() {
                    TyKind::Tuple(ts) if ts.len() == items.len() => ts,
                    TyKind::Error => vec![ERROR; items.len()],
                    _ => {
                        let shown = self.show(item);
                        self.err(
                            *span,
                            codes::MISMATCH,
                            format!(
                                "This takes apart a tuple of {} items, but the loop gives `{shown}`.",
                                items.len()
                            ),
                            "",
                        );
                        vec![ERROR; items.len()]
                    }
                };
                for (b, t) in items.iter().zip(tys) {
                    locals.push(self.declare(&b.name, t, LocalKind::ForName, false, b.span));
                }
            }
        }
        self.cur_fn().loop_depth += 1;
        self.stmts_in_scope(body);
        self.cur_fn().loop_depth -= 1;
        self.pop_frame();
        self.set_stmt(s, StmtInfo::For { locals, source });
    }

    // ---- assignment ----

    fn assign(&mut self, op: AssignOp, target: ExprId, value: ExprId, span: Span) {
        let tspan = self.span(target);
        let tt = self.expr(target, None);
        if self.is_param_value(target) {
            self.expr(value, None);
            self.err(
                tspan,
                codes::PARAM_WRITE,
                "A param's value is the host's, so code cannot write through `.value`.".to_string(),
                "Read it into a local to change a copy: `var <x> = <param>.value`.",
            );
            return;
        }
        let mut place = tt;
        let is_map_read = matches!(self.info(target).map(|i| &i.res), Some(Res::Index(IndexKind::Map)))
            && matches!(self.ast()[target].kind, ExprKind::Index { default: None, .. });
        if is_map_read {
            if op != AssignOp::Set {
                self.expr(value, None);
                self.err(
                    tspan,
                    codes::MAP_COMPOUND,
                    "A map read is optional, so it cannot be changed in place with an operator.".to_string(),
                    "Name a default: `<m>[<k>, default: 0] += 1`.",
                );
                return;
            }
            place = self.sema.types.optional_inner(tt).unwrap_or(tt);
        }
        self.require_place(target, tspan, "this assignment");
        if place == ERROR {
            self.expr(value, None);
            return;
        }
        // A place that holds a range keeps it beside its base type: what is written must fit it
        // (`[range.into]`), as an initializer or an argument does.
        let ranged = self.range_of_expr(target).filter(|_| !is_map_read);
        if op == AssignOp::Set {
            self.expr_as(value, ranged.unwrap_or(place));
            return;
        }
        let rt = self.expr(value, Some(place));
        let rt = self.open(value, rt);
        let bop = match op {
            AssignOp::Add => BinaryOp::Add,
            AssignOp::Sub => BinaryOp::Sub,
            AssignOp::Mul => BinaryOp::Mul,
            AssignOp::Div => BinaryOp::Div,
            _ => BinaryOp::Rem,
        };
        if rt == ERROR {
            return;
        }
        let result = self.arith_type(bop, place, rt, span);
        if result != ERROR && result != place {
            self.mismatch(span, place, result);
        } else if let Some(r) = ranged
            && result != ERROR
        {
            let shown = self.show(r);
            self.err(
                span,
                codes::RANGE_PLACE,
                format!("The result of this operation is a plain number, and the place is `{shown}`."),
                "Write `<x> = (<x> + <y>).clamped()`, or convert it with an alias.",
            );
        }
    }

    /// Whether `e` is `<param>.value`, the read of a `Param<T>`'s value (`[param.id]`).
    fn is_param_value(&self, e: ExprId) -> bool {
        match &self.ast()[e].kind {
            ExprKind::Paren(i) => self.is_param_value(*i),
            ExprKind::Member { object, name, .. } if name == "value" => {
                let Some(ty) = self.info(*object).map(|i| i.ty) else {
                    return false;
                };
                match self.kind(ty) {
                    TyKind::Record(d) => {
                        self.sema.is_core(*d)
                            && matches!(decl_of(self.src, *d).head().name.as_str(), "ParamF64" | "ParamInt")
                    }
                    _ => false,
                }
            }
            _ => false,
        }
    }

    /// How to name the value `e` whose type was refused: `` `audio` `` or "this value", and
    /// ` (`Mono`, A002 above)` when the refused type is written on the same line as its local.
    fn unknown_type_of(&self, e: ExprId) -> (String, String) {
        let ExprKind::Ident(name) = &self.ast()[e].kind else {
            return ("This value".to_string(), String::new());
        };
        let shown = format!("`{name}`");
        let Some(Res::Local(id)) = self.info(e).map(|i| i.res.clone()) else {
            return (shown, String::new());
        };
        let from = self.locals[id.0 as usize].span.start;
        let text = &self.src.files[self.file.0 as usize].text;
        let found = self
            .sema
            .diags
            .iter()
            .filter(|d| d.file == self.file && d.diagnostic.code == codes::UNKNOWN_TYPE)
            .filter(|d| d.diagnostic.range.start >= from && !text[from..d.diagnostic.range.start].contains('\n'))
            .min_by_key(|d| d.diagnostic.range.start)
            .and_then(|d| d.diagnostic.message.split('`').nth(1).map(str::to_string));
        match found {
            Some(ty) => (shown, format!(" (`{ty}`, A002 above)")),
            None => (shown, String::new()),
        }
    }

    /// Whether `e` is a place that may change; reports why not.
    pub(crate) fn require_place(&mut self, e: ExprId, span: Span, what: &str) -> bool {
        let ast = self.ast();
        match &ast[e].kind {
            ExprKind::Paren(i) => self.require_place(*i, span, what),
            ExprKind::Ident(name) => match self.info(e).map(|i| i.res.clone()) {
                Some(Res::Local(id)) => {
                    let l = &self.locals[id.0 as usize];
                    let (mutable, kind) = (l.mutable || l.late_init, l.kind);
                    if self.local_is_captured(id) {
                        self.err(
                            span,
                            codes::ASSIGN_CAPTURED,
                            format!("A lambda may read `{name}` but never change it ({what})."),
                            "Return a new value instead, or pass an `inout` parameter to a named function.",
                        );
                        return false;
                    }
                    if !mutable {
                        let tip = match kind {
                            LocalKind::Param | LocalKind::LambdaParam => {
                                "A parameter is like a `let`: copy it into a `var`, or mark it `inout`."
                            }
                            LocalKind::ForName | LocalKind::PatternBinder => {
                                "A loop name or a pattern's name is a `let`: copy it into a `var`."
                            }
                            _ => "Declare it with `var` instead of `let`.",
                        };
                        self.err(
                            span,
                            codes::NOT_ASSIGNABLE,
                            format!("`{name}` cannot change, so {what} is refused."),
                            tip,
                        );
                        return false;
                    }
                    true
                }
                Some(Res::Const(_)) => {
                    self.err(
                        span,
                        codes::NOT_ASSIGNABLE,
                        format!("`{name}` is a constant."),
                        "A constant never changes.",
                    );
                    false
                }
                Some(_) => {
                    self.err(span, codes::NOT_ASSIGNABLE, format!("`{name}` is not a variable."), "");
                    false
                }
                None => false,
            },
            ExprKind::Member {
                object,
                optional: false,
                name: member,
            } => {
                let ok_res = matches!(
                    self.info(e).map(|i| &i.res),
                    Some(Res::Field(_) | Res::TupleItem(_) | Res::VecComponent(_)) | None
                );
                if !ok_res && self.info(*object).is_some_and(|o| o.ty == ERROR) {
                    // The cause is the object's type, refused already: say so, not a rule about members.
                    let (what_is, cause) = self.unknown_type_of(*object);
                    self.err(
                        span,
                        codes::NOT_ASSIGNABLE,
                        format!("{what_is} has an unknown type, so `{member}` cannot be checked{cause}."),
                        "Fix the unknown type first; this finding follows from it.",
                    );
                    return false;
                }
                if !ok_res {
                    self.err(
                        span,
                        codes::NOT_ASSIGNABLE,
                        "A computed property cannot be assigned.".to_string(),
                        "",
                    );
                    return false;
                }
                if let Some(ty) = self.info(*object).map(|i| i.ty)
                    && self.is_host_blob(ty)
                {
                    self.blob_made(span);
                    return false;
                }
                if let Some(TyKind::Record(r)) = self.info(*object).map(|i| self.sema.types.kind(i.ty).clone()) {
                    self.note_destination(r, span);
                }
                if let Some(Res::Field(i)) = self.info(e).map(|i| i.res.clone())
                    && let Some(TyKind::Record(r)) = self.info(*object).map(|o| self.sema.types.kind(o.ty).clone())
                    && let Some(DeclInfo::Record { fields }) = self.sema.info(r)
                    && fields.get(i as usize).is_some_and(|f| f.derived.is_some())
                {
                    let name = fields[i as usize].name.clone();
                    self.err(
                        span,
                        codes::PORT,
                        format!("`{name}` reads a path of the state, so {what} cannot write it."),
                        "Write the field the path ends at (`[port.out-path]`).",
                    );
                    return false;
                }
                self.require_place(*object, span, what)
            }
            ExprKind::Index { object, .. } => self.require_place(*object, span, what),
            _ => {
                self.err(
                    span,
                    codes::NOT_ASSIGNABLE,
                    format!("{what} needs a variable or a field, element or entry of one."),
                    "",
                );
                false
            }
        }
    }
}
