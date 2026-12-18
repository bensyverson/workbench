//! The LIR verifier: checks a [`Module`] against the invariants the LIR states, so the lowering
//! that made it, or a pass that rewrites it, cannot hand a backend something it cannot take. Its
//! findings are kit bugs, never the author's: whatever the author wrote that cannot lower is
//! refused earlier, by [`crate::lower`]. It reads the module alone and never panics.
//!
//! The letter is Y: A, B, E, G, H, K, L, N, P, S, V, W and X are other families' in this
//! workspace and the retired JS kit, and R (the refusals) is lowering's.

use crate::lir::*;
use crate::names::identifier_problem;
use bench_ir::SrcSpan;
use std::collections::HashSet;
use std::fmt;

/// Each code and the invariant it guards.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Rule {
    /// A node's type disagrees with its operands or its kind, or an operator or call takes types
    /// it does not.
    Y001,
    /// A vector of a size outside 2 to 4, or a component index past the vector's size.
    Y002,
    /// A variable, uniform, helper, struct, array or field that does not exist, a helper called with the wrong number
    /// of arguments, or a bare array where only a struct's field may hold one.
    Y003,
    /// A `let`, store or loop whose value has another type than what it binds, or a store to a
    /// loop's counter.
    Y004,
    /// A `break` or `continue` outside a loop.
    Y005,
    /// A helper called before it is listed, a function that calls itself, or a struct that holds one listed after it
    /// (so none holds itself).
    Y006,
    /// An identifier (a struct's or field's too) that is not legal in the target, or taken twice in its scope.
    Y007,
    /// A span whose end is before its start.
    Y008,
    /// A function that can reach its end without returning.
    Y009,
    /// A variable read outside the block that binds it, before it is bound, or bound at two sites.
    Y010,
}

impl Rule {
    pub fn code(self) -> &'static str {
        match self {
            Rule::Y001 => "Y001",
            Rule::Y002 => "Y002",
            Rule::Y003 => "Y003",
            Rule::Y004 => "Y004",
            Rule::Y005 => "Y005",
            Rule::Y006 => "Y006",
            Rule::Y007 => "Y007",
            Rule::Y008 => "Y008",
            Rule::Y009 => "Y009",
            Rule::Y010 => "Y010",
        }
    }
}

/// One broken invariant.
#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub rule: Rule,
    /// The function's index in [`Module::funcs`], or `None` for the module itself.
    pub func: Option<usize>,
    pub message: String,
    pub span: Option<SrcSpan>,
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.rule.code())?;
        if let Some(i) = self.func {
            write!(f, " in function {i}")?;
        }
        write!(f, ": {} (this is a kit bug, not the author's)", self.message)
    }
}

/// Checks `m`; an empty list means it passed.
pub fn verify(m: &Module) -> Vec<Finding> {
    let mut out = Vec::new();
    let mut taken: HashSet<&str> = HashSet::new();
    for u in &m.uniforms {
        name_check(&u.name, &mut taken, &mut out, None, "uniform");
    }
    for s in &m.structs {
        name_check(&s.name, &mut taken, &mut out, None, "struct");
    }
    for f in &m.funcs {
        name_check(&f.name, &mut taken, &mut out, None, "function");
    }
    check_types(m, &mut out);
    for (i, f) in m.funcs.iter().enumerate() {
        Checker {
            m,
            fi: i,
            f,
            out: &mut out,
            bound: HashSet::new(),
            loops: 0,
            counters: Vec::new(),
        }
        .run();
    }
    out
}

