//! The printer: the text goldens compare. It is for people and tests, deterministic, and it never
//! panics or loops on a malformed program (a bad id prints as `e?<n>`, a cycle ends in `...`), so
//! a verifier finding can be shown beside the program that caused it. Like the verifier it walks
//! with explicit stacks.
//!
//! ```text
//! fn f1 risky(l0) -> i32 fails string counted
//!   local l0 x: i32 @0:5..6
//!   body {
//!     if cmp.lt(l0, 0) {
//!       fail "negative"
//!     }
//!     return l0
//!   }
//! ```

use crate::ir::*;
use crate::span::SrcSpan;
use crate::types::Ty;
use std::cell::RefCell;
use std::fmt::Write;

#[derive(Clone, Copy, Debug, Default)]
pub struct PrintOptions {
    /// Also write each expression's span, as `@<file>:<start>..<end>` right after it.
    pub expr_spans: bool,
}

pub fn print_program(p: &Program) -> String {
    print_program_with(p, &PrintOptions::default())
}

pub fn print_program_with(p: &Program, opts: &PrintOptions) -> String {
    let mut out = String::new();
    out.push_str("files\n");
    for (i, f) in p.files.iter().enumerate() {
        let _ = writeln!(out, "  {i} {f}");
    }
    out.push_str("types\n");
    for (id, ty) in p.types.iter() {
        let _ = writeln!(out, "  t{} = {}", id.0, type_def(p, id, ty));
    }
    out.push_str("consts\n");
    for (i, c) in p.consts.iter().enumerate() {
        let _ = writeln!(
            out,
            "  c{i} {}: {} = {}",
            c.name,
            p.types.show(c.ty),
            c.value
                .as_ref()
                .map_or_else(|| "<traps>".to_string(), |v| value(v, Mask::None))
        );
    }
    if !p.params.is_empty() {
        out.push_str("params\n");
        for d in &p.params {
            let _ = writeln!(out, "  param#{} = c{}", d.id.0, d.konst.0);
        }
    }
    out.push_str("entries\n");
    for (name, f) in &p.entries {
        let _ = writeln!(out, "  {name} = f{}", f.0);
    }
    for (i, defaults) in p.entry_defaults.iter().enumerate() {
        let Some((name, _)) = p.entries.get(i) else {
            continue;
        };
        for (j, d) in defaults.iter().enumerate() {
            if let Some(d) = d {
                let _ = writeln!(out, "  {name} default {j} = f{}", d.0);
            }
        }
    }
    for (i, f) in p.funcs.iter().enumerate() {
        out.push('\n');
        function(p, FuncId(i as u32), f, opts, None, &mut out);
    }
    out
}

pub(crate) fn type_def(p: &Program, id: crate::types::TypeId, ty: &Ty) -> String {
    let fields = |fs: &[crate::types::Field]| {
        fs.iter()
            .map(|f| format!("{}: {}", f.name, p.types.show(f.ty)))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let cases = |cs: &[crate::types::Case]| {
        cs.iter()
            .map(|c| {
                if c.fields.is_empty() {
                    c.name.clone()
                } else {
                    format!("{}({})", c.name, fields(&c.fields))
                }
            })
            .collect::<Vec<_>>()
            .join(", ")
    };
    match ty {
        Ty::Record { name, fields: fs, .. } => format!("record {name} {{ {} }}", fields(fs)),
        Ty::Enum { name, members, .. } => format!("enum {name} {{ {} }}", members.join(", ")),
        Ty::Union { name, cases: cs, .. } => format!("union {name} {{ {} }}", cases(cs)),
        Ty::Closures { site, ord, cases: cs } => {
            format!("{} {{ {} }}", crate::types::closures_name(*site, *ord), cases(cs))
        }
        _ => p.types.show(id),
    }
}

/// Which of a value's params' build-time values its text leaves out (as `?`).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mask {
    None,
    /// Each param reference's copy's value.
    Refs,
    /// A param's own constant (a `Param` record, its value first) and every reference's.
    ParamConst,
}

