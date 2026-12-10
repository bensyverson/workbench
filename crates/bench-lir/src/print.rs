//! The deterministic text form the goldens compare. One declaration or statement per line; nested
//! blocks indent by two spaces. It never panics: a bad block id prints as `b?<n>`, and control
//! nested past [`MAX_NEST`] prints as `...`.

use std::fmt::Write;

use crate::layout::Shape;
use crate::lir::*;

/// The whole program: imports, sites, heaps, the runtime, then each function.
pub fn print_program(p: &Program) -> String {
    let mut out = String::new();
    for (i, imp) in p.imports.iter().enumerate() {
        let _ = writeln!(
            out,
            "import i{i} {}.{}({}) -> ({}){}",
            imp.module,
            imp.name,
            tys(&imp.params),
            tys(&imp.results),
            if imp.status { " status" } else { "" }
        );
    }
    for (i, e) in p.prims.iter().enumerate() {
        let args: Vec<String> = e.args.iter().map(|(t, at)| format!("t{}@{at}", t.0)).collect();
        let _ = writeln!(out, "prim p{i} {}({}) -> t{}", e.name, args.join(", "), e.result.0);
    }
    for (i, s) in p.sites.iter().enumerate() {
        let kinds: Vec<&str> = s.kinds.iter().map(|k| k.code()).collect();
        let _ = writeln!(out, "site s{i} {} {} {:?}", kinds.join(","), s.at, s.function);
    }
    for (i, h) in p.heaps.iter().enumerate() {
        let body = match &h.kind {
            HeapKind::Str => "str".to_string(),
            HeapKind::List { items_at, stride, item } => {
                format!("list items_at={items_at} stride={stride} {}", shape(item))
            }
            HeapKind::Map {
                items_at,
                stride,
                entry,
            } => {
                format!("map items_at={items_at} stride={stride} {}", shape(entry))
            }
            HeapKind::Box { at, size, value } => {
                format!("box at={at} size={size} {}", shape(value))
            }
        };
        let _ = writeln!(out, "heap h{i} t{} {body}", h.ty.0);
    }
    if let Some(rt) = &p.runtime {
        let uniques: Vec<String> = rt.unique.iter().map(|f| format!("f{}", f.0)).collect();
        let _ = writeln!(
            out,
            "runtime chunk=i{} alloc=f{} free=f{} dup=f{} drop=f{} grow=f{} unique=[{}]",
            rt.chunk.0,
            rt.alloc.0,
            rt.free.0,
            rt.dup.0,
            rt.drop.0,
            rt.grow.0,
            uniques.join(", ")
        );
    }
    for (i, f) in p.funcs.iter().enumerate() {
        print_func(&mut out, i, f);
    }
    out
}

fn tys(t: &[ScalarTy]) -> String {
    t.iter().map(|t| t.name()).collect::<Vec<_>>().join(", ")
}

/// A shape: `<mem>@<offset>#<slot>` for a scalar, `ptr t<n>@<offset>#<slot>` for a pointer,
/// `(...)` for fields, `opt#<slot>@<offset> <inner>`, `union <mem>#<slot>@<offset> [<case> | ...]`.
pub fn shape(s: &Shape) -> String {
    match s {
        Shape::Scalar { slot, offset, mem } => format!("{}@{offset}#{slot}", mem.name()),
        Shape::Pointer { slot, offset, ty } => format!("ptr t{}@{offset}#{slot}", ty.0),
        Shape::Fields(parts) => {
            let p: Vec<String> = parts.iter().map(shape).collect();
            format!("({})", p.join(", "))
        }
        Shape::Opt { slot, offset, inner } => format!("opt#{slot}@{offset} {}", shape(inner)),
        Shape::Union {
            slot,
            offset,
            mem,
            cases,
        } => {
            let c: Vec<String> = cases
                .iter()
                .map(|parts| {
                    let p: Vec<String> = parts.iter().map(shape).collect();
                    format!("({})", p.join(", "))
                })
                .collect();
            format!("union {}#{slot}@{offset} [{}]", mem.name(), c.join(" | "))
        }
    }
}

fn print_func(out: &mut String, i: usize, f: &Func) {
    let params: Vec<String> = f
        .param_tys()
        .iter()
        .enumerate()
        .map(|(j, t)| format!("l{j}: {}", t.name()))
        .collect();
    let status = if f.status { " status" } else { "" };
    let _ = writeln!(
        out,
        "fn f{i} {}({}) -> ({}){status}",
        f.name,
        params.join(", "),
        tys(&f.results)
    );
    for (j, t) in f.locals.iter().enumerate().skip(f.params as usize) {
        let _ = writeln!(out, "  local l{j}: {}", t.name());
    }
    block(out, f, f.body, 1);
}

fn block(out: &mut String, f: &Func, b: BlockId, depth: usize) {
    let pad = "  ".repeat(depth);
    if depth > MAX_NEST + 1 {
        let _ = writeln!(out, "{pad}...");
        return;
    }
    let Some(stmts) = f.block(b) else {
        let _ = writeln!(out, "{pad}b?{}", b.0);
        return;
    };
    for s in stmts {
        stmt(out, f, s, depth, &pad);
    }
}

fn opnd(o: &Operand) -> String {
    match o {
        Operand::Local(l) => format!("l{}", l.0),
        Operand::Const(c) => konst(*c),
    }
}

