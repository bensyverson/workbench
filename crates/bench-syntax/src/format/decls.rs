//! `use` lines and declarations.

use super::doc::{Doc, concat, nest, text};
use super::{Fmt, Kind, Style};
use crate::ast::*;
use crate::lexer::TokenKind;

impl Fmt<'_> {
    pub(super) fn use_decl(&mut self, u: &Use) -> Doc {
        let path = self.src[u.path_span.start..u.path_span.end].to_string();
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
        let public = if head.export {
            "export "
        } else if head.public {
            "pub "
        } else {
            ""
        };
        let limit = head.span.end;
        match d {
            Decl::Fn(f) => self.fn_decl(f, public),
            Decl::Record {
                type_params, fields, ..
            } => {
                let list = self.fields(("{", "}"), true, fields, limit);
                let tps = if type_params.is_empty() {
                    String::new()
                } else {
                    format!("<{}>", type_params.join(", "))
                };
                concat(vec![text(format!("{public}record {}{tps} ", head.name)), list])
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
            Decl::Name { kind, .. } => {
                let mut s = format!("{public}name {}", head.name);
                if let Some(b) = &kind.binder {
                    let listed: Vec<String> = kind.listed.iter().map(|t| self.ty(*t)).collect();
                    s.push_str(&format!("<{b} in {}>", listed.join(", ")));
                }
                if kind.shared {
                    s.push_str(" shared");
                }
                if let Some(from) = &kind.from {
                    s.push_str(&format!(" from {}", from.constant));
                    for step in &from.path {
                        match step {
                            PathStep::Field(f) => s.push_str(&format!(".{f}")),
                            PathStep::Each => s.push_str("[]"),
                        }
                    }
                }
                text(s)
            }
            Decl::Builder { fields, .. } => {
                let list = self.fields(("{", "}"), true, fields, limit);
                concat(vec![text(format!("{public}builder {} ", head.name)), list])
            }
            Decl::File { decl_type, path, .. } => {
                let q = self
                    .tokens
                    .iter()
                    .find(|t| t.kind == TokenKind::Str && t.start >= head.span.start && t.end <= head.span.end)
                    .map_or(format!("\"{path}\""), |t| self.src[t.start..t.end].to_string());
                text(format!("{public}file {}: {} = {q}", head.name, self.ty(*decl_type)))
            }
            Decl::Language { hooks, .. } => {
                let entries = self.entries(
                    hooks,
                    |h| (h.head.span.start, h.head.span.end),
                    |f, h| (f.fn_decl(h, ""), Kind::Decl { heavy: true }),
                    limit,
                );
                let body = if entries.is_empty() {
                    Doc::Nil
                } else {
                    concat(vec![
                        nest(concat(vec![Doc::HardLine, self.join(entries, false)])),
                        Doc::HardLine,
                    ])
                };
                concat(vec![
                    text(format!("{public}language {} {{", head.name)),
                    body,
                    text("}"),
                ])
            }
            Decl::Ui { entries, .. } => {
                let docs = self.entries(
                    entries,
                    |e| {
                        let h = match e {
                            UiEntry::Fn(f) | UiEntry::Frame(f) | UiEntry::Action(f) | UiEntry::Preview { f, .. } => {
                                f.head.span
                            }
                            UiEntry::Control { head, .. } | UiEntry::Page { head, .. } => head.span,
                            UiEntry::Unknown { span, .. } => *span,
                        };
                        (h.start, h.end)
                    },
                    |f, e| (f.ui_entry(e), Kind::Decl { heavy: true }),
                    limit,
                );
                let body = if docs.is_empty() {
                    Doc::Nil
                } else {
                    concat(vec![
                        nest(concat(vec![Doc::HardLine, self.join(docs, false)])),
                        Doc::HardLine,
                    ])
                };
                concat(vec![text(format!("{public}ui {} {{", head.name)), body, text("}")])
            }
            Decl::Frame { kind, .. } => match kind {
                FrameDecl::Space { dims, unit, .. } => {
                    let unit = unit.as_ref().map_or(String::new(), |u| {
                        let q = u.qualifier.as_ref().map_or(String::new(), |q| format!("{q}."));
                        format!(" in {q}{}", u.name)
                    });
                    text(format!("{public}frame {}: {}{unit}", head.name, dims))
                }
                FrameDecl::Unit { of: None } => text(format!("{public}frame {}: unit", head.name)),
                FrameDecl::Unit { of: Some(u) } => concat(vec![
                    text(format!("{public}frame {}: unit in {}(scale: ", head.name, u.base)),
                    self.expr(u.scale),
                    text(")"),
                ]),
            },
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

    /// One entry of a `ui` block.
    fn ui_entry(&mut self, e: &UiEntry) -> Doc {
        match e {
            UiEntry::Fn(f) => self.fn_decl(f, ""),
            UiEntry::Frame(f) => self.fn_decl_as(f, "", "frame"),
            UiEntry::Action(f) => self.fn_decl_as(f, "", "action"),
            UiEntry::Control { head, value } => {
                concat(vec![text(format!("control {} = ", head.name)), self.expr(*value)])
            }
            UiEntry::Page { value, .. } => concat(vec![text("page = ".to_string()), self.expr(*value)]),
            UiEntry::Preview { f, old_args } => {
                let mut tail = String::new();
                if let Some(r) = f.ret {
                    tail.push_str(&format!(" -> {}", self.ty(r)));
                }
                tail.push(' ');
                let mut parts = vec![text(format!("preview {}(", f.head.name))];
                for (i, e) in old_args.iter().enumerate() {
                    if i > 0 {
                        parts.push(text(", ".to_string()));
                    }
                    parts.push(self.expr(*e));
                }
                parts.push(text(")".to_string()));
                concat(vec![concat(parts), text(tail), self.body(f.body)])
            }
            UiEntry::Unknown { word, .. } => text(word.clone()),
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
                let out_word = match (fld.persist, fld.out) {
                    (true, true) => "persist out ",
                    (true, false) => "persist ",
                    (false, true) => "out ",
                    (false, false) => "",
                };
                let mut out = vec![if fld.name.is_empty() {
                    text(f.ty(fld.field_type))
                } else if matches!(f.ast.types[fld.field_type.index()].kind, TypeKind::Path(_)) {
                    text(format!("{out_word}{} = {}", fld.name, f.ty(fld.field_type)))
                } else {
                    text(format!("{out_word}{}: {}", fld.name, f.ty(fld.field_type)))
                }];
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
        self.fn_decl_as(f, public, "fn")
    }

    /// A function written with the entry word `word` (`fn`, or a `ui` block's `frame`).
    fn fn_decl_as(&mut self, f: &FnDecl, public: &str, word: &str) -> Doc {
        let mut head = format!("{public}{word} {}", f.head.name);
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
        concat(vec![text(head), params, text(tail), self.body(f.body)])
    }
}