/// A constant's text, built with an explicit stack so a deeply nested value cannot overflow.
pub(crate) fn value(v: &Value, mask: Mask) -> String {
    enum Item<'a> {
        Val(&'a Value),
        Text(&'static str),
    }
    fn vals(xs: &[Value]) -> Vec<Item<'_>> {
        xs.iter().map(Item::Val).collect()
    }
    /// Pushes `open`, the items separated by `, `, then `close`, in reverse for the stack.
    fn seq<'a>(stack: &mut Vec<Item<'a>>, open: Option<&'static str>, items: Vec<Item<'a>>, close: &'static str) {
        stack.push(Item::Text(close));
        for (i, it) in items.into_iter().enumerate().rev() {
            stack.push(it);
            if i > 0 {
                stack.push(Item::Text(", "));
            }
        }
        if let Some(o) = open {
            stack.push(Item::Text(o));
        }
    }
    /// A `Param` record with its value (the first field) left out.
    fn masked<'a>(stack: &mut Vec<Item<'a>>, x: &'a Value) {
        match x {
            Value::Record(xs) if !xs.is_empty() => {
                let items = std::iter::once(Item::Text("?"))
                    .chain(xs[1..].iter().map(Item::Val))
                    .collect();
                seq(stack, Some("record("), items, ")");
            }
            other => stack.push(Item::Val(other)),
        }
    }
    let mut out = String::new();
    let mut stack = Vec::new();
    if mask == Mask::ParamConst {
        masked(&mut stack, v);
    } else {
        stack.push(Item::Val(v));
    }
    while let Some(item) = stack.pop() {
        let v = match item {
            Item::Text(t) => {
                out.push_str(t);
                continue;
            }
            Item::Val(v) => v,
        };
        match v {
            Value::Bool(b) => out.push_str(&b.to_string()),
            Value::Int(n) => out.push_str(&n.to_string()),
            Value::F64(x) => {
                let _ = write!(out, "{x:?}");
            }
            Value::F32(x) => {
                let _ = write!(out, "{x:?}f32");
            }
            Value::Char(c) => {
                let _ = write!(out, "{c:?}");
            }
            Value::Str(s) => {
                let _ = write!(out, "{s:?}");
            }
            Value::Bytes(bs) => {
                let _ = write!(out, "bytes{bs:?}");
            }
            Value::Vec(cs) => {
                let _ = write!(out, "vec{cs:?}");
            }
            Value::List(xs) => seq(&mut stack, Some("["), vals(xs), "]"),
            Value::Tuple(xs) => seq(&mut stack, Some("("), vals(xs), ")"),
            Value::Map(es) => {
                // Each entry is `key: value`; the separator goes between entries.
                stack.push(Item::Text("}"));
                for (i, (k, x)) in es.iter().enumerate().rev() {
                    stack.push(Item::Val(x));
                    stack.push(Item::Text(": "));
                    stack.push(Item::Val(k));
                    if i > 0 {
                        stack.push(Item::Text(", "));
                    }
                }
                stack.push(Item::Text("{"));
            }
            Value::Set(xs) => seq(&mut stack, Some("set["), vals(xs), "]"),
            Value::None => out.push_str("none"),
            Value::Some(x) => {
                stack.push(Item::Text(")"));
                stack.push(Item::Val(x));
                stack.push(Item::Text("some("));
            }
            Value::Record(xs) => seq(&mut stack, Some("record("), vals(xs), ")"),
            Value::Enum(i) => {
                let _ = write!(out, "member {i}");
            }
            Value::Case(i, xs) => {
                let _ = write!(out, "case {i}(");
                seq(&mut stack, None, vals(xs), ")");
            }
            Value::Param(id, x) => {
                let _ = write!(out, "param#{}(", id.0);
                stack.push(Item::Text(")"));
                if mask == Mask::None {
                    stack.push(Item::Val(x));
                } else {
                    masked(&mut stack, x);
                }
            }
        }
    }
    out
}

fn place(pl: &Place, shape: Option<&RefCell<Vec<SrcSpan>>>) -> String {
    let mut s = format!("l{}", pl.local.0);
    if let (Some(spans), Some(at)) = (shape, pl.span) {
        spans.borrow_mut().push(at);
        s.push('@');
    }
    for step in &pl.path {
        match step {
            Step::Field(i) => {
                let _ = write!(s, ".f{i}");
            }
            Step::Item(i) => {
                let _ = write!(s, ".{i}");
            }
            Step::Comp(i) => {
                let _ = write!(s, ".c{i}");
            }
            Step::Index(l) => {
                let _ = write!(s, "[l{}]", l.0);
            }
            Step::Entry(key) => {
                let _ = write!(s, "[l{}]", key.0);
            }
            Step::Unwrap => s.push_str(".!"),
        }
    }
    s
}