/// A constant as `<value>:<type>`; a NaN with its bits, `nan(0x<bits>):f64`.
pub fn konst(c: Const) -> String {
    match c {
        Const::I32(v) => format!("{v}:i32"),
        Const::I64(v) => format!("{v}:i64"),
        Const::F32(v) if v.is_nan() => format!("nan(0x{:x}):f32", v.to_bits()),
        Const::F64(v) if v.is_nan() => format!("nan(0x{:x}):f64", v.to_bits()),
        Const::F32(v) => format!("{v:?}:f32"),
        Const::F64(v) => format!("{v:?}:f64"),
    }
}

fn list(os: &[Operand]) -> String {
    os.iter().map(opnd).collect::<Vec<_>>().join(", ")
}

fn lower(k: impl std::fmt::Debug) -> String {
    format!("{k:?}").to_lowercase()
}

fn op(o: &Op) -> String {
    match o {
        Op::Move(a) => opnd(a),
        Op::Un(k, t, a) => format!("{}.{} {}", t.name(), lower(k), opnd(a)),
        Op::Bin(k, t, a, b) => format!("{}.{} {}, {}", t.name(), lower(k), opnd(a), opnd(b)),
        Op::Convert { from, to, signed, a } => format!(
            "convert.{} {}->{} {}",
            if *signed { "s" } else { "u" },
            from.name(),
            to.name(),
            opnd(a)
        ),
        Op::Reinterpret { from, a } => format!("reinterpret {} {}", from.name(), opnd(a)),
        Op::Select { cond, a, b } => format!("select {}, {}, {}", opnd(cond), opnd(a), opnd(b)),
        Op::Load { mem, addr, offset } => format!("load.{} {} +{offset}", mem.name(), opnd(addr)),
        Op::RunBlock => "run_block".into(),
    }
}

fn label(l: &Label) -> String {
    format!("L{}", l.0)
}

fn stmt(out: &mut String, f: &Func, s: &Stmt, depth: usize, pad: &str) {
    let line = match s {
        Stmt::Set { dst, op: o } => format!("l{} = {}", dst.0, op(o)),
        Stmt::Store {
            mem,
            addr,
            offset,
            value,
        } => format!("store.{} {} +{offset}, {}", mem.name(), opnd(addr), opnd(value)),
        Stmt::Copy { dst, src, len } => format!("copy {}, {}, {}", opnd(dst), opnd(src), opnd(len)),
        Stmt::Fill { dst, byte, len } => {
            format!("fill {}, {}, {}", opnd(dst), opnd(byte), opnd(len))
        }
        Stmt::Call { dsts, callee, args } => {
            let to = match callee {
                Callee::Func(g) => format!("f{}", g.0),
                Callee::Import(i) => format!("i{}", i.0),
            };
            let lhs: Vec<String> = dsts.iter().map(|d| format!("l{}", d.0)).collect();
            let eq = if lhs.is_empty() {
                String::new()
            } else {
                format!("{} = ", lhs.join(", "))
            };
            format!("{eq}call {to}({})", list(args))
        }
        Stmt::Block { label: l, body } | Stmt::Loop { label: l, body } => {
            let word = if matches!(s, Stmt::Block { .. }) {
                "block"
            } else {
                "loop"
            };
            let _ = writeln!(out, "{pad}{word} {} {{", label(l));
            block(out, f, *body, depth + 1);
            let _ = writeln!(out, "{pad}}}");
            return;
        }
        Stmt::If { cond, then, els } => {
            let _ = writeln!(out, "{pad}if {} {{", opnd(cond));
            block(out, f, *then, depth + 1);
            if let Some(e) = els {
                let _ = writeln!(out, "{pad}}} else {{");
                block(out, f, *e, depth + 1);
            }
            let _ = writeln!(out, "{pad}}}");
            return;
        }
        Stmt::Br(l) => format!("br {}", label(l)),
        Stmt::BrIf { cond, label: l } => format!("br_if {} {}", opnd(cond), label(l)),
        Stmt::BrTable { index, labels, default } => {
            let ls: Vec<String> = labels.iter().map(label).collect();
            format!("br_table {} [{}] {}", opnd(index), ls.join(", "), label(default))
        }
        Stmt::Return(v) => format!("return {}", list(v)).trim_end().to_string(),
        Stmt::Fail(v) => format!("fail {}", list(v)).trim_end().to_string(),
        Stmt::Tick(site) => format!("tick s{}", site.0),
        Stmt::Enter(site) => format!("enter s{}", site.0),
        Stmt::Leave => "leave".into(),
        Stmt::Charge { n, site } => format!("charge {} s{}", opnd(n), site.0),
        Stmt::Reserve { n, site } => format!("reserve {} s{}", opnd(n), site.0),
        Stmt::Hold => "hold".into(),
        Stmt::Site(site) => format!("site s{}", site.0),
        Stmt::Halt => "halt".into(),
        Stmt::Settle(site) => format!("settle s{}", site.0),
        Stmt::TrapIf { cond, kind, site } => {
            format!("trap_if {} {} s{}", opnd(cond), kind.code(), site.0)
        }
        Stmt::Alloc { dst, size } => format!("l{} = alloc {}", dst.0, opnd(size)),
        Stmt::Dup(v) => format!("dup {}", opnd(v)),
        Stmt::Drop { value, heap } => format!("drop {} h{}", opnd(value), heap.0),
        Stmt::Unique { dst, value, heap } => {
            format!("l{} = unique {} h{}", dst.0, opnd(value), heap.0)
        }
    };
    let _ = writeln!(out, "{pad}{line}");
}
