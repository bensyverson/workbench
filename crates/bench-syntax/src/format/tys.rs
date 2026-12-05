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
            TypeKind::Optional(t) => format!("{}?", self.ty(*t)),
            TypeKind::List { elem, max } => match max {
                None => format!("[{}]", self.ty(*elem)),
                Some(m) => {
                    let bound = match &self.ast[*m].kind {
                        ExprKind::Int { raw, .. } => raw.clone(),
                        ExprKind::Ident(n) => n.clone(),
                        _ => String::new(),
                    };
                    format!("[{} max {bound}]", self.ty(*elem))
                }
            },
            TypeKind::Map { key, value } => format!("[{}: {}]", self.ty(*key), self.ty(*value)),
            TypeKind::Set(t) => format!("Set<{}>", self.ty(*t)),
            TypeKind::Tuple(items) => {
                let parts: Vec<String> = items.iter().map(|t| self.ty(*t)).collect();
                format!("({})", parts.join(", "))
            }
            TypeKind::Func {
                params,
                ret,
                fails,
                fail_type,
            } => {
                let ps: Vec<String> = params.iter().map(|t| self.ty(*t)).collect();
                let mut s = format!(
                    "({}) -> {}",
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
}