/// A piece of an expression's text: written, or an expression still to expand.
enum Piece {
    Text(String),
    Expr(ExprId),
}

struct Printer<'a> {
    p: &'a Program,
    f: &'a Function,
    opts: &'a PrintOptions,
    /// A shape's print (`print_shape`): each span goes here and a `@` in the text, and a param's
    /// build-time value is left out.
    shape: Option<&'a RefCell<Vec<SrcSpan>>>,
}

impl Printer<'_> {
    /// A span's text: itself, or in a shape's print `@`, the span kept aside.
    fn span(&self, at: SrcSpan) -> String {
        match self.shape {
            Some(spans) => {
                spans.borrow_mut().push(at);
                "@".into()
            }
            None => at.to_string(),
        }
    }

    fn place(&self, pl: &Place) -> String {
        place(pl, self.shape)
    }

    fn value(&self, v: &Value) -> String {
        value(v, if self.shape.is_some() { Mask::Refs } else { Mask::None })
    }

    /// An expression's text, built with an explicit stack. The number of nodes expanded is capped
    /// at the arena's size, so a cycle or a shared node ends in `...` and not a hang.
    fn expr(&self, root: ExprId) -> String {
        let mut out = String::new();
        let mut budget = self.f.exprs.len() + 1;
        let mut stack = vec![Piece::Expr(root)];
        while let Some(piece) = stack.pop() {
            match piece {
                Piece::Text(t) => out.push_str(&t),
                Piece::Expr(id) => {
                    let Some(e) = self.f.expr(id) else {
                        let _ = write!(out, "e?{}", id.0);
                        continue;
                    };
                    if budget == 0 {
                        out.push_str("...");
                        continue;
                    }
                    budget -= 1;
                    let mut pieces = self.pieces(e);
                    if self.shape.is_some() || self.opts.expr_spans {
                        pieces.push(Piece::Text(self.span(e.span)));
                    }
                    stack.extend(pieces.into_iter().rev());
                }
            }
        }
        out
    }

    /// `head(child, child)`, or just `head` for a leaf.
    fn pieces(&self, e: &Expr) -> Vec<Piece> {
        let ty = |t| self.p.types.show(t);
        let (head, kids): (String, Vec<Piece>) = match &e.kind {
            ExprKind::Lit(v) => (format!("{}:{}", self.value(v), ty(e.ty)), vec![]),
            ExprKind::Const(c) => (format!("c{}", c.0), vec![]),
            ExprKind::Local(l) => (format!("l{}", l.0), vec![]),
            ExprKind::Read(pl) => (format!("read {}", self.place(pl)), vec![]),
            ExprKind::KeyMissing { place: pl, key } => (format!("missing {} key l{}", self.place(pl), key.0), vec![]),
            ExprKind::Int { op, ity, a, b } => (
                format!("int.{}.{}", op.name(), ity.name()),
                [Some(*a), *b].into_iter().flatten().map(Piece::Expr).collect(),
            ),
            ExprKind::Float { op, fty, a, b } => (
                format!("float.{}.{}", op.name(), fty.name()),
                [Some(*a), *b].into_iter().flatten().map(Piece::Expr).collect(),
            ),
            ExprKind::Vector { op, vty, args } => (
                format!(
                    "vec.{}.{}",
                    op.name(),
                    ty_vec(vty.n, vty.of == crate::types::FloatTy::F32)
                ),
                args.iter().map(|a| Piece::Expr(*a)).collect(),
            ),
            ExprKind::Cmp { op, a, b } => (format!("cmp.{}", op.name()), vec![Piece::Expr(*a), Piece::Expr(*b)]),
            ExprKind::CmpNum { op, a, b } => (format!("cmpnum.{}", op.name()), vec![Piece::Expr(*a), Piece::Expr(*b)]),
            ExprKind::Eq(a, b) => ("eq".into(), vec![Piece::Expr(*a), Piece::Expr(*b)]),
            ExprKind::Ne(a, b) => ("ne".into(), vec![Piece::Expr(*a), Piece::Expr(*b)]),
            ExprKind::And(a, b) => ("and".into(), vec![Piece::Expr(*a), Piece::Expr(*b)]),
            ExprKind::Or(a, b) => ("or".into(), vec![Piece::Expr(*a), Piece::Expr(*b)]),
            ExprKind::Not(a) => ("not".into(), vec![Piece::Expr(*a)]),
            ExprKind::Clamp { a, lo, hi } => (format!("clamp {lo} ..= {hi}"), vec![Piece::Expr(*a)]),
            ExprKind::Select { cond, a, b } => (
                "select".into(),
                vec![Piece::Expr(*cond), Piece::Expr(*a), Piece::Expr(*b)],
            ),
            ExprKind::Convert { kind, a } => (
                format!("convert.{} to {}", kind.name(), ty(e.ty)),
                vec![Piece::Expr(*a)],
            ),
            ExprKind::Wrap(a) => ("wrap".into(), vec![Piece::Expr(*a)]),
            ExprKind::None => (format!("none {}", ty(e.ty)), vec![]),
            ExprKind::IsNone(a) => ("isnone".into(), vec![Piece::Expr(*a)]),
            ExprKind::Unwrap(a) => ("unwrap".into(), vec![Piece::Expr(*a)]),
            ExprKind::Make { fields } => (
                format!("make {}", ty(e.ty)),
                fields.iter().map(|a| Piece::Expr(*a)).collect(),
            ),
            ExprKind::MakeCase { case, fields } => (
                format!("makecase {}.{case}", ty(e.ty)),
                fields.iter().map(|a| Piece::Expr(*a)).collect(),
            ),
            ExprKind::Member(i) => (format!("member {}.{i}", ty(e.ty)), vec![]),
            ExprKind::MakeTuple(xs) => ("tuple".into(), xs.iter().map(|a| Piece::Expr(*a)).collect()),
            ExprKind::MakeVec(xs) => (
                format!("makevec {}", ty(e.ty)),
                xs.iter().map(|a| Piece::Expr(*a)).collect(),
            ),
            ExprKind::MakeList(xs) => (
                format!("makelist {}", ty(e.ty)),
                xs.iter().map(|a| Piece::Expr(*a)).collect(),
            ),
            ExprKind::MakeSet(xs) => ("makeset".into(), xs.iter().map(|a| Piece::Expr(*a)).collect()),
            ExprKind::MakeMap(es) => (
                "makemap".into(),
                es.iter()
                    .flat_map(|(k, v)| [Piece::Expr(*k), Piece::Expr(*v)])
                    .collect(),
            ),
            ExprKind::Field(a, i) => (format!("field.{i}"), vec![Piece::Expr(*a)]),
            ExprKind::Item(a, i) => (format!("item.{i}"), vec![Piece::Expr(*a)]),
            ExprKind::Comp(a, i) => (format!("comp.{i}"), vec![Piece::Expr(*a)]),
            ExprKind::Index(a, i) => ("index".into(), vec![Piece::Expr(*a), Piece::Expr(*i)]),
            ExprKind::IsCase(a, c) => (format!("iscase.{c}"), vec![Piece::Expr(*a)]),
            ExprKind::Retype(a) => (format!("retype to {}", ty(e.ty)), vec![Piece::Expr(*a)]),
            ExprKind::Call { func, args } => (
                format!("call f{}", func.0),
                args.iter()
                    .map(|a| match a {
                        Arg::Value(e) => Piece::Expr(*e),
                        Arg::Place(pl) => Piece::Text(format!("&{}", self.place(pl))),
                    })
                    .collect(),
            ),
            ExprKind::Prim { op, args } => (format!("prim {}", op.0), args.iter().map(|a| Piece::Expr(*a)).collect()),
        };
        // Built values print their result type after the arguments, as a literal does.
        let typed = matches!(
            e.kind,
            ExprKind::MakeSet(_) | ExprKind::MakeMap(_) | ExprKind::MakeTuple(_) | ExprKind::Prim { .. }
        );
        let mut pieces = vec![Piece::Text(head)];
        if !kids.is_empty() {
            pieces.push(Piece::Text("(".into()));
            for (i, k) in kids.into_iter().enumerate() {
                if i > 0 {
                    pieces.push(Piece::Text(", ".into()));
                }
                pieces.push(k);
            }
            pieces.push(Piece::Text(")".into()));
        }
        if typed {
            pieces.push(Piece::Text(format!(":{}", ty(e.ty))));
        }
        pieces
    }
}

