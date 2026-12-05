//! `use` lines and declarations.

use super::doc::{Doc, concat, text};
use super::{Fmt, Style};
use crate::ast::*;
use crate::lexer::TokenKind;

impl Fmt<'_> {
    pub(super) fn use_decl(&mut self, u: &Use) -> Doc {
        let path = self
            .tokens
            .iter()
            .find(|t| t.kind == TokenKind::Str && t.start >= u.span.start)
            .map_or(String::new(), |t| self.src[t.start..t.end].to_string());
        let head = text(format!("use {path}"));
        match &u.names {
            None => head,
            Some(names) => {
                let list = self.list(
                    ("{", "}"),
                    true,
                    Style::Plain,
                    false,
                    names,
                    |n| (n.span.start, n.span.end),
                    |_, n| match &n.alias {
                        Some(a) => text(format!("{} as {a}", n.name)),
                        None => text(n.name.clone()),
                    },
                    u.span.end,
                );
                concat(vec![head, text(" "), list])
            }
        }
    }

    pub(super) fn decl(&mut self, d: &Decl) -> Doc {
        let head = d.head();
        let public = if head.public { "pub " } else { "" };
        let limit = head.span.end;
        match d {
            Decl::Fn(f) => self.fn_decl(f, public),
            Decl::Record { fields, .. } => {
                let list = self.fields(("{", "}"), true, fields, limit);
                concat(vec![text(format!("{public}record {} ", head.name)), list])
            }
            Decl::Enum { members, .. } => {
                let list = self.list(
                    ("{", "}"),
                    true,
                    Style::Plain,
                    false,
                    members,
                    |m| (m.span.start, m.span.end),
                    |_, m| text(m.name.clone()),
                    limit,
                );
                concat(vec![text(format!("{public}enum {} ", head.name)), list])
            }
            Decl::Union { cases, .. } => {
                let list = self.list(
                    ("{", "}"),
                    true,
                    Style::Plain,
                    false,
                    cases,
                    |c| (c.span.start, c.span.end),
                    |f, c| {
                        if c.fields.is_empty() {
                            text(c.name.clone())
                        } else {
                            let fields = f.fields(("(", ")"), false, &c.fields, c.span.end);
                            concat(vec![text(c.name.clone()), fields])
                        }
                    },
                    limit,
                );
                concat(vec![text(format!("{public}union {} ", head.name)), list])
            }
            Decl::Alias { alias_of, .. } => text(format!("{public}type {} = {}", head.name, self.ty(*alias_of))),
            Decl::Const { decl_type, value, .. } => {
                let mut s = format!("{public}let {}", head.name);
                if let Some(t) = decl_type {
                    s.push_str(&format!(": {}", self.ty(*t)));
                }
                s.push_str(" = ");
                concat(vec![text(s), self.expr(*value)])
            }
        }
    }

    fn fields(&mut self, brackets: (&str, &str), pad: bool, fields: &[Field], limit: usize) -> Doc {
        self.list(
            brackets,
            pad,
            Style::Plain,
            false,
            fields,
            |f| (f.span.start, f.span.end),
            |f, fld| {
                let mut out = vec![text(format!("{}: {}", fld.name, f.ty(fld.field_type)))];
                if let Some(d) = fld.default {
                    out.push(text(" = "));
                    out.push(f.expr(d));
                }
                concat(out)
            },
            limit,
        )
    }

    fn fn_decl(&mut self, f: &FnDecl, public: &str) -> Doc {
        let mut head = format!("{public}fn {}", f.head.name);
        if !f.type_params.is_empty() {
            head.push_str(&format!("<{}>", f.type_params.join(", ")));
        }
        let ast = self.ast;
        let params = self.list(
            ("(", ")"),
            false,
            Style::Plain,
            false,
            &f.params,
            |p| (p.span.start, p.span.end),
            |fm, p| {
                let mut s = format!("{}: ", p.name);
                if p.inout {
                    s.push_str("inout ");
                }
                s.push_str(&fm.ty(p.param_type));
                match p.default {
                    None => text(s),
                    Some(d) => concat(vec![text(s + " = "), fm.expr(d)]),
                }
            },
            ast[f.body].span.start,
        );
        let mut tail = String::new();
        if let Some(r) = f.ret {
            tail.push_str(&format!(" -> {}", self.ty(r)));
        }
        match &f.fails {
            None => {}
            Some(None) => tail.push_str(" fails"),
            Some(Some(t)) => tail.push_str(&format!(" fails {}", self.ty(*t))),
        }
        tail.push(' ');
        concat(vec![text(head), params, text(tail), self.block(f.body)])
    }
}
