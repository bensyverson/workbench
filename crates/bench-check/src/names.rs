//! Names in a Program (MODULES.md "Names a Program declares"): a bare identifier in a place typed
//! `<Name>` is that kind's name, inside one Program's `let` (`[name.place]`, `[settle.name-where]`),
//! and a read of a builder's name map that cannot miss (`[name.read]`, `[decide.plain-read]`).

use crate::checked::*;
use crate::cx::Cx;
use crate::expr::Out;
use crate::sema::decl_of;
use crate::ty::*;
use bench_syntax::ast::*;
use wb_base::Span;

impl Cx<'_> {
    /// The kind a bare `name` is a name of at a place typed `exp`: inside a Program's chain, a place
    /// typed `<Name>`, unless a local of that kind has the spelling (`[decide.name-vs-local]`).
    pub(crate) fn name_place(&self, name: &str, exp: Option<TyId>) -> Option<TyId> {
        if self.chain_depth == 0 {
            return None;
        }
        let t = exp?;
        let kind = self.sema.types.optional_inner(t).unwrap_or(t);
        if !matches!(self.sema.types.kind(kind), TyKind::NameKind(_)) {
            return None;
        }
        match self.find_local(name) {
            Some(id) if self.locals[id.0 as usize].ty == kind => None,
            _ => Some(kind),
        }
    }

    /// The message and tip for a name another file does not give: private to its file, or `pub`
    /// only within a package (`[pkg.export]`), or missing.
    pub(crate) fn unexported(&self, f: FileId, name: &str) -> (String, String) {
        let file = &self.src.files[f.0 as usize];
        let private = self.src.scopes[f.0 as usize].own.get(name).is_some();
        let from = match &file.pkg {
            Some(p) if file.package => format!("package `{p}`"),
            _ => format!("`{}`", file.path),
        };
        let msg = if private {
            format!("`{name}` is not shared beyond {from}.")
        } else {
            format!("{from} has no `{name}`.")
        };
        let tip = if file.package {
            "A package gives only what is marked `export`; `pub` shares a name within the package."
        } else {
            "Names are shared with `pub`."
        };
        (msg, tip.to_string())
    }

    /// A name written where its kind is expected: it is used here, and the Program must declare it.
    pub(crate) fn name_use(&mut self, name: &str, span: Span, kind: TyId) -> Out {
        self.used.push((kind, name.to_string(), span));
        Out::new(kind, Res::Name)
    }

    /// The type a map read gives when the key is a kind that carries a type: each entry's `<T>` is
    /// its key's type, or `<Name>.Value` when the key is an untyped name (`[typed.read]`).
    pub(crate) fn entry_read(&mut self, key: TyId, value: TyId, index_ty: TyId) -> TyId {
        let TyKind::NameKind(d) = self.sema.types.kind(key).clone() else {
            return value;
        };
        if !self.sema.types.has_entry(value, d) {
            return value;
        }
        let with = match self.sema.types.kind(index_ty).clone() {
            TyKind::TypedName(_, x) => x,
            _ => self.sema.types.intern(TyKind::NameValue(d)),
        };
        self.sema.types.subst_entry(value, d, with)
    }

    /// The kind whose per-entry `<T>` a literal's place is.
    pub(crate) fn entry_place(&self, exp: Option<TyId>) -> Option<DeclRef> {
        let t = exp?;
        match self.sema.types.kind(self.sema.types.optional_inner(t).unwrap_or(t)) {
            TyKind::Entry(d) => Some(*d),
            _ => None,
        }
    }

    /// A number literal where a per-entry `<T>` is expected takes the core's default, `int` or
    /// `f64`, which the kind must list (`[settle.typed-literal]`).
    pub(crate) fn entry_literal(&mut self, e: ExprId, exp: Option<TyId>) -> TyId {
        let d = self.entry_place(exp).expect("an entry place");
        let default = match &self.ast()[e].kind {
            ExprKind::Int { .. } => INT,
            _ => F64,
        };
        let Decl::Name { kind, .. } = decl_of(self.src, d) else {
            return ERROR;
        };
        let listed: Vec<TyId> = kind
            .listed
            .iter()
            .map(|t| crate::typeres::resolve_type(self.src, self.sema, d.file, &[], *t))
            .collect();
        if !listed.contains(&default) {
            let (span, shown) = (self.span(e), self.show(default));
            self.err(
                span,
                crate::codes::LITERAL_RANGE,
                format!("This literal is `{shown}`, which the kind does not list."),
                "Write the type you mean: `0.0`, or `f64(<x>)`.",
            );
            return ERROR;
        }
        exp.map(|t| self.sema.types.optional_inner(t).unwrap_or(t))
            .unwrap_or(ERROR)
    }

    /// `<p>.<f>[<n>]` where `<f>` is a builder's map declaring `<n>`'s kind: a plain read when the
    /// kind is declared only there, is not `shared`, and the builder is the one root a Program has
    /// (`[decide.plain-read]`).
    pub(crate) fn plain_name_read(&self, object: ExprId) -> bool {
        let ast = self.ast();
        let ExprKind::Member {
            object: owner, name, ..
        } = &ast[object].kind
        else {
            return false;
        };
        let Some(info) = self.info(*owner) else { return false };
        let TyKind::Record(b) = self.sema.types.kind(info.ty).clone() else {
            return false;
        };
        let Some(steps) = self.sema.builders.get(&b) else {
            return false;
        };
        let Some(step) = steps.iter().find(|s| &s.name == name) else {
            return false;
        };
        let (StepForm::Map, Some(kind)) = (step.form, step.kind) else {
            return false;
        };
        let TyKind::NameKind(k) = self.sema.types.kind(kind).clone() else {
            return false;
        };
        if matches!(decl_of(self.src, k), Decl::Name { kind: nk, .. } if nk.shared) {
            return false;
        }
        // The only field, anywhere, that declares the kind.
        let declaring = self
            .sema
            .builders
            .values()
            .flat_map(|v| v.iter())
            .filter(|s| matches!(s.form, StepForm::Map | StepForm::New) && s.kind == Some(kind))
            .count();
        declaring == 1 && self.is_language_root(b)
    }

    /// A `language`'s root builder that no other builder holds in a field.
    fn is_language_root(&self, b: DeclRef) -> bool {
        let Some(ty) = self.sema.types.find(&TyKind::Record(b)) else {
            return false;
        };
        self.sema.roots.contains(&b)
            && !self
                .sema
                .builders
                .iter()
                .any(|(_, steps)| steps.iter().any(|s| s.item == Some(ty)))
    }
}
