//! `match` and `is`: patterns, binders and exhaustiveness (`[rec.union]`, `[rec.match-cover]`,
//! `[settle.patterns]`, `[decide.match-arms]`, `[fail.match]`).

use crate::checked::*;
use crate::codes;
use crate::cx::Cx;
use crate::expr::Out;
use crate::ty::*;
use bench_syntax::ast::*;
use wb_base::Span;

/// What a `match` looks at.
pub(crate) struct Subject {
    pub ty: TyId,
    pub kind: MatchKind,
    /// For a failing call: what a failure carries and the value type of `.ok`.
    pub failing: Option<(Fails, TyId)>,
}

/// What an arm's pattern covers, for duplicate and exhaustiveness checks.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Key {
    Wild,
    Index(u32),
    Int(i128),
    Char(char),
    Str(String),
    Ok,
    Failed,
    /// A pattern already refused.
    Bad,
}

#[derive(Default)]
pub(crate) struct Coverage {
    seen: Vec<Key>,
    wild: bool,
}

impl Cx<'_> {
    /// The type and kind of what a `match` tests. A failing call is matched by `.ok` and
    /// `.failed`.
    pub(crate) fn match_subject(&mut self, subject: ExprId) -> Subject {
        let t = self.expr(subject, None);
        let failing = match self.info(subject).map(|i| &i.res) {
            Some(Res::Call(c)) if c.fails != Fails::No => Some((c.fails, t)),
            _ => None,
        };
        if failing.is_some() {
            return Subject {
                ty: t,
                kind: MatchKind::Failing,
                failing,
            };
        }
        let t = self.open(subject, t);
        let kind = match self.kind(t) {
            TyKind::Union(_) => MatchKind::Union,
            TyKind::Enum(_) => MatchKind::Enum,
            TyKind::Int(_) => MatchKind::Int,
            TyKind::Char => MatchKind::Char,
            TyKind::String => MatchKind::String,
            TyKind::Error | TyKind::Never => MatchKind::Int,
            _ => {
                let shown = self.show(t);
                let span = self.span(subject);
                self.err(
                    span,
                    codes::BAD_PATTERN,
                    format!("A `match` takes a union, enum, integer, Char or String, found `{shown}`."),
                    "Use `if` for other types.",
                );
                return Subject {
                    ty: ERROR,
                    kind: MatchKind::Int,
                    failing: None,
                };
            }
        };
        Subject {
            ty: t,
            kind,
            failing: None,
        }
    }

    /// Checks the patterns of one arm in the current frame (the caller made it), declaring the
    /// names they bind, and records what they cover.
    pub(crate) fn arm_patterns(&mut self, subj: &Subject, arm: &MatchArm, cov: &mut Coverage) {
        let bind = arm.patterns.len() == 1;
        for &p in &arm.patterns {
            let span = self.ast()[p].span;
            if cov.wild {
                self.err(
                    span,
                    codes::MATCH_ARMS,
                    "This arm comes after `_`, so it can never match.".to_string(),
                    "Put `_` last, or remove the arm.",
                );
            }
            let key = self.check_pattern(subj, p, bind);
            match key {
                Key::Wild => cov.wild = true,
                Key::Bad => {}
                k => {
                    if cov.seen.contains(&k) && !cov.wild {
                        self.err(
                            span,
                            codes::MATCH_ARMS,
                            "This case is already covered by an earlier arm.".to_string(),
                            "Remove the duplicate arm.",
                        );
                    }
                    cov.seen.push(k);
                }
            }
        }
    }

    /// Reports what a `match` leaves uncovered.
    pub(crate) fn match_cover(&mut self, subj: &Subject, cov: &Coverage, span: Span) {
        if cov.wild || subj.ty == ERROR {
            return;
        }
        let missing: Vec<String> = match subj.kind {
            MatchKind::Failing => {
                let mut m = Vec::new();
                if !cov.seen.contains(&Key::Ok) {
                    m.push(".ok".to_string());
                }
                if !cov.seen.contains(&Key::Failed) {
                    m.push(".failed".to_string());
                }
                m
            }
            MatchKind::Union => match self.kind(subj.ty).clone() {
                TyKind::Union(d) => match self.sema.info(d) {
                    Some(DeclInfo::Union { cases }) => cases
                        .iter()
                        .enumerate()
                        .filter(|(i, _)| !cov.seen.contains(&Key::Index(*i as u32)))
                        .map(|(_, c)| format!(".{}", c.name))
                        .collect(),
                    _ => Vec::new(),
                },
                _ => Vec::new(),
            },
            MatchKind::Enum => match self.kind(subj.ty).clone() {
                TyKind::Enum(d) => match self.sema.info(d) {
                    Some(DeclInfo::Enum { members }) => members
                        .iter()
                        .enumerate()
                        .filter(|(i, _)| !cov.seen.contains(&Key::Index(*i as u32)))
                        .map(|(_, m)| format!(".{m}"))
                        .collect(),
                    _ => Vec::new(),
                },
                _ => Vec::new(),
            },
            MatchKind::Int | MatchKind::Char | MatchKind::String => vec!["_".to_string()],
        };
        if !missing.is_empty() {
            self.err(
                span,
                codes::NOT_EXHAUSTIVE,
                format!("This `match` does not cover {}.", missing.join(", ")),
                "Add an arm for each, or a `_` arm for the rest.",
            );
        }
    }

    pub(crate) fn match_expr(&mut self, subject: ExprId, arms: &[MatchArm], span: Span, exp: Option<TyId>) -> Out {
        let subj = self.match_subject(subject);
        let mut cov = Coverage::default();
        let mut bodies: Vec<ExprId> = Vec::new();
        let mut scopes: Vec<Vec<(String, LocalId)>> = Vec::new();
        for arm in arms {
            self.push_frame();
            self.arm_patterns(&subj, arm, &mut cov);
            scopes.push(self.pop_frame());
            match arm.body {
                Body::Expr(x) => bodies.push(x),
                Body::Block(b) => {
                    self.err(
                        arm.span,
                        codes::BAD_OPERAND,
                        "In a `match` that gives a value, each arm is one expression.".to_string(),
                        "Use a statement `match` for blocks, or move the block into a function.",
                    );
                    let _ = b;
                }
            }
        }
        self.match_cover(&subj, &cov, span);
        let t = if bodies.len() == arms.len() {
            self.join_branches(&bodies, &scopes, exp)
        } else {
            ERROR
        };
        Out::new(t, Res::Match(subj.kind))
    }

    pub(crate) fn is_expr(&mut self, operand: ExprId, pattern: PatternId) -> Out {
        let t = self.expr(operand, None);
        let t = self.open(operand, t);
        let kind = match self.kind(t) {
            TyKind::Union(_) => MatchKind::Union,
            TyKind::Enum(_) => MatchKind::Enum,
            TyKind::Error | TyKind::Never => MatchKind::Union,
            _ => {
                let shown = self.show(t);
                let span = self.span(operand);
                self.err(
                    span,
                    codes::BAD_PATTERN,
                    format!("`is` tests a union case or enum member, found `{shown}`."),
                    "",
                );
                return Out::plain(BOOL);
            }
        };
        let subj = Subject {
            ty: t,
            kind,
            failing: None,
        };
        self.check_pattern(&subj, pattern, false);
        Out::plain(BOOL)
    }

    /// One pattern against the subject. Records it and says what it covers.
    fn check_pattern(&mut self, subj: &Subject, p: PatternId, bind: bool) -> Key {
        let ast = self.ast();
        let span = ast[p].span;
        let (info, key) = match &ast[p].kind {
            PatternKind::Wildcard => (PatInfo::Wildcard, Key::Wild),
            PatternKind::Literal(e) => self.literal_pattern(subj, *e, span),
            PatternKind::Case {
                qualifier,
                name,
                binders,
            } => self.case_pattern(subj, qualifier.as_deref(), name, binders.as_deref(), span, bind),
        };
        self.sema.files[self.file.0 as usize].patterns[p.index()] = Some(info);
        key
    }

    fn bad(&mut self, span: Span, message: String, tip: &str) -> (PatInfo, Key) {
        self.err(span, codes::BAD_PATTERN, message, tip);
        (PatInfo::Wildcard, Key::Bad)
    }

    fn literal_pattern(&mut self, subj: &Subject, e: ExprId, span: Span) -> (PatInfo, Key) {
        if subj.ty == ERROR {
            self.expr(e, None);
            return (PatInfo::Literal, Key::Bad);
        }
        let t = self.expr(e, Some(subj.ty));
        let key = match (&self.ast()[e].kind, subj.kind) {
            (ExprKind::Int { value, raw }, MatchKind::Int) => Key::Int(bench_syntax::lexer::int_value(raw, *value)),
            (ExprKind::Char(Some(c)), MatchKind::Char) => Key::Char(*c),
            (ExprKind::String(parts), MatchKind::String) => match parts.as_slice() {
                [] => Key::Str(String::new()),
                [StringPart::Text { value, .. }] => Key::Str(value.clone()),
                _ => return self.bad(span, "A string pattern is plain text.".to_string(), ""),
            },
            _ => {
                let _ = t;
                let shown = self.show(subj.ty);
                return self.bad(
                    span,
                    format!("This literal does not fit what is matched (`{shown}`)."),
                    "",
                );
            }
        };
        (PatInfo::Literal, key)
    }

    fn case_pattern(
        &mut self,
        subj: &Subject,
        qualifier: Option<&str>,
        name: &str,
        binders: Option<&[Binder]>,
        span: Span,
        bind: bool,
    ) -> (PatInfo, Key) {
        if subj.ty == ERROR {
            return (PatInfo::Wildcard, Key::Bad);
        }
        if let Some((fails, ok_ty)) = subj.failing {
            return self.failing_pattern(fails, ok_ty, name, binders, span);
        }
        match self.kind(subj.ty).clone() {
            TyKind::Union(d) => {
                let Some(DeclInfo::Union { cases }) = self.sema.info(d).cloned() else {
                    return (PatInfo::Wildcard, Key::Bad);
                };
                self.check_qualifier(qualifier, subj.ty, span);
                let Some(i) = cases.iter().position(|c| c.name == name) else {
                    let shown = self.show(subj.ty);
                    return self.bad(span, format!("`{shown}` has no case `.{name}`."), "");
                };
                let mut bound = Vec::new();
                if let Some(bs) = binders {
                    if !bind && !bs.is_empty() {
                        return self.bad(
                            span,
                            "A pattern with several alternatives, or in `is`, binds nothing.".to_string(),
                            "Use a `match` arm with one pattern to bind fields.",
                        );
                    }
                    let one_field = cases[i].fields.len() == 1 && bs.len() == 1;
                    for b in bs {
                        // [case.one-field-binder]: a case with one field binds it under any name.
                        // An unlabeled binder (written `<local>`, so `field == local`) takes any
                        // name; a label must be the field's own.
                        let found = if one_field && (b.field == b.local || cases[i].fields[0].name == b.field) {
                            Some(0)
                        } else {
                            cases[i].fields.iter().position(|f| f.name == b.field)
                        };
                        let Some(fi) = found else {
                            // A one-field case binds under any name ([case.one-field-binder]), so
                            // only a case of several fields is refused for a name it does not
                            // declare: the tip names the fields the case declares.
                            let tip = if cases[i].fields.len() > 1 {
                                let names: Vec<&str> = cases[i].fields.iter().map(|f| f.name.as_str()).collect();
                                format!(
                                    "A case binds by its declared field names: `.{name}({})`.",
                                    names.join(", ")
                                )
                            } else {
                                String::new()
                            };
                            self.err(
                                b.span,
                                codes::BAD_PATTERN,
                                format!("The case `.{name}` has no field `{}`.", b.field),
                                &tip,
                            );
                            continue;
                        };
                        if bound.iter().any(|(j, _)| *j as usize == fi) {
                            self.err(
                                b.span,
                                codes::BAD_PATTERN,
                                format!("The field `{}` is bound twice.", b.field),
                                "",
                            );
                            continue;
                        }
                        let ty = cases[i].fields[fi].ty;
                        let local = self.declare(&b.local, ty, LocalKind::PatternBinder, false, b.span);
                        bound.push((fi as u32, local));
                    }
                }
                (
                    PatInfo::Case {
                        decl: d,
                        index: i as u32,
                        binders: bound,
                    },
                    Key::Index(i as u32),
                )
            }
            TyKind::Enum(d) => {
                let Some(DeclInfo::Enum { members }) = self.sema.info(d).cloned() else {
                    return (PatInfo::Wildcard, Key::Bad);
                };
                self.check_qualifier(qualifier, subj.ty, span);
                if binders.is_some() {
                    return self.bad(span, "An enum member has no fields to bind.".to_string(), "");
                }
                match members.iter().position(|m| m == name) {
                    Some(i) => (
                        PatInfo::EnumMember {
                            decl: d,
                            index: i as u32,
                        },
                        Key::Index(i as u32),
                    ),
                    None => {
                        let shown = self.show(subj.ty);
                        self.bad(span, format!("`{shown}` has no member `.{name}`."), "")
                    }
                }
            }
            _ => {
                let shown = self.show(subj.ty);
                let tip = if matches!(name, "ok" | "failed") {
                    "`.ok` and `.failed` match a call to a function that fails."
                } else {
                    ""
                };
                self.bad(
                    span,
                    format!("`.{name}` does not fit what is matched (`{shown}`)."),
                    tip,
                )
            }
        }
    }

    /// A qualified pattern names the type it is matched against.
    fn check_qualifier(&mut self, qualifier: Option<&str>, t: TyId, span: Span) {
        let Some(q) = qualifier else { return };
        let last = q.rsplit('.').next().unwrap_or(q);
        let shown = self.show(t);
        if last != shown {
            self.err(
                span,
                codes::BAD_PATTERN,
                format!("`{q}` is not the type matched (`{shown}`)."),
                "",
            );
        }
    }

    fn failing_pattern(
        &mut self,
        fails: Fails,
        ok_ty: TyId,
        name: &str,
        binders: Option<&[Binder]>,
        span: Span,
    ) -> (PatInfo, Key) {
        let (payload, is_ok) = match name {
            "ok" => (ok_ty, true),
            "failed" => (fails.payload(STRING).unwrap_or(STRING), false),
            _ => {
                return self.bad(
                    span,
                    format!("A call that can fail is matched by `.ok` and `.failed`, not `.{name}`."),
                    "",
                );
            }
        };
        let mut local = None;
        if let Some(bs) = binders {
            if bs.len() > 1 || (is_ok && ok_ty == UNIT && !bs.is_empty()) {
                let what = if is_ok && ok_ty == UNIT {
                    "gives nothing, so `.ok` has no binder"
                } else {
                    "has one binder"
                };
                return self.bad(span, format!("`.{name}` {what}."), "");
            }
            if let Some(b) = bs.first()
                && b.local != "_"
            {
                local = Some(self.declare(&b.local, payload, LocalKind::PatternBinder, false, b.span));
            }
        }
        if is_ok {
            (PatInfo::Ok(local), Key::Ok)
        } else {
            (PatInfo::Failed(local), Key::Failed)
        }
    }
}