/// The module's struct and array definitions: every type a definition, uniform, variable or result names exists; a
/// struct is listed after the structs and arrays its fields hold (so none holds itself); field names are legal and
/// unique within their struct.
fn check_types(m: &Module, out: &mut Vec<Finding>) {
    let mut problem = |rule: Rule, func: Option<usize>, message: String| {
        out.push(Finding {
            rule,
            func,
            message,
            span: None,
        });
    };
    let exists = |t: GType| match t {
        GType::Struct(s) => (s.0 as usize) < m.structs.len(),
        GType::Array(a) => (a.0 as usize) < m.arrays.len(),
        _ => true,
    };
    for (i, s) in m.structs.iter().enumerate() {
        let mut names: HashSet<&str> = HashSet::new();
        for f in &s.fields {
            if let Some(why) = identifier_problem(&f.name) {
                problem(
                    Rule::Y007,
                    None,
                    format!("the field name `{}` of `{}` {why}", f.name, s.name),
                );
            }
            if !names.insert(f.name.as_str()) {
                problem(
                    Rule::Y007,
                    None,
                    format!("the field name `{}` is taken twice in `{}`", f.name, s.name),
                );
            }
            if !exists(f.ty) || matches!(f.ty, GType::Texture(_)) {
                problem(
                    Rule::Y003,
                    None,
                    format!(
                        "field `{}` of `{}` has a type that does not exist or is a texture",
                        f.name, s.name
                    ),
                );
            } else if let GType::Struct(t) = f.ty
                && t.0 as usize >= i
            {
                problem(
                    Rule::Y006,
                    None,
                    format!(
                        "`{}` holds `{}`, which is not listed before it",
                        s.name, m.structs[t.0 as usize].name
                    ),
                );
            } else if let GType::Array(a) = f.ty
                && let GType::Struct(t) = m.arrays[a.0 as usize].elem
                && t.0 as usize >= i
            {
                problem(
                    Rule::Y006,
                    None,
                    format!(
                        "`{}` holds `{}`, which is not listed before it",
                        s.name, m.structs[t.0 as usize].name
                    ),
                );
            }
        }
    }
    for (i, a) in m.arrays.iter().enumerate() {
        if !exists(a.elem) || matches!(a.elem, GType::Array(_)) {
            problem(
                Rule::Y003,
                None,
                format!("array {i} holds an element type that does not exist or is an array"),
            );
        }
        if a.len == 0 {
            problem(Rule::Y003, None, format!("array {i} has no elements"));
        }
    }
    for u in &m.uniforms {
        if !exists(u.ty) || matches!(u.ty, GType::Array(_)) {
            problem(
                Rule::Y003,
                None,
                format!("uniform `{}` has a type that does not exist or is a bare array", u.name),
            );
        }
    }
    for (fi, f) in m.funcs.iter().enumerate() {
        if !exists(f.ret)
            || matches!(f.ret, GType::Array(_) | GType::Texture(_))
            || f.vars.iter().any(|v| !exists(v.ty) || matches!(v.ty, GType::Array(_)))
        {
            problem(
                Rule::Y003,
                Some(fi),
                format!("`{}` names a type that does not exist, or holds a bare array", f.name),
            );
        }
        // a texture is a uniform's or a parameter's: never a local's, a field's or a result's
        if f.vars
            .iter()
            .enumerate()
            .any(|(i, v)| matches!(v.ty, GType::Texture(_)) && i >= f.params)
        {
            problem(
                Rule::Y001,
                Some(fi),
                format!("`{}` holds a texture in a variable past its parameters", f.name),
            );
        }
    }
}

fn name_check<'a>(
    name: &'a str,
    taken: &mut HashSet<&'a str>,
    out: &mut Vec<Finding>,
    func: Option<usize>,
    what: &str,
) {
    // A uniform's `u_` is the one emitter-owned prefix a name may carry.
    let problem = if what == "uniform" {
        match name.strip_prefix("u_") {
            Some(rest) if !rest.is_empty() => {
                identifier_problem(&format!("v_{rest}")).filter(|w| !w.contains("begins with"))
            }
            _ => Some("does not begin with u_".to_string()),
        }
    } else {
        identifier_problem(name)
    };
    if let Some(why) = problem {
        out.push(Finding {
            rule: Rule::Y007,
            func,
            message: format!("the {what} name `{name}` {why}"),
            span: None,
        });
    }
    if !taken.insert(name) {
        out.push(Finding {
            rule: Rule::Y007,
            func,
            message: format!("the name `{name}` is taken twice"),
            span: None,
        });
    }
}

struct Checker<'a> {
    m: &'a Module,
    fi: usize,
    f: &'a Func,
    out: &'a mut Vec<Finding>,
    /// Variables bound so far at any site (a second binding is Y010).
    bound: HashSet<u32>,
    loops: usize,
    /// The loop counters in scope, which a store may not change.
    counters: Vec<VarId>,
}

type Scope = HashSet<u32>;

