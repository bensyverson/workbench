// Type syntax, ported from parser-types.js.

use crate::core::*;
use crate::lexer::{Kind, Val};
use crate::tree::Node;

enum Bracket {
    Map(Node, Node),
    List(Node, Option<Node>),
}

impl<'a> Parser<'a> {
    pub fn parse_type(&mut self) -> R<Node> {
        self.nested(|p| {
            let start = p.tok().start;
            let mut t = p.parse_type_atom()?;
            // `T??` is two optionals; the checker refuses a nested one.
            while (p.is_p("?") || p.is_p("??")) && !p.tok().nl {
                let q = p.next();
                t = p.mk("OptionalType", start, vec![("inner", t.into())]);
                if &*q.text == "??" {
                    t = p.mk("OptionalType", start, vec![("inner", t.into())]);
                }
            }
            Ok(t)
        })
    }

    /// True when a type could start at the current token.
    pub fn starts_type(&self) -> bool {
        let t = self.tok();
        (t.kind == Kind::Ident || (t.kind == Kind::Punct && (&*t.text == "[" || &*t.text == "("))) && !t.nl
    }

    /// Consumes one `>`, splitting a `>>` that closes nested type arguments.
    pub fn expect_close_angle(&mut self) -> R<()> {
        if self.is_p(">") {
            self.next();
            return Ok(());
        }
        if self.is_p(">>") {
            let i = self.i;
            self.tokens[i].text = ">".into();
            self.tokens[i].start += 1;
            self.last_end = self.tokens[i].start;
            return Ok(());
        }
        self.unexpected("`>`", None)
    }

    fn parse_type_atom(&mut self) -> R<Node> {
        let t = self.tok().clone();
        let start = t.start;
        if t.kind == Kind::Ident {
            if &*t.text == "Set" && self.is_p_at("<", 1) {
                self.next();
                self.next();
                let elem = self.parse_type()?;
                self.expect_close_angle()?;
                return Ok(self.mk("SetType", start, vec![("elem", elem.into())]));
            }
            self.next();
            let mut qualifier: Option<String> = None;
            let mut name = t.text.to_string();
            while self.is_p(".") && self.peek(1).kind == Kind::Ident {
                self.next();
                qualifier = Some(match qualifier {
                    None => name.clone(),
                    Some(q) => format!("{}.{}", q, name),
                });
                name = self.next().text.to_string();
            }
            return Ok(self.mk("NamedType", start, vec![("name", name.into()), ("qualifier", qualifier.into())]));
        }
        if t.kind == Kind::Punct && &*t.text == "[" {
            return self.parse_bracket_type();
        }
        if t.kind == Kind::Punct && &*t.text == "(" {
            return self.parse_paren_type();
        }
        self.unexpected("a type", Some("Write a type such as int, [String] or (int) -> bool."))
    }

    fn parse_bracket_type(&mut self) -> R<Node> {
        let start = self.next().start;
        let inner = self.within(false, false, |p| {
            let first = p.parse_type()?;
            if p.is_p(":") {
                p.next();
                let second = p.parse_type()?;
                return Ok(Bracket::Map(first, second));
            }
            if p.tok().kind == Kind::Ident && &*p.tok().text == "max" {
                p.next();
                let m = p.tok().clone();
                if m.kind == Kind::Int {
                    p.next();
                    let v = match m.value { Val::Num(n) => n, _ => 0.0 };
                    let max = p.mk("Int", m.start, vec![("value", v.into()), ("raw", m.text.to_string().into())]);
                    return Ok(Bracket::List(first, Some(max)));
                }
                if m.kind == Kind::Ident {
                    p.next();
                    let max = p.mk("Ident", m.start, vec![("name", m.text.to_string().into())]);
                    return Ok(Bracket::List(first, Some(max)));
                }
                return p.unexpected("a number or a constant after `max`", None);
            }
            Ok(Bracket::List(first, None))
        })?;
        self.expect_p("]")?;
        Ok(match inner {
            Bracket::Map(k, v) => self.mk("MapType", start, vec![("key", k.into()), ("value", v.into())]),
            Bracket::List(e, max) => self.mk("ListType", start, vec![("elem", e.into()), ("max", max.into())]),
        })
    }

    /// `(T, U)` is a tuple; `(T) -> R` is a function.
    fn parse_paren_type(&mut self) -> R<Node> {
        let start = self.next().start;
        let mut items: Vec<Node> = Vec::new();
        self.within(false, false, |p| {
            while !p.is_p(")") {
                items.push(p.parse_type()?);
                if p.is_p(",") {
                    p.next();
                } else {
                    break;
                }
            }
            Ok(())
        })?;
        self.expect_p(")")?;
        if !self.is_p("->") {
            if items.len() >= 2 {
                return Ok(self.mk("TupleType", start, vec![("items", items.into())]));
            }
            let msg = if items.is_empty() { "`()` is not a type here." } else { "A parenthesized single type is not a type." };
            let end = self.last_end;
            return self.fail(
                UNEXPECTED,
                msg.into(),
                "A tuple has two or more types, `(int, f64)`; a function type is `(int) -> bool`, and one returning nothing is `(int) -> ()`.",
                start,
                end,
            );
        }
        self.next();
        let mut ret: Option<Node> = None;
        if self.is_p("(") && self.is_p_at(")", 1) {
            self.next();
            self.next();
        } else {
            ret = Some(self.parse_type()?);
        }
        let mut fails = false;
        let mut fail_type: Option<Node> = None;
        if self.is_kw("fails") {
            self.next();
            fails = true;
            if self.starts_type() {
                fail_type = Some(self.parse_type()?);
            }
        }
        Ok(self.mk(
            "FuncType",
            start,
            vec![("params", items.into()), ("ret", ret.into()), ("fails", fails.into()), ("failType", fail_type.into())],
        ))
    }
}
