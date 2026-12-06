//! The verifier: the safety net after every pass. A finding is a kit bug, never the author's, so
//! it is not a `Diagnostic`: it names the node and the rule and is for the people who work on the
//! kit. The checks are iterative (an explicit stack), so a deeply nested function cannot overflow
//! the host stack.

mod expr;
mod func;
mod stmt;
mod table;

use crate::ir::*;
use crate::types::{TypeId, TypeTable};
use std::fmt;

/// A verifier rule, with the code the README lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Rule {
    /// `Opt(Opt(_))` in the table.
    NestedOptional,
    /// A type id outside the table.
    BadTypeId,
    /// A vector of other than 2 to 4 components.
    BadVector,
    /// `Unit` anywhere but a function's result.
    UnitMisused,
    /// Two nominal types with one name.
    DuplicateName,
    /// A local id outside the function.
    UnknownLocal,
    /// A local used where it is not in scope.
    OutOfScope,
    /// A local bound at two sites.
    Rebound,
    /// A path step that does not fit the type it steps into.
    BadPlace,
    /// A declared local read on a path that has not set it.
    UnsetLocal,
    /// Two types that must be equal are not.
    TypeMismatch,
    /// An operation applied to a type it does not take.
    BadOperand,
    /// A wrong number of arguments, fields or items.
    BadArity,
    /// A field, item, component, case or member index out of range.
    BadIndex,
    /// A literal or constant whose value does not match its type.
    BadLiteral,
    /// `Retype` to anything but the same or a wider max.
    RetypeNotWider,
    /// A switch that misses a case and has no default.
    NonExhaustive,
    /// Two switch arms for one pattern.
    DuplicateArm,
    /// A pattern or binding that does not fit the scrutinee.
    BadPattern,
    /// A `Break` or `Continue` outside its loop, or two loops with one label.
    BadLabel,
    /// A `Return` or `Fail` that does not fit the function.
    BadReturn,
    /// A call of a failing function anywhere but a `TryCall`.
    FailingCallOutsideTryCall,
    /// A `TryCall` whose call, `ok` or `err` does not fit.
    BadTryCall,
    /// A node with two parents, or a cycle.
    SharedNode,
    /// A node, function or constant id outside its arena.
    BadId,
    /// A span whose file is not in the program's file table.
    BadSpan,
    /// An entry point that names no function.
    BadEntry,
    /// A `Program::params` entry whose constant is out of range or not a `Param` record.
    BadParam,
}

impl Rule {
    pub const ALL: [Rule; 28] = [
        Rule::NestedOptional,
        Rule::BadTypeId,
        Rule::BadVector,
        Rule::UnitMisused,
        Rule::DuplicateName,
        Rule::UnknownLocal,
        Rule::OutOfScope,
        Rule::Rebound,
        Rule::BadPlace,
        Rule::UnsetLocal,
        Rule::TypeMismatch,
        Rule::BadOperand,
        Rule::BadArity,
        Rule::BadIndex,
        Rule::BadLiteral,
        Rule::RetypeNotWider,
        Rule::NonExhaustive,
        Rule::DuplicateArm,
        Rule::BadPattern,
        Rule::BadLabel,
        Rule::BadReturn,
        Rule::FailingCallOutsideTryCall,
        Rule::BadTryCall,
        Rule::SharedNode,
        Rule::BadId,
        Rule::BadSpan,
        Rule::BadEntry,
        Rule::BadParam,
    ];