impl Checker<'_> {
    fn report(&mut self, rule: Rule, message: String, span: Option<SrcSpan>) {
        self.out.push(Finding {
            rule,
            func: Some(self.fi),
            message,
            span,
        });
    }

    fn span(&mut self, span: SrcSpan) {
        if span.range.start > span.range.end {
            self.report(
                Rule::Y008,
                format!("a span that ends before it starts ({span})"),
                Some(span),
            );
        }
    }

    fn run(mut self) {
        let f = self.f;
        self.span(f.span);
        if f.params > f.vars.len() {
            self.report(Rule::Y003, "more parameters than variables".into(), None);
            return;
        }
        let mut names: HashSet<&str> = self.m.funcs.iter().map(|g| g.name.as_str()).collect();
        names.extend(self.m.uniforms.iter().map(|u| u.name.as_str()));
        for v in &f.vars {
            name_check(&v.name, &mut names, self.out, Some(self.fi), "variable");
        }
        let mut scope: Scope = (0..f.params as u32).collect();
        self.bound.extend(scope.iter().copied());
        self.block(&f.body, &mut scope);
        if !terminates(&f.body) {
            self.report(
                Rule::Y009,
                format!("`{}` can reach its end without returning", f.name),
                Some(f.span),
            );
        }
    }

    fn block(&mut self, stmts: &[Stmt], outer: &mut Scope) {
        let mut scope = outer.clone();
        for s in stmts {
            self.stmt(s, &mut scope);
        }
    }

    fn var_ty(&mut self, v: VarId, span: SrcSpan) -> Option<GType> {
        match self.f.vars.get(v.0 as usize) {
            Some(var) => Some(var.ty),
            None => {
                self.report(Rule::Y003, format!("variable {} does not exist", v.0), Some(span));
                None
            }
        }
    }

    /// The element type of a list's items, or a finding and `None`: the variable is the list and the
    /// items are the array (the list struct's second field).
    fn list_elem(&mut self, t: GType, span: SrcSpan) -> Option<GType> {
        let GType::Struct(id) = t else {
            self.report(
                Rule::Y001,
                format!("an index store to a {}", self.m.show(t)),
                Some(span),
            );
            return None;
        };
        let Some(d) = self.m.structs.get(id.0 as usize) else {
            self.report(Rule::Y003, format!("struct {} does not exist", id.0), Some(span));
            return None;
        };
        if d.kind != StructKind::List {
            self.report(
                Rule::Y001,
                format!("an index store to a {}", self.m.show(t)),
                Some(span),
            );
            return None;
        }
        match d.fields.get(1).map(|f| f.ty) {
            Some(GType::Array(a)) => match self.m.arrays.get(a.0 as usize) {
                Some(def) => Some(def.elem),
                None => {
                    self.report(Rule::Y003, format!("array {} does not exist", a.0), Some(span));
                    None
                }
            },
            _ => {
                self.report(Rule::Y001, "a list whose items are not an array".into(), Some(span));
                None
            }
        }
    }

    /// The type of field `i` of struct type `t`; a struct that has no such field is Y003, a non-struct Y001.
    fn field_ty(&mut self, t: GType, i: u32, span: SrcSpan) -> Option<GType> {
        let GType::Struct(id) = t else {
            self.report(Rule::Y001, format!("a field of a {}", self.m.show(t)), Some(span));
            return None;
        };
        let def = self.m.structs.get(id.0 as usize);
        match def.and_then(|d| d.fields.get(i as usize)) {
            Some(f) => Some(f.ty),
            None => {
                self.report(
                    Rule::Y003,
                    format!("field {i} of {} does not exist", self.m.show(t)),
                    Some(span),
                );
                None
            }
        }
    }

    fn bind(&mut self, v: VarId, scope: &mut Scope, span: SrcSpan) {
        if !self.bound.insert(v.0) {
            self.report(
                Rule::Y010,
                format!("variable {} is bound at two sites", v.0),
                Some(span),
            );
        }
        scope.insert(v.0);
    }

    fn stmt(&mut self, s: &Stmt, scope: &mut Scope) {
        self.span(s.span);
        match &s.kind {
            StmtKind::Let(v, value) => {
                let want = self.var_ty(*v, s.span);
                if let Some(e) = value {
                    self.expr(e, scope);
                    if want.is_some_and(|w| w != e.ty) {
                        self.report(
                            Rule::Y004,
                            format!(
                                "a `let` of {} holds a {}",
                                want.map_or("?".into(), GType::show),
                                e.ty.show()
                            ),
                            Some(s.span),
                        );
                    }
                }
                self.bind(*v, scope, s.span);
            }
            StmtKind::Set {
                var,
                index,
                fields,
                comp,
                value,
            } => {
                self.expr(value, scope);
                if self.counters.contains(var) {
                    self.report(Rule::Y004, "a store changes a loop's counter".into(), Some(s.span));
                }
                if !scope.contains(&var.0) && self.f.vars.get(var.0 as usize).is_some() {
                    self.report(
                        Rule::Y010,
                        format!("variable {} is stored to outside its scope", var.0),
                        Some(s.span),
                    );
                }
                let Some(vt0) = self.var_ty(*var, s.span) else {
                    return;
                };
                let mut vt = vt0;
                if let Some(i) = index {
                    self.expr(i, scope);
                    // A store into a list item walks as an `Index` read does: the variable is the list and
                    // the index an `i32`.
                    match self.list_elem(vt0, s.span) {
                        Some(t) => vt = t,
                        None => return,
                    }
                    if i.ty != GType::I32 {
                        self.report(
                            Rule::Y001,
                            format!("an index of {} on a list's items", i.ty.show()),
                            Some(s.span),
                        );
                    }
                }
                for i in fields {
                    match self.field_ty(vt, *i, s.span) {
                        Some(t) => vt = t,
                        None => return,
                    }
                }
                let want = match (comp, vt) {
                    (None, t) => t,
                    (Some(i), GType::Vec(n)) => {
                        if *i >= n {
                            self.report(Rule::Y002, format!("component {i} of a vec{n}f"), Some(s.span));
                        }
                        GType::F32
                    }
                    (Some(_), t) => {
                        self.report(
                            Rule::Y002,
                            format!("a component store to a {}", self.m.show(t)),
                            Some(s.span),
                        );
                        return;
                    }
                };
                if want != value.ty {
                    self.report(
                        Rule::Y004,
                        format!("a store of {} to a {}", self.m.show(value.ty), self.m.show(want)),
                        Some(s.span),
                    );
                }
            }
            StmtKind::If { cond, then, els } => {
                self.expr(cond, scope);
                if cond.ty != GType::Bool {
                    self.report(Rule::Y001, format!("an `if` on a {}", cond.ty.show()), Some(s.span));
                }
                self.block(then, scope);
                self.block(els, scope);
            }
            StmtKind::For { var, start, end, body } => {
                self.expr(start, scope);
                self.expr(end, scope);
                let vt = self.var_ty(*var, s.span);
                if let Some(t) = vt
                    && (!t.is_int() || start.ty != t || end.ty != t)
                {
                    self.report(
                        Rule::Y001,
                        format!(
                            "a loop over {} from {} to {}; the counter and bounds must be one i32 or u32",
                            t.show(),
                            start.ty.show(),
                            end.ty.show()
                        ),
                        Some(s.span),
                    );
                }
                let mut inner = scope.clone();
                self.bind(*var, &mut inner, s.span);
                self.loops += 1;
                self.counters.push(*var);
                self.block(body, &mut inner);
                self.counters.pop();
                self.loops -= 1;
            }
            StmtKind::Break | StmtKind::Continue => {
                if self.loops == 0 {
                    self.report(
                        Rule::Y005,
                        "a `break` or `continue` outside a loop".into(),
                        Some(s.span),
                    );
                }
            }
            StmtKind::Return(e) => {
                self.expr(e, scope);
                if e.ty != self.f.ret {
                    self.report(
                        Rule::Y001,
                        format!(
                            "`{}` returns a {} and a {} is declared",
                            self.f.name,
                            e.ty.show(),
                            self.f.ret.show()
                        ),
                        Some(s.span),
                    );
                }
            }
        }
    }

    fn expr(&mut self, e: &Expr, scope: &Scope) {
        self.span(e.span);
        use ExprKind::*;
        let ok = match &e.kind {
            F32(_) => e.ty == GType::F32,
            I32(_) => e.ty == GType::I32,
            U32(_) => e.ty == GType::U32,
            Bool(_) => e.ty == GType::Bool,
            Var(v) => match self.f.vars.get(v.0 as usize) {
                None => {
                    self.report(Rule::Y003, format!("variable {} does not exist", v.0), Some(e.span));
                    true
                }
                Some(var) => {
                    if !scope.contains(&v.0) {
                        self.report(
                            Rule::Y010,
                            format!("variable `{}` is read outside the block that binds it", var.name),
                            Some(e.span),
                        );
                    }
                    var.ty == e.ty
                }
            },
            Uniform(u) => match self.m.uniforms.get(u.0 as usize) {
                None => {
                    self.report(Rule::Y003, format!("uniform {} does not exist", u.0), Some(e.span));
                    true
                }
                Some(un) => un.ty == e.ty,
            },
            Unary(op, a) => {
                self.expr(a, scope);
                match op {
                    UnOp::Neg => (a.ty == GType::F32 || a.ty.is_vec()) && e.ty == a.ty,
                    UnOp::Not => a.ty == GType::Bool && e.ty == GType::Bool,
                    UnOp::BitNot => a.ty.is_int() && e.ty == a.ty,
                }
            }
            Binary(op, a, b) => {
                self.expr(a, scope);
                self.expr(b, scope);
                binary_type(*op, a.ty, b.ty) == Some(e.ty)
            }
            Select(c, a, b) => {
                self.expr(c, scope);
                self.expr(a, scope);
                self.expr(b, scope);
                c.ty == GType::Bool && a.ty == b.ty && e.ty == a.ty
            }
            Convert(a) => {
                self.expr(a, scope);
                a.ty.is_int() && e.ty == GType::F32
            }
            ToInt(a) => {
                self.expr(a, scope);
                (a.ty == GType::F32 || a.ty.is_int()) && e.ty.is_int()
            }
            Call(b, args) => {
                for a in args {
                    self.expr(a, scope);
                }
                let types: Vec<GType> = args.iter().map(|a| a.ty).collect();
                b.signature(&types) == Some(e.ty)
            }
            Helper(i, args) => {
                for a in args {
                    self.expr(a, scope);
                }
                match self.m.funcs.get(*i) {
                    None => {
                        self.report(Rule::Y003, format!("helper {i} does not exist"), Some(e.span));
                        true
                    }
                    Some(g) => {
                        if *i >= self.fi {
                            self.report(
                                Rule::Y006,
                                format!("`{}` calls `{}`, which is not listed before it", self.f.name, g.name),
                                Some(e.span),
                            );
                        }
                        if g.params != args.len() {
                            self.report(
                                Rule::Y003,
                                format!("`{}` takes {} arguments, not {}", g.name, g.params, args.len()),
                                Some(e.span),
                            );
                            true
                        } else {
                            let same = args.iter().zip(&g.vars).all(|(a, p)| a.ty == p.ty);
                            same && e.ty == g.ret
                        }
                    }
                }
            }
            Vector(items) => {
                for a in items {
                    self.expr(a, scope);
                }
                if !(2..=4).contains(&items.len()) {
                    self.report(
                        Rule::Y002,
                        format!("a vector of {} components", items.len()),
                        Some(e.span),
                    );
                    true
                } else {
                    items.iter().all(|a| a.ty == GType::F32) && e.ty == GType::Vec(items.len() as u8)
                }
            }
            Swizzle(a, i) => {
                self.expr(a, scope);
                match a.ty {
                    GType::Vec(n) => {
                        if *i >= n {
                            self.report(Rule::Y002, format!("component {i} of a vec{n}f"), Some(e.span));
                        }
                        e.ty == GType::F32
                    }
                    _ => false,
                }
            }
            Field(a, i) => {
                self.expr(a, scope);
                match self.field_ty(a.ty, *i, e.span) {
                    Some(t) => t == e.ty,
                    None => true,
                }
            }
            Index(a, i) => {
                self.expr(a, scope);
                self.expr(i, scope);
                match a.ty {
                    GType::Array(id) => match self.m.arrays.get(id.0 as usize) {
                        Some(d) => i.ty == GType::I32 && d.elem == e.ty,
                        None => {
                            self.report(Rule::Y003, format!("array {} does not exist", id.0), Some(e.span));
                            true
                        }
                    },
                    _ => false,
                }
            }
            MakeStruct(items) => {
                for a in items {
                    self.expr(a, scope);
                }
                match e.ty {
                    GType::Struct(id) => match self.m.structs.get(id.0 as usize) {
                        Some(d) => {
                            d.fields.len() == items.len() && d.fields.iter().zip(items).all(|(f, a)| f.ty == a.ty)
                        }
                        None => {
                            self.report(Rule::Y003, format!("struct {} does not exist", id.0), Some(e.span));
                            true
                        }
                    },
                    _ => false,
                }
            }
            MakeArray(items) => {
                for a in items {
                    self.expr(a, scope);
                }
                match e.ty {
                    GType::Array(id) => match self.m.arrays.get(id.0 as usize) {
                        Some(d) => d.len as usize == items.len() && items.iter().all(|a| a.ty == d.elem),
                        None => {
                            self.report(Rule::Y003, format!("array {} does not exist", id.0), Some(e.span));
                            true
                        }
                    },
                    _ => false,
                }
            }
            Zero => true,
            DataWord(t, i) => {
                self.expr(t, scope);
                self.expr(i, scope);
                matches!(t.ty, GType::Texture(TexFormat::Rgba32UI)) && i.ty == GType::I32 && e.ty == GType::U32
            }
            Bits(a) => {
                self.expr(a, scope);
                a.ty == GType::U32 && matches!(e.ty, GType::F32 | GType::I32)
            }
            TexelFetch(t, c) => {
                self.expr(t, scope);
                // the coordinate is the one vector of ints the LIR has (an `ivec2` the emitter spells
                // from its two `int` items): its items are walked, the vector is not a float one
                let coord = match &c.kind {
                    Vector(items) if items.len() == 2 && items.iter().all(|a| a.ty == GType::I32) => {
                        for a in items {
                            self.expr(a, scope);
                        }
                        true
                    }
                    _ => {
                        self.expr(c, scope);
                        false
                    }
                };
                matches!(t.ty, GType::Texture(TexFormat::Rgba8)) && e.ty == GType::Vec(4) && coord
            }
            TextureSize(t) => {
                self.expr(t, scope);
                t.ty.is_texture() && e.ty == GType::Vec(2)
            }
        };
        if let Vector(_) = e.kind
            && let GType::Vec(n) = e.ty
            && !(2..=4).contains(&n)
        {
            self.report(Rule::Y002, format!("a vector of {n} components"), Some(e.span));
        }
        if !ok {
            self.report(
                Rule::Y001,
                format!("a node's type {} disagrees with its operands or kind", e.ty.show()),
                Some(e.span),
            );
        }
    }
}