fn ty_vec(n: u8, f32_: bool) -> String {
    format!("vec{n}{}", if f32_ { "f" } else { "" })
}

/// What the statement walk has left to write.
enum Out {
    Line(usize, String),
    Stmt(StmtId, usize),
    Block(BlockId, usize),
}

pub(crate) fn function(
    p: &Program,
    id: FuncId,
    f: &Function,
    opts: &PrintOptions,
    shape: Option<&RefCell<Vec<SrcSpan>>>,
    out: &mut String,
) {
    let pr = Printer { p, f, opts, shape };
    let params: Vec<String> = f
        .params
        .iter()
        .map(|a| match a.mode {
            ParamMode::Value => format!("l{}", a.local.0),
            ParamMode::Inout => format!("inout l{}", a.local.0),
        })
        .collect();
    let _ = write!(
        out,
        "fn f{} {}({}) -> {}",
        id.0,
        f.name,
        params.join(", "),
        p.types.show(f.result)
    );
    if let Some(fails) = f.fails {
        let _ = write!(out, " fails {}", p.types.show(fails));
    }
    out.push_str(if f.counted { " counted" } else { " uncounted" });
    out.push_str(if f.core { " core\n" } else { "\n" });
    for (i, l) in f.locals.iter().enumerate() {
        let _ = writeln!(
            out,
            "  local l{i} {}: {} {}",
            l.name,
            p.types.show(l.ty),
            pr.span(l.span)
        );
    }
    out.push_str("  body {\n");
    let mut budget = 2 * (f.stmts.len() + f.blocks.len()) + 16;
    let mut work = vec![Out::Block(f.body, 4)];
    while let Some(w) = work.pop() {
        match w {
            Out::Line(n, text) => {
                let _ = writeln!(out, "{:n$}{text}", "");
            }
            Out::Block(b, n) => {
                if budget == 0 {
                    let _ = writeln!(out, "{:n$}...", "");
                    continue;
                }
                budget -= 1;
                match f.block(b) {
                    None => {
                        let _ = writeln!(out, "{:n$}b?{}", "", b.0);
                    }
                    Some(stmts) => {
                        for s in stmts.iter().rev() {
                            work.push(Out::Stmt(*s, n));
                        }
                    }
                }
            }
            Out::Stmt(s, n) => {
                if budget == 0 {
                    let _ = writeln!(out, "{:n$}...", "");
                    continue;
                }
                budget -= 1;
                match f.stmt(s) {
                    None => {
                        let _ = writeln!(out, "{:n$}s?{}", "", s.0);
                    }
                    Some(st) => stmt(&pr, st, n, &mut work),
                }
            }
        }
    }
    out.push_str("  }\n");
}

