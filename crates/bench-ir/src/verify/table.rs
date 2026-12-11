//! The type table's own rules, and a value's match against a type.

use super::{Finding, Node, Rule};
use crate::ir::*;
use crate::types::*;

fn finding(rule: Rule, node: Node, message: String) -> Finding {
    Finding {
        rule,
        func: None,
        node,
        message,
    }
}

pub(super) fn check_table(p: &Program, out: &mut Vec<Finding>) {
    let types = &p.types;
    // The printer shows a nominal type by its name alone, so two with one name would read alike.
    let mut names: std::collections::HashMap<String, TypeId> = std::collections::HashMap::new();
    for (id, ty) in types.iter() {
        let at = Node::Type(id);
        if ty.is_nominal() {
            let name = types.show(id);
            if let Some(first) = names.get(&name) {
                out.push(finding(
                    Rule::DuplicateName,
                    at,
                    format!("t{} and t{} are both named {name}", first.0, id.0),
                ));
            } else {
                names.insert(name, id);
            }
        }
        for child in ty.children() {
            if !ty.is_nominal() && child.0 >= id.0 && types.get(child).is_some() {
                out.push(finding(
                    Rule::BadTypeId,
                    at,
                    format!(
                        "a structural type names t{}, which is not an earlier entry (a cycle through structure)",
                        child.0
                    ),
                ));
                continue;
            }
            match types.get(child) {
                None => out.push(finding(
                    Rule::BadTypeId,
                    at,
                    format!("names type t{}, and the table has {}", child.0, types.len()),
                )),
                Some(Ty::Unit) => out.push(finding(
                    Rule::UnitMisused,
                    at,
                    "unit is only a function's result, never a part of a type".to_string(),
                )),
                Some(_) => {}
            }
        }
        match ty {
            Ty::Opt(inner) if matches!(types.get(*inner), Some(Ty::Opt(_))) => out.push(finding(
                Rule::NestedOptional,
                at,
                format!("{} is an optional of an optional", types.show(id)),
            )),
            Ty::Vec(v) if !(2..=4).contains(&v.n) => out.push(finding(
                Rule::BadVector,
                at,
                format!("a vector has 2 to 4 components, this one {}", v.n),
            )),
            _ => {}
        }
    }
}

pub(super) fn check_consts(p: &Program, out: &mut Vec<Finding>) {
    for (k, (c, f)) in p.inits.iter().enumerate() {
        if c.index() >= p.consts.len() {
            out.push(finding(
                Rule::BadId,
                Node::Program,
                format!(
                    "initializer {k} sets constant c{}, and there are {}",
                    c.0,
                    p.consts.len()
                ),
            ));
        }
        if f.index() >= p.funcs.len() {
            out.push(finding(
                Rule::BadId,
                Node::Program,
                format!(
                    "initializer {k} runs function f{}, and there are {}",
                    f.0,
                    p.funcs.len()
                ),
            ));
        }
    }
    for (i, c) in p.consts.iter().enumerate() {
        let at = Node::Const(ConstId(i as u32));
        let Some(v) = &c.value else {
            // No value is lowering's way to say that computing the constants traps: an
            // initializer must set it, or an engine would read a unit as the constant.
            if !p.inits.iter().any(|(id, _)| id.index() == i) {
                out.push(finding(
                    Rule::BadLiteral,
                    at,
                    format!("constant {} has no value and no initializer sets it", c.name),
                ));
            }
            continue;
        };
        if let Err(why) = value_matches(&p.types, v, c.ty) {
            out.push(finding(Rule::BadLiteral, at, format!("constant {}: {why}", c.name)));
        }
    }
}

/// Each entry default is a function with no parameters that returns the type of the entry
/// parameter it stands at, and that parameter exists (V604).
pub(super) fn check_entry_defaults(p: &Program, out: &mut Vec<Finding>) {
    if p.entry_defaults.len() > p.entries.len() {
        out.push(finding(
            Rule::BadEntry,
            Node::Entry(p.entries.len()),
            format!(
                "{} entries have defaults and there are {}",
                p.entry_defaults.len(),
                p.entries.len()
            ),
        ));
    }
    for (i, defaults) in p.entry_defaults.iter().enumerate() {
        let at = Node::Entry(i);
        let Some(entry) = p.entries.get(i).and_then(|(_, f)| p.funcs.get(f.index())) else {
            continue;
        };
        for (j, d) in defaults.iter().enumerate() {
            let Some(d) = d else {
                continue;
            };
            let Some(param) = entry.params.get(j) else {
                out.push(finding(
                    Rule::BadEntry,
                    at,
                    format!("a default for parameter {j}, past the last"),
                ));
                continue;
            };
            let Some(f) = p.funcs.get(d.index()) else {
                out.push(finding(
                    Rule::BadEntry,
                    at,
                    format!("the default of parameter {j} names f{}, which does not exist", d.0),
                ));
                continue;
            };
            let want = entry.local(param.local).map(|l| l.ty);
            if !f.params.is_empty() || f.counted || Some(f.result) != want {
                out.push(finding(
                    Rule::BadEntry,
                    at,
                    format!(
                        "the default of parameter {j} (f{}) must be uncounted, take no parameters and return the parameter's type",
                        d.0
                    ),
                ));
            }
        }
    }
}

