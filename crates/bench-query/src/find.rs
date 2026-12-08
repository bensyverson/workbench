//! The node at an offset: the smallest whose span holds it, of the expressions, locals, declaration names, fields and
//! enum members of one file.

use crate::parents::Index;
use crate::show::word_span;
use bench_check::{Checked, DeclInfo, DeclRef, FileId, LocalId};
use bench_syntax::ast::{Decl, ExprId};
use bench_syntax::lexer::TokenKind;
use wb_base::Span;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Node {
    Expr(ExprId),
    /// A local's declaration, in the body of declaration `decl`.
    Local {
        decl: usize,
        local: LocalId,
    },
    /// A top-level declaration's name.
    Decl(usize),
    /// A field of a record or builder (`case` `None`) or of a union's case.
    Field {
        decl: usize,
        case: Option<usize>,
        field: usize,
    },
    EnumMember {
        decl: usize,
        member: usize,
    },
    /// A parameter of a function the checker has no signature for (the file does not parse): a name and no type.
    Param {
        decl: usize,
        param: usize,
    },
}

/// The span of a declaration's name: the head runs from `pub`/the keyword to the name's end.
pub(crate) fn name_span(c: &Checked, file: FileId, decl: usize) -> Span {
    let f = c.file(file);
    let head = f.parsed.file.decls[decl].head();
    let text = f.text.get(head.span.start..head.span.end).unwrap_or("");
    match text.rfind(head.name.as_str()) {
        Some(i) if !head.name.is_empty() => Span::new(head.span.start + i, head.span.start + i + head.name.len()),
        _ => head.span,
    }
}

/// Every candidate in the file with its span.
fn candidates(c: &Checked, file: FileId, index: &Index) -> Vec<(Span, Node)> {
    let f = c.file(file);
    let mut out: Vec<(Span, Node)> = index
        .exprs
        .iter()
        .filter(|e| f.expr(**e).is_some() || !f.parsed.ast[**e].span.is_empty())
        .map(|&e| (f.parsed.ast[e].span, Node::Expr(e)))
        .collect();
    for (d, decl) in f.parsed.file.decls.iter().enumerate() {
        out.push((name_span(c, file, d), Node::Decl(d)));
        match decl {
            Decl::Record { fields, .. } | Decl::Builder { fields, .. } => {
                for (i, fl) in fields.iter().enumerate() {
                    out.push((
                        fl.span,
                        Node::Field {
                            decl: d,
                            case: None,
                            field: i,
                        },
                    ));
                }
            }
            Decl::Union { cases, .. } => {
                for (ci, case) in cases.iter().enumerate() {
                    for (i, fl) in case.fields.iter().enumerate() {
                        out.push((
                            fl.span,
                            Node::Field {
                                decl: d,
                                case: Some(ci),
                                field: i,
                            },
                        ));
                    }
                }
            }
            Decl::Enum { members, .. } => {
                for (i, m) in members.iter().enumerate() {
                    out.push((m.span, Node::EnumMember { decl: d, member: i }));
                }
            }
            Decl::Fn(func) if !matches!(c.decl(DeclRef { file, index: d as u32 }), Some(DeclInfo::Fn(_))) => {
                for (i, p) in func.params.iter().enumerate() {
                    out.push((word_span(c, file, p.span, &p.name), Node::Param { decl: d, param: i }));
                }
            }
            _ => {}
        }
        if let Some(body) = f.bodies.get(d) {
            for (i, l) in body.locals.iter().enumerate() {
                if !l.span.is_empty() {
                    out.push((
                        l.span,
                        Node::Local {
                            decl: d,
                            local: LocalId(i as u32),
                        },
                    ));
                }
            }
        }
    }
    out
}

/// The smallest node whose span holds `byte`; failing that, the smallest that ends at it (a caret just past a word).
pub(crate) fn node_at(c: &Checked, file: FileId, index: &Index, byte: usize) -> Option<(Span, Node)> {
    let in_comment = c
        .file(file)
        .parsed
        .tokens
        .iter()
        .any(|t| matches!(t.kind, TokenKind::Comment | TokenKind::DocComment) && t.start <= byte && byte < t.end);
    if in_comment {
        return None;
    }
    let all = candidates(c, file, index);
    let smallest = |hit: &dyn Fn(Span) -> bool| {
        all.iter()
            .filter(|(s, _)| hit(*s))
            .min_by_key(|(s, n)| (s.len(), rank(n)))
            .copied()
    };
    smallest(&|s| s.start <= byte && byte < s.end).or_else(|| smallest(&|s| s.end == byte && !s.is_empty()))
}

/// Between nodes of one span, the one that says more: a local over the expression that names it.
fn rank(n: &Node) -> u8 {
    match n {
        Node::Local { .. } | Node::Field { .. } | Node::EnumMember { .. } | Node::Param { .. } => 0,
        Node::Decl(_) => 1,
        Node::Expr(_) => 2,
    }
}
