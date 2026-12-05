//! A Program's builder chain (MODULES.md "Builders", "Arguments", "Names a Program declares"):
//! `<B>().<step>(...).<step>(...)`. The whole chain is checked where its outermost call is
//! reached, so the names it declares are one scope (`[name.scope]`) and the counts of each step
//! can be held to its field's form (`[settle.required-missing]`).

use crate::checked::*;
use crate::codes;
use crate::cx::Cx;
use crate::expr::Out;
use crate::scope::Lookup;
use crate::sema::decl_of;
use crate::ty::*;
use bench_syntax::ast::*;
use wb_base::Span;

struct Step<'a> {
    call: ExprId,
    callee: ExprId,
    name: &'a str,
    args: &'a [Arg],
}

struct Chain<'a> {
    root: ExprId,
    root_callee: ExprId,
    builder: DeclRef,
    root_args: &'a [Arg],
    /// In the order the Program wrote them.
    steps: Vec<Step<'a>>,
}

/// A name a Program declared or used: its kind, spelling and where it was written.
pub(crate) type NameSite = (TyId, String, Span);

impl<'a> Cx<'a> {
    /// The chain whose outermost call is `e`, when it starts with a builder's `<B>()`.
    fn find_chain(&self, e: ExprId) -> Option<Chain<'a>> {
        let ast = self.ast();
        let mut cur = e;
        let mut steps: Vec<Step<'a>> = Vec::new();
        loop {
            let ExprKind::Call { callee, args } = &ast[cur].kind else {
                return None;
            };
            match &ast[*callee].kind {
                ExprKind::Member {
                    object,
                    name,
                    optional: false,
                } => {
                    steps.push(Step {
                        call: cur,
                        callee: *callee,
                        name,
                        args,
                    });
                    cur = *object;
                }
                ExprKind::Ident(name) => {
                    if self.find_local(name).is_some() {
                        return None;
                    }
                    let Lookup::One(d) = self.src.scopes[self.file.0 as usize].lookup(name) else {
                        return None;
                    };
                    if !matches!(decl_of(self.src, d), Decl::Builder { .. }) {
                        return None;
                    }
                    steps.reverse();
                    return Some(Chain {
                        root: cur,
                        root_callee: *callee,
                        builder: d,
                        root_args: args,
                        steps,
                    });
                }
                _ => return None,
            }
        }
    }

    /// Checks `e` as a builder chain when it is one.
    pub(crate) fn try_chain(&mut self, e: ExprId) -> Option<Out> {
        let chain = self.find_chain(e)?;
        let ty = self.check_chain(e, chain);
        Some(Out::plain(ty))
    }

    fn check_chain(&mut self, outer: ExprId, chain: Chain) -> TyId {
        crate::decls::resolve_decl(self.src, self.sema, chain.builder);
        let sigs = self.sema.builders.get(&chain.builder).cloned().unwrap_or_default();
        let ty = self.sema.types.intern(TyKind::Record(chain.builder));
        self.chain_depth += 1;
        if !chain.root_args.is_empty() {
            let span = self.span(chain.root);
            self.err(
                span,
                codes::BUILDER_STEP,
                "A chain starts with `<B>()`, with no arguments.".to_string(),
                "A builder value is made only by a chain: give each field with its step, `.<step>(...)`.",
            );
            self.loose_args(chain.root_args);
        }
        self.record(chain.root_callee, ty, Res::Ctor);
        self.record(chain.root, ty, Res::None);
        let mut counts = vec![0u64; sigs.len()];
        for step in &chain.steps {
            self.record(step.callee, ty, Res::None);
            self.record(step.call, ty, Res::None);
            let Some(i) = sigs.iter().position(|s| s.name == step.name) else {
                let span = self.span(step.callee);
                let names: Vec<String> = sigs.iter().map(|s| s.name.clone()).collect();
                self.err(
                    span,
                    codes::BUILDER_STEP,
                    format!("`{}` is no step of `{}`.", step.name, self.show(ty)),
                    &nearest_tip(step.name, &names),
                );
                self.loose_args(step.args);
                continue;
            };
            counts[i] += 1;
            self.check_step(&sigs[i], step);
        }
        let span = self.span(outer);
        let what = self.show(ty);
        for (sig, &n) in sigs.iter().zip(&counts) {
            let problem = match sig.form {
                StepForm::Once | StepForm::Lambda if sig.required && n == 0 => Some("is never called".to_string()),
                StepForm::Once | StepForm::Lambda if n > 1 => Some(format!("is called {n} times, and takes one call")),
                _ => match (sig.min, sig.max) {
                    (Some(m), _) if n < m => Some(format!("is called {n} times, and needs at least {m}")),
                    (_, Some(m)) if n > m => Some(format!("is called {n} times, and takes at most {m}")),
                    _ => None,
                },
            };
            if let Some(p) = problem {
                self.err(
                    span,
                    codes::BUILDER_COUNT,
                    format!("The step `{}` of `{what}` {p}.", sig.name),
                    "A required step is called once; a list or map step is held to the `min` and `max` of its brackets.",
                );
            }
        }
        self.chain_depth -= 1;
        if self.chain_depth == 0 {
            self.finish_names();
        }
        ty
    }

    fn check_step(&mut self, sig: &StepSig, step: &Step) {
        match sig.form {
            StepForm::Once | StepForm::List => {
                self.check_item(sig.item.unwrap_or(ERROR), step.args, step);
            }
            StepForm::Lambda => {
                let want = sig.item.unwrap_or(ERROR);
                match step.args {
                    [a] if a.label.is_none() => {
                        self.expr_as(a.value, want);
                    }
                    _ => self.step_arity(step, "takes one lambda"),
                }
            }
            StepForm::Names | StepForm::New => match step.args {
                [a] if a.label.is_none() => {
                    let kind = sig.kind.unwrap_or(ERROR);
                    if sig.form == StepForm::New {
                        self.declare_name(kind, a);
                    } else {
                        self.use_name(kind, a);
                    }
                }
                _ => self.step_arity(step, "takes one name"),
            },
            StepForm::Map => {
                let Some((first, rest)) = step.args.split_first() else {
                    self.step_arity(step, "takes the new name first");
                    return;
                };
                self.declare_name(sig.kind.unwrap_or(ERROR), first);
                self.check_item(sig.item.unwrap_or(ERROR), rest, step);
            }
        }
    }

    fn step_arity(&mut self, step: &Step, what: &str) {
        let span = self.span(step.call);
        self.err(
            span,
            codes::ARITY,
            format!("The step `{}` {what}.", step.name),
            "Each call gives one item; its fields go by label when the item is a record.",
        );
        self.loose_args(step.args);
    }

    /// One call's item (`[arg.labels]`, `[arg.one-field]`, `[arg.tuple]`, `[arg.single]`).
    fn check_item(&mut self, item: TyId, args: &[Arg], step: &Step) {
        if item == ERROR {
            self.loose_args(args);
            return;
        }
        let span = self.span(step.call);
        match self.kind(item).clone() {
            TyKind::Record(r) if matches!(decl_of(self.src, r), Decl::Record { .. }) => {
                let fields = match self.sema.info(r).cloned() {
                    Some(DeclInfo::Record { fields }) => fields,
                    _ => return self.loose_args(args),
                };
                let what = format!("`{}`", self.show(item));
                if let [a] = args
                    && let [f] = fields.as_slice()
                {
                    if let Some(label) = &a.label {
                        let value_start = self.span(a.value).start;
                        self.err_edits(
                            a.span,
                            codes::LABEL,
                            format!("`{label}:` is not written: {what} has one field, taken with no label."),
                            "Write the value alone.",
                            vec![wb_base::Edit {
                                range: Span::new(a.span.start, value_start),
                                text: String::new(),
                            }],
                            wb_base::Applicability::Safe,
                        );
                    }
                    self.expr_as(a.value, f.ty);
                    return;
                }
                self.make_fields(&fields, args, &what, span);
            }
            TyKind::Tuple(parts) => {
                if args.len() != parts.len() || args.iter().any(|a| a.label.is_some()) {
                    self.loose_args(args);
                    self.err(
                        span,
                        codes::ARITY,
                        format!("The step `{}` takes {} parts, by position.", step.name, parts.len()),
                        "Write the parts in order, with no labels.",
                    );
                    return;
                }
                for (a, p) in args.iter().zip(&parts) {
                    self.expr_as(a.value, *p);
                }
            }
            _ => match args {
                [a] if a.label.is_none() => {
                    self.expr_as(a.value, item);
                }
                _ => self.step_arity(step, "takes one value"),
            },
        }
    }

    fn bare_name(&mut self, a: &Arg) -> Option<String> {
        if let ExprKind::Ident(n) = &self.ast()[a.value].kind
            && a.label.is_none()
        {
            return Some(n.clone());
        }
        self.expr(a.value, None);
        let span = self.span(a.value);
        self.err(
            span,
            codes::NAME_DECLARED,
            "A name is written as a bare identifier, with no quotes.".to_string(),
            "Write `<name>`, not a string or an expression.",
        );
        None
    }

    fn declare_name(&mut self, kind: TyId, a: &Arg) {
        let Some(n) = self.bare_name(a) else { return };
        self.record(a.value, kind, Res::None);
        let span = self.span(a.value);
        if self.declared.iter().any(|(k, m, _)| *k == kind && *m == n) {
            self.err(
                span,
                codes::NAME_DECLARED,
                format!("`{n}` is declared twice in this Program."),
                "Each name is declared once.",
            );
            return;
        }
        self.declared.push((kind, n, span));
    }

    fn use_name(&mut self, kind: TyId, a: &Arg) {
        let Some(n) = self.bare_name(a) else { return };
        self.record(a.value, kind, Res::None);
        let span = self.span(a.value);
        self.used.push((kind, n, span));
    }

    /// At the end of a Program, every name used is one the Program declares (`[name.scope]`:
    /// names may be used before the call that declares them).
    fn finish_names(&mut self) {
        let used = std::mem::take(&mut self.used);
        let declared = std::mem::take(&mut self.declared);
        for (kind, n, span) in used {
            if declared.iter().any(|(k, m, _)| *k == kind && *m == n) {
                continue;
            }
            let all: Vec<String> = declared
                .iter()
                .filter(|(k, _, _)| *k == kind)
                .map(|(_, m, _)| m.clone())
                .collect();
            let shown = self.show(kind);
            self.err(
                span,
                codes::NAME_UNKNOWN,
                format!("`{n}` is not a `{shown}` this Program declares."),
                &nearest_tip(&n, &all),
            );
        }
    }
}

/// The tip for a name no one declared: the nearest, and all of them when there are 20 or fewer
/// (`[decide.did-you-mean]`).
pub(crate) fn nearest_tip(name: &str, names: &[String]) -> String {
    if names.is_empty() {
        return "No name of this kind is declared yet.".to_string();
    }
    let best = names.iter().min_by_key(|n| distance(name, n)).expect("nonempty");
    let mut tip = format!("Did you mean `{best}`?");
    if names.len() <= 20 {
        tip.push_str(&format!(" The names are: {}.", names.join(", ")));
    }
    tip
}

/// The edit distance between two spellings.
fn distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut cur = vec![i];
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            cur.push((prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost));
        }
        prev = cur;
    }
    prev[b.len()]
}