/// What `op` gives for these operand types, or `None` when it takes none like them.
pub fn binary_type(op: BinOp, a: GType, b: GType) -> Option<GType> {
    use BinOp::*;
    use GType::*;
    match op {
        Add | Sub => match (a, b) {
            (F32, F32) => Some(F32),
            (Vec(n), Vec(m)) if n == m => Some(Vec(n)),
            _ => None,
        },
        Mul | Div => match (a, b) {
            (F32, F32) => Some(F32),
            (Vec(n), Vec(m)) if n == m => Some(Vec(n)),
            (Vec(n), F32) => Some(Vec(n)),
            _ => None,
        },
        DivI | RemI | AddW | SubW | MulW | BitAnd | BitOr | BitXor => (a == b && a.is_int()).then_some(a),
        And | Or => (a == Bool && b == Bool).then_some(Bool),
        Lt | Le | Gt | Ge => (a == b && matches!(a, F32 | I32 | U32)).then_some(Bool),
        Eq | Ne => (a == b && !a.is_aggregate()).then_some(Bool),
        Shl | Shr => (a.is_int() && b == I32).then_some(a),
    }
}

/// True when every way through `stmts` ends in a `return`.
fn terminates(stmts: &[Stmt]) -> bool {
    stmts.iter().any(|s| match &s.kind {
        StmtKind::Return(_) => true,
        StmtKind::If { then, els, .. } => terminates(then) && terminates(els),
        _ => false,
    })
}
