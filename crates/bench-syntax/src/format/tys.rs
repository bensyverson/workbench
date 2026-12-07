//! Types, as text: they are short and never broken across lines.

use super::Fmt;
use crate::ast::*;

impl Fmt<'_> {
    pub(super) fn ty(&self, id: TypeId) -> String {
        match &self.ast[id].kind {
            TypeKind::Named { name, qualifier } => match qualifier {
                Some(q) => format!("{q}.{name}"),
                None => name.clone(),
            },
            // `(P) -> R?` is a function returning an optional: the function itself needs parentheses.
            TypeKind::Optional(t) if matches!(self.ast[*t].kind, TypeKind::Func { .. }) => {
                format!("({})?", self.ty(*t))
            }
            TypeKind::Optional(t) => format!("{}?", self.ty(*t)),
            TypeKind::List {
                elem,
                max,
                min,
                last,
                cases,
            } => {
                let more: String = cases
                    .iter()
                    .map(|c| format!(", {}{}", c.name, self.limits(None, Some(c.max), None)))
                    .collect();
                format!("[{}{}{more}]", self.ty(*elem), self.limits(*min, *max, *last))
            }
            TypeKind::Map {
                key,
                value,
                max,
                min,
                last,
            } => format!(
                "[{}: {}{}]",
                self.ty(*key),
                self.ty(*value),
                self.limits(*min, *max, *last)
            ),
            TypeKind::Ranged { base, lo, hi } => {
                format!("{} in {}...{}", self.ty(*base), self.bound(*lo), self.bound(*hi))
            }
            TypeKind::New(t) => format!("new {}", self.ty(*t)),
            TypeKind::Generic { name, qualifier, args } => {
                let parts: Vec<String> = args.iter().map(|t| self.ty(*t)).collect();
                let q = qualifier.as_ref().map_or(String::new(), |q| format!("{q}."));
                format!("{q}{name}<{}>", parts.join(", "))
            }
            TypeKind::Set(t) => format!("Set<{}>", self.ty(*t)),
            TypeKind::Tagged {
                base,
                frame,
                qualifier,
                per_second,
                ..
            } => {
                let q = qualifier.as_ref().map_or(String::new(), |q| format!("{q}."));
                let rate = if *per_second { "/s" } else { "" };
                format!("{} @ {q}{frame}{rate}", self.ty(*base))
            }
            TypeKind::Path(parts) => parts.join("."),
            TypeKind::Tuple(items) => {
                let parts: Vec<String> = items.iter().map(|t| self.ty(*t)).collect();
                format!("({})", parts.join(", "))
            }
            TypeKind::Func {
                params,
                ret,
                fails,
                fail_type,
                gpu,
            } => {
                let ps: Vec<String> = params.iter().map(|t| self.ty(*t)).collect();
                let mut s = format!(
                    "{}({}) -> {}",
                    if *gpu { "gpu " } else { "" },
                    ps.join(", "),
                    ret.map_or("()".to_string(), |r| self.ty(r))
                );
                if *fails {
                    s.push_str(" fails");
                    if let Some(f) = fail_type {
                        s.push_str(&format!(" {}", self.ty(*f)));
                    }
                }
                s
            }
        }
    }

    /// ` min N max M last K`, whichever are written, in that order.
    fn limits(&self, min: Option<ExprId>, max: Option<ExprId>, last: Option<ExprId>) -> String {
        let mut out = String::new();
        for (word, e) in [("min", min), ("max", max), ("last", last)] {
            if let Some(e) = e {
                let bound = match &self.ast[e].kind {
                    ExprKind::Int { raw, .. } => raw.clone(),
                    ExprKind::Ident(n) => n.clone(),
                    _ => String::new(),
                };
                out.push_str(&format!(" {word} {bound}"));
            }
        }
        out
    }

    /// A range bound: a literal, a negated literal or a constant, as the source wrote it.
    fn bound(&self, e: ExprId) -> String {
        let span = self.ast[e].span;
        self.src[span.start..span.end].to_string()
    }
}