/// Pushes what a statement prints, in reverse (the stack pops the first line first).
fn stmt(pr: &Printer, st: &Stmt, n: usize, work: &mut Vec<Out>) {
    let at = format!(" {}", pr.span(st.span));
    let line = |text: String| Out::Line(n, text);
    // Lines and blocks in reading order; reversed onto the stack at the end.
    let mut seq: Vec<Out> = Vec::new();
    let e = |id: &ExprId| pr.expr(*id);
    match &st.kind {
        StmtKind::Let(l, x) => seq.push(line(format!("let l{} = {}{at}", l.0, e(x)))),
        StmtKind::Set(pl, x) => seq.push(line(format!("set {} = {}{at}", pr.place(pl), e(x)))),
        StmtKind::Change {
            place: pl,
            op,
            args,
            dst,
        } => {
            let args: Vec<String> = args.iter().map(e).collect();
            let dst = dst.map(|d| format!(" -> l{}", d.0)).unwrap_or_default();
            seq.push(line(format!(
                "change {}.{}({}){dst}{at}",
                pr.place(pl),
                op.name(),
                args.join(", ")
            )));
        }
        StmtKind::Eval(x) => seq.push(line(format!("eval {}{at}", e(x)))),
        StmtKind::If { cond, then, els } => {
            seq.push(line(format!("if {} {{{at}", e(cond))));
            seq.push(Out::Block(*then, n + 2));
            let else_empty = pr.f.block(*els).is_some_and(|b| b.is_empty());
            if else_empty {
                seq.push(line("}".into()));
            } else {
                seq.push(line("} else {".into()));
                seq.push(Out::Block(*els, n + 2));
                seq.push(line("}".into()));
            }
        }
        StmtKind::Switch { on, arms, default } => {
            seq.push(line(format!("switch {} {{{at}", e(on))));
            for arm in arms {
                let pat = match &arm.pat {
                    Pat::Tag(i) => format!("tag {i}"),
                    Pat::Int(v) => format!("int {v}"),
                    Pat::Char(c) => format!("char {c:?}"),
                    Pat::Str(s) => format!("str {s:?}"),
                };
                let binds: Vec<String> = arm.binds.iter().map(|b| format!("l{}", b.0)).collect();
                let binds = if binds.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", binds.join(", "))
                };
                seq.push(Out::Line(n + 2, format!("case {pat}{binds} {{")));
                seq.push(Out::Block(arm.body, n + 4));
                seq.push(Out::Line(n + 2, "}".into()));
            }
            if let Some(d) = default {
                seq.push(Out::Line(n + 2, "default {".into()));
                seq.push(Out::Block(*d, n + 4));
                seq.push(Out::Line(n + 2, "}".into()));
            }
            seq.push(line("}".into()));
        }
        StmtKind::ForRange {
            label,
            counter,
            start,
            end,
            body,
        } => {
            seq.push(line(format!(
                "for l{} in {} ..< {} label {} {{{at}",
                counter.0,
                e(start),
                e(end),
                label.0
            )));
            seq.push(Out::Block(*body, n + 2));
            seq.push(line("}".into()));
        }
        StmtKind::ForEach {
            label,
            binding,
            source,
            body,
        } => {
            seq.push(line(format!(
                "for l{} in {} label {} {{{at}",
                binding.0,
                e(source),
                label.0
            )));
            seq.push(Out::Block(*body, n + 2));
            seq.push(line("}".into()));
        }
        StmtKind::While {
            label,
            test,
            cond,
            body,
        } => {
            if pr.f.block(*test).is_some_and(|b| b.is_empty()) {
                seq.push(line(format!("while {} label {} {{{at}", e(cond), label.0)));
                seq.push(Out::Block(*body, n + 2));
            } else {
                seq.push(line(format!("while label {} {{{at}", label.0)));
                seq.push(Out::Line(n + 2, "test {".into()));
                seq.push(Out::Block(*test, n + 4));
                seq.push(Out::Line(n + 2, format!("}} => {}", e(cond))));
                seq.push(Out::Line(n + 2, "body {".into()));
                seq.push(Out::Block(*body, n + 4));
                seq.push(Out::Line(n + 2, "}".into()));
            }
            seq.push(line("}".into()));
        }
        StmtKind::Loop { label, body } => {
            seq.push(line(format!("loop label {} {{{at}", label.0)));
            seq.push(Out::Block(*body, n + 2));
            seq.push(line("}".into()));
        }
        StmtKind::Declare(l) => seq.push(line(format!("declare l{}{at}", l.0))),
        StmtKind::Break(l) => seq.push(line(format!("break label {}{at}", l.0))),
        StmtKind::Continue(l) => seq.push(line(format!("continue label {}{at}", l.0))),
        StmtKind::Return(None) => seq.push(line(format!("return{at}"))),
        StmtKind::Return(Some(x)) => seq.push(line(format!("return {}{at}", e(x)))),
        StmtKind::Fail(x) => seq.push(line(format!("fail {}{at}", e(x)))),
        StmtKind::TryCall {
            call,
            ok,
            on_ok,
            err,
            on_fail,
        } => {
            let ok = ok.map(|o| format!("ok l{}, ", o.0)).unwrap_or_default();
            seq.push(line(format!("try {} ({ok}err l{}) {{{at}", e(call), err.0)));
            seq.push(Out::Line(n + 2, "ok {".into()));
            seq.push(Out::Block(*on_ok, n + 4));
            seq.push(Out::Line(n + 2, "}".into()));
            seq.push(Out::Line(n + 2, "fail {".into()));
            seq.push(Out::Block(*on_fail, n + 4));
            seq.push(Out::Line(n + 2, "}".into()));
            seq.push(line("}".into()));
        }
    }
    work.extend(seq.into_iter().rev());
}