    pub fn code(self) -> &'static str {
        match self {
            Rule::NestedOptional => "V101",
            Rule::BadTypeId => "V102",
            Rule::BadVector => "V103",
            Rule::UnitMisused => "V104",
            Rule::DuplicateName => "V105",
            Rule::UnknownLocal => "V201",
            Rule::OutOfScope => "V202",
            Rule::Rebound => "V203",
            Rule::BadPlace => "V204",
            Rule::UnsetLocal => "V205",
            Rule::TypeMismatch => "V301",
            Rule::BadOperand => "V302",
            Rule::BadArity => "V303",
            Rule::BadIndex => "V304",
            Rule::BadLiteral => "V305",
            Rule::RetypeNotWider => "V306",
            Rule::NonExhaustive => "V401",
            Rule::DuplicateArm => "V402",
            Rule::BadPattern => "V403",
            Rule::BadLabel => "V404",
            Rule::BadReturn => "V405",
            Rule::FailingCallOutsideTryCall => "V501",
            Rule::BadTryCall => "V502",
            Rule::SharedNode => "V601",
            Rule::BadId => "V602",
            Rule::BadSpan => "V603",
            Rule::BadEntry => "V604",
            Rule::BadParam => "V605",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Rule::NestedOptional => "nested-optional",
            Rule::BadTypeId => "bad-type-id",
            Rule::BadVector => "bad-vector",
            Rule::UnitMisused => "unit-misused",
            Rule::DuplicateName => "duplicate-name",
            Rule::UnknownLocal => "unknown-local",
            Rule::OutOfScope => "out-of-scope",
            Rule::Rebound => "rebound",
            Rule::BadPlace => "bad-place",
            Rule::UnsetLocal => "unset-local",
            Rule::TypeMismatch => "type-mismatch",
            Rule::BadOperand => "bad-operand",
            Rule::BadArity => "bad-arity",
            Rule::BadIndex => "bad-index",
            Rule::BadLiteral => "bad-literal",
            Rule::RetypeNotWider => "retype-not-wider",
            Rule::NonExhaustive => "non-exhaustive",
            Rule::DuplicateArm => "duplicate-arm",
            Rule::BadPattern => "bad-pattern",
            Rule::BadLabel => "bad-label",
            Rule::BadReturn => "bad-return",
            Rule::FailingCallOutsideTryCall => "failing-call-outside-trycall",
            Rule::BadTryCall => "bad-trycall",
            Rule::SharedNode => "shared-node",
            Rule::BadId => "bad-id",
            Rule::BadSpan => "bad-span",
            Rule::BadEntry => "bad-entry",
            Rule::BadParam => "bad-param",
        }
    }
}

/// The node a finding names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Node {
    Program,
    Type(TypeId),
    Const(ConstId),
    /// An entry point, by its position in `Program::entries`.
    Entry(usize),
    /// The function itself (its parameters, result or failure type).
    Function,
    Local(LocalId),
    Expr(ExprId),
    Stmt(StmtId),
    Block(BlockId),
}

/// One finding: the rule, where, and a message for the person fixing the kit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub rule: Rule,
    /// The function the node is in, if it is in one.
    pub func: Option<FuncId>,
    pub node: Node,
    pub message: String,
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.rule.code(), self.rule.name())?;
        if let Some(func) = self.func {
            write!(f, " in f{}", func.0)?;
        }
        match self.node {
            Node::Program => {}
            Node::Type(t) => write!(f, " at t{}", t.0)?,
            Node::Const(c) => write!(f, " at c{}", c.0)?,
            Node::Entry(i) => write!(f, " at entry {i}")?,
            Node::Function => {}
            Node::Local(l) => write!(f, " at l{}", l.0)?,
            Node::Expr(e) => write!(f, " at e{}", e.0)?,
            Node::Stmt(s) => write!(f, " at s{}", s.0)?,
            Node::Block(b) => write!(f, " at b{}", b.0)?,
        }
        write!(f, ": {}", self.message)
    }
}

/// The typed signature of each core primitive, which lives in bench-rt's table. Given to
/// [`verify_with`], it lets the verifier check every `Prim` node; without it a `Prim` is checked
/// only for its arguments' scope and shape.
pub trait PrimSigs {
    /// `Ok` when `op` takes `args` and gives `result`; `Err` with why not.
    fn check(&self, op: &str, args: &[TypeId], result: TypeId, types: &TypeTable) -> Result<(), String>;
}

/// Verifies a program; empty means it passed. Never panics, whatever the program holds.
pub fn verify(p: &Program) -> Vec<Finding> {
    verify_with(p, None)
}

/// [`verify`], also checking each `Prim` against `sigs`.
pub fn verify_with(p: &Program, sigs: Option<&dyn PrimSigs>) -> Vec<Finding> {
    let mut out = Vec::new();
    table::check_table(p, &mut out);
    table::check_consts(p, &mut out);
    for (i, (_, f)) in p.entries.iter().enumerate() {
        if f.index() >= p.funcs.len() {
            out.push(Finding {
                rule: Rule::BadEntry,
                func: None,
                node: Node::Entry(i),
                message: format!("entry names function f{}, and there are {}", f.0, p.funcs.len()),
            });
        }
    }
    table::check_entry_defaults(p, &mut out);
    table::check_params(p, &mut out);
    for (i, f) in p.funcs.iter().enumerate() {
        func::check_function(p, FuncId(i as u32), f, sigs, &mut out);
    }
    out
}
