//! Type syntax.

use crate::ast::*;
use crate::codes::UNEXPECTED;
use crate::core::*;
use crate::lexer::{Kind, Val};
use wb_base::Span;

enum Bracket {
    Map {
        key: TypeId,
        value: TypeId,
        max: Option<ExprId>,
        min: Option<ExprId>,
        last: Option<ExprId>,
    },
    List {
        elem: TypeId,
        max: Option<ExprId>,
        min: Option<ExprId>,
        last: Option<ExprId>,
        cases: Vec<CaseLimit>,
    },
}

impl Parser<'_> {
    pub fn parse_type(&mut self) -> R<TypeId> {
        self.nested(|p| {
            let start = p.tok().start;
            let (t, reached) = p.measure(|p| p.parse_type_atom());
            let mut t = t?;
            let mut height = reached;
            if p.is_p("@") && !p.tok().nl {
                // `<T> @ <F>` and `<T> @ <F>/s` (`[frame.tag]`).
                p.next();
                let f = p.expect_ident("a frame after `@`, as `f64 @ <F>`")?;
                let (mut frame, frame_span) = (f.text.to_string(), Span::new(f.start, f.end));
                let mut qualifier = None;
                while p.is_p(".") && p.peek(1).kind == Kind::Ident {
                    p.next();
                    qualifier = Some(match qualifier {
                        None => frame.clone(),
                        Some(q) => format!("{q}.{frame}"),
                    });
                    frame = p.next().text.to_string();
                }
                let mut per_second = false;
                if p.is_p("/") {
                    p.next();
                    let s = p.tok().clone();
                    if s.kind != Kind::Ident || s.text != "s" {
                        return p.unexpected("`s` after `/`: a rate is per second, `<T> @ <F>/s`", None);
                    }
                    p.next();
                    per_second = true;
                }
                height = p.link(height, 0, start)?;
                t = p.ty(
                    start,
                    TypeKind::Tagged {
                        base: t,
                        frame,
                        qualifier,
                        frame_span,
                        per_second,
                    },
                );
            }
            if p.is_kw("in") && !p.tok().nl && p.is_range_base(t) {
                p.next();
                let lo = p.parse_range_bound()?;
                if !p.is_p("...") {
                    return p.unexpected("`...` between the bounds, as `f64 in 0...1`", None);
                }
                p.next();
                let hi = p.parse_range_bound()?;
                height = p.link(height, 0, start)?;
                t = p.ty(start, TypeKind::Ranged { base: t, lo, hi });
            }
            if p.is_kw("in") && !p.tok().nl && p.is_f32(t) {
                let at = p.tok().clone();
                return p.fail(
                    UNEXPECTED,
                    "`f32 in <lo>...<hi>`, a ranged `f32`, is drafted and not built.".into(),
                    "Only `f64 in <lo>...<hi>` and `int in <lo>...<hi>` are types so far (`[range.type]` in MODULES.md); write the `f32` with no range.",
                    at.start,
                    at.end,
                );
            }
            // `T??` is two optionals; the checker refuses a nested one. Each `?` is a link of a
            // chain, so it counts toward the depth cap.
            while (p.is_p("?") || p.is_p("??")) && !p.tok().nl {
                let q = p.next();
                height = p.link(height, 0, start)?;
                t = p.ty(start, TypeKind::Optional(t));
                if q.text == "??" {
                    height = p.link(height, 0, start)?;
                    t = p.ty(start, TypeKind::Optional(t));
                }
            }
            Ok(t)
        })
    }

    /// `max N`, `min N` and `last N` after a list's or map's item type, in any order.
    fn limits(&mut self) -> R<(Option<ExprId>, Option<ExprId>, Option<ExprId>)> {
        let p = self;
        let (mut max, mut min, mut last) = (None, None, None);
        while p.tok().kind == Kind::Ident && matches!(p.tok().text, "max" | "min" | "last") {
            let word = p.next().text;
            let bound = p.limit_bound(word)?;
            match word {
                "max" => max = Some(bound),
                "min" => min = Some(bound),
                _ => last = Some(bound),
            }
        }
        Ok((max, min, last))
    }

    /// The number or constant after a limit word.
    fn limit_bound(&mut self, word: &str) -> R<ExprId> {
        let m = self.tok().clone();
        if m.kind == Kind::Int {
            self.next();
            let value = if let Val::Num(n) = m.value { n } else { 0.0 };
            Ok(self.expr(
                m.start,
                ExprKind::Int {
                    value,
                    raw: m.text.to_string(),
                },
            ))
        } else if m.kind == Kind::Ident {
            self.next();
            Ok(self.expr(m.start, ExprKind::Ident(m.text.to_string())))
        } else {
            self.unexpected(&format!("a number or a constant after `{word}`"), None)
        }
    }

    /// `<case> max <m>` after a comma in a list type (`[port.case-max]`).
    fn case_limit(&mut self) -> R<CaseLimit> {
        let t = self.tok().clone();
        if t.kind != Kind::Ident || matches!(t.text, "max" | "min" | "last") {
            return self.unexpected("a case name, then `max <n>`", None);
        }
        self.next();
        if !(self.tok().kind == Kind::Ident && self.tok().text == "max") {
            return self.unexpected("`max <n>` after the case name", None);
        }
        self.next();
        let max = self.limit_bound("max")?;
        Ok(CaseLimit {
            name: t.text.to_string(),
            span: Span::new(t.start, self.last_end),
            max,
        })
    }

    /// `f64` or `int`, the types a range may follow (`[range.type]`).
    fn is_range_base(&self, t: TypeId) -> bool {
        matches!(&self.ast[t].kind, TypeKind::Named { name, qualifier: None } if name == "f64" || name == "int")
    }

    fn is_f32(&self, t: TypeId) -> bool {
        matches!(&self.ast[t].kind, TypeKind::Named { name, qualifier: None } if name == "f32")
    }

    /// True when a type could start at the current token.
    pub fn starts_type(&self) -> bool {
        let t = self.tok();
        (t.kind == Kind::Ident || (t.kind == Kind::Punct && (t.text == "[" || t.text == "("))) && !t.nl
    }

    /// Consumes one `>`, splitting a `>>` that closes nested type arguments.
    pub fn expect_close_angle(&mut self) -> R<()> {
        if self.is_p(">") {
            self.next();
            return Ok(());
        }
        if self.is_p(">>") {
            let i = self.i;
            let (start, end) = (self.tokens[i].start, self.tokens[i].end);
            self.tokens[i].text = self.src.get(start + 1..end).unwrap_or(">");
            self.tokens[i].start = start + 1;
            self.last_end = start + 1;
            return Ok(());
        }
        self.unexpected("`>`", None)
    }

    fn parse_type_atom(&mut self) -> R<TypeId> {
        let t = self.tok().clone();
        let start = t.start;
        // `core.<Name>` reaches the core's (and the kit's) type behind a shadowing declaration.
        let core_qualifier = t.kind == Kind::Kw && t.text == "core" && self.is_p_at(".", 1);
        if t.kind == Kind::Ident || core_qualifier {
            if t.text == "new" && !self.peek(1).nl && starts_type_token(self.peek(1)) {
                self.next();
                let inner = self.parse_type()?;
                return Ok(self.ty(start, TypeKind::New(inner)));
            }
            // `gpu` is a word only before a function type (`[settle.mod-words]`).
            if t.text == "gpu" && self.is_p_at("(", 1) && !self.peek(1).nl {
                self.next();
                let at = self.tok().start;
                let f = self.parse_paren_type(true)?;
                if !matches!(self.ast[f].kind, TypeKind::Func { gpu: true, .. }) {
                    let end = self.last_end;
                    return self.fail(
                        UNEXPECTED,
                        "`gpu` goes before a function type.".into(),
                        "Write `gpu (<P>) -> <R>`.",
                        at,
                        end,
                    );
                }
                return Ok(f);
            }
            if t.text == "Set" && self.is_p_at("<", 1) {
                self.next();
                self.next();
                let elem = self.parse_type()?;
                self.expect_close_angle()?;
                return Ok(self.ty(start, TypeKind::Set(elem)));
            }
            self.next();
            let mut qualifier: Option<String> = None;
            let mut name = t.text.to_string();
            while self.is_p(".") && self.peek(1).kind == Kind::Ident {
                self.next();
                qualifier = Some(match qualifier {
                    None => name.clone(),
                    Some(q) => format!("{q}.{name}"),
                });
                name = self.next().text.to_string();
            }
            if self.is_p("<") && !self.tok().nl {
                self.next();
                let mut args: Vec<TypeId> = Vec::new();
                loop {
                    args.push(self.parse_type()?);
                    if self.is_p(",") {
                        self.next();
                    } else {
                        break;
                    }
                }
                self.expect_close_angle()?;
                return Ok(self.ty(start, TypeKind::Generic { name, qualifier, args }));
            }
            return Ok(self.ty(start, TypeKind::Named { name, qualifier }));
        }
        if t.kind == Kind::Punct && t.text == "[" {
            return self.parse_bracket_type();
        }
        if t.kind == Kind::Punct && t.text == "(" {
            return self.parse_paren_type(false);
        }
        self.unexpected("a type", Some("Write a type such as int, [String] or (int) -> bool."))
    }

    fn parse_bracket_type(&mut self) -> R<TypeId> {
        let start = self.next().start;
        let inner = self.within(false, false, |p| {
            let first = p.parse_type()?;
            if p.is_p(":") {
                p.next();
                let second = p.parse_type()?;
                let (max, min, last) = p.limits()?;
                return Ok(Bracket::Map {
                    key: first,
                    value: second,
                    max,
                    min,
                    last,
                });
            }
            let (max, min, last) = p.limits()?;
            let mut cases = Vec::new();
            while p.is_p(",") {
                p.next();
                cases.push(p.case_limit()?);
            }
            Ok(Bracket::List {
                elem: first,
                max,
                min,
                last,
                cases,
            })
        })?;
        self.expect_p("]")?;
        Ok(match inner {
            Bracket::Map {
                key,
                value,
                max,
                min,
                last,
            } => self.ty(
                start,
                TypeKind::Map {
                    key,
                    value,
                    max,
                    min,
                    last,
                },
            ),
            Bracket::List {
                elem,
                max,
                min,
                last,
                cases,
            } => self.ty(
                start,
                TypeKind::List {
                    elem,
                    max,
                    min,
                    last,
                    cases,
                },
            ),
        })
    }

    /// `(T, U)` is a tuple; `(T) -> R` is a function.
    fn parse_paren_type(&mut self, gpu: bool) -> R<TypeId> {
        let start = self.next().start;
        let mut items: Vec<TypeId> = Vec::new();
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
                return Ok(self.ty(start, TypeKind::Tuple(items)));
            }
            // `((P) -> R)?` parenthesizes a function type so the `?` reaches the function, not its
            // result. Parentheses are accepted only there: any other use would be a second way to
            // write the same type.
            if items.len() == 1
                && matches!(self.ast[items[0]].kind, TypeKind::Func { .. })
                && (self.is_p("?") || self.is_p("??"))
                && !self.tok().nl
            {
                return Ok(items[0]);
            }
            let msg = if items.is_empty() {
                "`()` is not a type here."
            } else if items.len() == 1 && matches!(self.ast[items[0]].kind, TypeKind::Func { .. }) {
                "Parentheses around a function type are only for making it optional, `((int) -> bool)?`."
            } else {
                "A parenthesized single type is not a type."
            };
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
        let mut ret: Option<TypeId> = None;
        if self.is_p("(") && self.is_p_at(")", 1) {
            self.next();
            self.next();
        } else {
            ret = Some(self.parse_type()?);
        }
        let mut fails = false;
        let mut fail_type: Option<TypeId> = None;
        if self.is_kw("fails") {
            self.next();
            fails = true;
            if self.starts_type() {
                fail_type = Some(self.parse_type()?);
            }
        }
        Ok(self.ty(
            start,
            TypeKind::Func {
                params: items,
                ret,
                fails,
                fail_type,
                gpu,
            },
        ))
    }
}

fn starts_type_token(t: &crate::lexer::Token) -> bool {
    t.kind == Kind::Ident || (t.kind == Kind::Punct && (t.text == "[" || t.text == "("))
}