/// Each top-level param names a constant in the table, and that constant's type is a `Param`
/// record (V605): an engine reads the live value through it.
pub(super) fn check_params(p: &Program, out: &mut Vec<Finding>) {
    for (i, d) in p.params.iter().enumerate() {
        let at = Node::Const(d.konst);
        match p.consts.get(d.konst.index()) {
            None => out.push(finding(
                Rule::BadParam,
                at,
                format!(
                    "param {i} names constant c{}, and there are {}",
                    d.konst.0,
                    p.consts.len()
                ),
            )),
            Some(c) if !p.types.is_param_record(c.ty) => out.push(finding(
                Rule::BadParam,
                at,
                format!("param {i}: constant {} is not a Param record", c.name),
            )),
            Some(_) => {}
        }
    }
}

fn value_kind(v: &Value) -> &'static str {
    match v {
        Value::Bool(_) => "a bool",
        Value::Int(_) => "an integer",
        Value::F64(_) => "an f64",
        Value::F32(_) => "an f32",
        Value::Char(_) => "a char",
        Value::Str(_) => "a string",
        Value::Bytes(_) => "bytes",
        Value::Vec(_) => "a vector",
        Value::List(_) => "a list",
        Value::Tuple(_) => "a tuple",
        Value::Map(_) => "a map",
        Value::Set(_) => "a set",
        Value::None => "none",
        Value::Some(_) => "a present optional",
        Value::Record(_) => "a record",
        Value::Enum(_) => "an enum member",
        Value::Case(..) => "a union case",
        Value::Param(..) => "a param reference",
    }
}

/// `Ok` when `value` is a value of type `ty`, checked with an explicit stack.
pub(super) fn value_matches(types: &TypeTable, value: &Value, ty: TypeId) -> Result<(), String> {
    let mut stack = vec![(value, ty)];
    while let Some((v, t)) = stack.pop() {
        let Some(want) = types.get(t) else {
            return Err(format!("its type t{} is not in the table", t.0));
        };
        let wrong = || Err(format!("{} is not a value of type {}", value_kind(v), types.show(t)));
        match (v, want) {
            (Value::Bool(_), Ty::Bool)
            | (Value::F64(_), Ty::Float(FloatTy::F64))
            | (Value::F32(_), Ty::Float(FloatTy::F32))
            | (Value::Char(_), Ty::Char)
            | (Value::Str(_), Ty::Str)
            | (Value::Bytes(_), Ty::Bytes)
            | (Value::None, Ty::Opt(_)) => {}
            (Value::Int(n), Ty::Int(i)) => {
                if i.read(*n) < i.min() || i.read(*n) > i.max() {
                    return Err(format!("{n} does not fit {}", i.name()));
                }
            }
            (Value::Vec(cs), Ty::Vec(vt)) => {
                if cs.len() != vt.n as usize {
                    return Err(format!("{} components for {}", cs.len(), types.show(t)));
                }
                if vt.of == FloatTy::F32 && cs.iter().any(|c| !c.is_nan() && f64::from(*c as f32) != *c) {
                    return Err(format!("a component of {} is not an f32", types.show(t)));
                }
            }
            (Value::List(xs), Ty::List { elem, max }) => {
                if let Some(m) = max
                    && xs.len() > *m as usize
                {
                    return Err(format!("{} items in a list of max {m}", xs.len()));
                }
                stack.extend(xs.iter().map(|x| (x, *elem)));
            }
            (Value::Set(xs), Ty::Set { elem }) => stack.extend(xs.iter().map(|x| (x, *elem))),
            (Value::Map(es), Ty::Map { key, val, max }) => {
                if let Some(m) = max
                    && es.len() > *m as usize
                {
                    return Err(format!("{} entries in a map of max {m}", es.len()));
                }
                for (k, x) in es {
                    stack.push((k, *key));
                    stack.push((x, *val));
                }
            }
            (Value::Tuple(xs), Ty::Tuple(ts)) => {
                if xs.len() != ts.len() {
                    return Err(format!("{} items for {}", xs.len(), types.show(t)));
                }
                stack.extend(xs.iter().zip(ts).map(|(x, t)| (x, *t)));
            }
            (Value::Some(x), Ty::Opt(inner)) => stack.push((x, *inner)),
            (Value::Record(xs), Ty::Record { fields, .. }) => {
                if xs.len() != fields.len() {
                    return Err(format!("{} fields for {}", xs.len(), types.show(t)));
                }
                stack.extend(xs.iter().zip(fields).map(|(x, f)| (x, f.ty)));
            }
            // A param reference's copy must be a plain record of its own Param type.
            (
                Value::Param(_, x),
                Ty::Record {
                    kind: crate::types::RecordKind::Param,
                    ..
                },
            ) if matches!(**x, Value::Record(_)) => stack.push((x, t)),
            (Value::Enum(i), Ty::Enum { members, .. }) => {
                if *i as usize >= members.len() {
                    return Err(format!("member {i} of {}", types.show(t)));
                }
            }
            (Value::Case(i, xs), Ty::Union { cases, .. } | Ty::Closures { cases, .. }) => {
                let Some(case) = cases.get(*i as usize) else {
                    return Err(format!("case {i} of {}", types.show(t)));
                };
                if xs.len() != case.fields.len() {
                    return Err(format!("{} fields for case {}", xs.len(), case.name));
                }
                stack.extend(xs.iter().zip(&case.fields).map(|(x, f)| (x, f.ty)));
            }
            _ => return wrong(),
        }
    }
    Ok(())
}
