//! Names in a Program (MODULES.md "Names a Program declares"): a bare identifier in a place typed
//! `<Name>` is that kind's name, inside one Program's `let` (`[name.place]`, `[settle.name-where]`),
//! and a read of a builder's name map that cannot miss (`[name.read]`, `[decide.plain-read]`).

use crate::checked::*;
use crate::codes;
use crate::cx::Cx;
use crate::expr::Out;
use crate::sema::decl_of;
use crate::ty::*;
use bench_syntax::ast::*;
use wb_base::Span;

impl Cx<'_> {
    /// The kind a bare `name` is a name of at a place typed `exp`: inside a Program's chain, a place
    /// typed `<Name>`, unless a local of that kind has the spelling (`[decide.name-vs-local]`).
    pub(crate) fn name_place(&mut self, name: &str, exp: Option<TyId>) -> Option<(TyId, TyId)> {
        if self.chain_depth == 0 {
            return None;
        }
        let t = exp?;
        let kind = self.sema.types.optional_inner(t).unwrap_or(t);
        // A place typed `<Name><f64>` takes the kind's bare name too (`[typed.is-a-name]`).
        let plain = match self.sema.types.kind(kind).clone() {
            TyKind::NameKind(_) => kind,
            TyKind::TypedName(d, _) => self.sema.types.intern(TyKind::NameKind(d)),
            _ => return None,
        };
        // A typed name is a name of its kind (`[typed.is-a-name]`): a `<Name><f64>` local fits a place
        // that takes any name of the kind.
        let fits = |cx: &Self, ty: TyId| {
            ty == kind
                || ty == plain
                || (kind == plain
                    && matches!(cx.sema.types.kind(ty), TyKind::TypedName(d, _) if matches!(cx.sema.types.kind(plain), TyKind::NameKind(p) if p == d)))
        };
        match self.find_local(name) {
            Some(id) if fits(self, self.locals[id.0 as usize].ty) => None,
            _ => {
                // Where a place takes any name of the kind, the name still has the type its declaring
                // field fixed (`[typed.declaring-field]`): a read of it gives that type.
                let place = match (self.sema.types.kind(plain).clone(), kind == plain) {
                    (TyKind::NameKind(d), true) => self
                        .name_types
                        .iter()
                        .find(|(k, m, _)| *k == plain && m == name)
                        .map_or(kind, |(_, _, x)| self.sema.types.intern(TyKind::TypedName(d, *x))),
                    _ => kind,
                };
                Some((plain, place))
            }
        }
    }

    /// The names of a data kind, when the host held its file and it was read (`[settle.data-checked]`);
    /// `None` when they are not known, and the build reads the file.
    pub(crate) fn data_names_of(&mut self, d: DeclRef) -> Option<Vec<String>> {
        crate::decls::resolve_decl(self.src, self.sema, d);
        self.sema.data_names.get(&d).cloned()
    }

    /// `<Name>.<id>` or `.<id>` written in module code for a data kind: a name the file does not list
    /// is refused with the nearest (`[dataname.in-module]`, `[dataname.typo]`).
    pub(crate) fn data_name(&mut self, d: DeclRef, name: &str, kind: TyId, span: Span) -> Out {
        if let Some(names) = self.data_names_of(d)
            && !names.iter().any(|n| n == name)
        {
            let shown = self.show(kind);
            self.err(
                span,
                codes::NAME_UNKNOWN,
                format!("`{name}` is not a `{shown}` its file lists."),
                &crate::chain::nearest_tip(name, &names),
            );
            return Out::plain(ERROR);
        }
        Out::new(kind, Res::Name)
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
        let same_package = file.package && self.src.files[self.file.0 as usize].pkg == file.pkg;
        let tip = if same_package {
            "Mark it `pub` to share it with the package's other files."
        } else if file.package {
            "A package gives only what is marked `export`; `pub` shares a name within the package."
        } else {
            "Names are shared with `pub`."
        };
        (msg, tip.to_string())
    }

    /// A name written where its kind is expected: it is used here, and the Program must declare it.
    pub(crate) fn name_use(&mut self, name: &str, span: Span, kind: TyId, place: TyId) -> Out {
        self.used.push((kind, name.to_string(), span));
        Out::new(place, Res::Name)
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

    /// A literal where a per-entry `<T>` is expected is refused: it stands for one only as the
    /// result of a lambda in a typed map field, which `declare_by_result` checks apart
    /// (`[settle.typed-literal]`).
    pub(crate) fn entry_literal(&mut self, e: ExprId, _exp: Option<TyId>) -> TyId {
        let span = self.span(e);
        self.err(
            span,
            crate::codes::MISMATCH,
            "A literal is no per-entry value here.".to_string(),
            "A literal stands for a per-entry `T` only as a lambda's result in a `[<Name><T>: (<P>) -> <T>]` field; elsewhere write the typed value (`f64(<x>)`) or read it from a name.",
        );
        ERROR
    }

    /// The types a kind of name lists.
    pub(crate) fn listed_types(&mut self, d: DeclRef) -> Vec<TyId> {
        let Decl::Name { kind, .. } = decl_of(self.src, d) else {
            return Vec::new();
        };
        kind.listed
            .iter()
            .map(|t| crate::typeres::resolve_type(self.src, self.sema, d.file, &[], *t))
            .collect()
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
        declaring + self.case_declarations(k) == 1 && self.is_language_root(b)
    }

    /// How many fields of the cases of union-list fields declare the kind `k` (`new <Name>`,
    /// `[new <Name>]`, `[<Name>: <T>]`).
    fn case_declarations(&self, k: DeclRef) -> usize {
        let types = &self.sema.types;
        let kind_of = |t: TyId| match types.kind(t) {
            TyKind::NameKind(d) | TyKind::TypedName(d, _) => Some(*d),
            TyKind::List { elem, .. } => match types.kind(*elem) {
                TyKind::NameKind(d) | TyKind::TypedName(d, _) => Some(*d),
                _ => None,
            },
            TyKind::Map(key, _, _) => match types.kind(*key) {
                TyKind::NameKind(d) => Some(*d),
                _ => None,
            },
            _ => None,
        };
        let mut seen: Vec<DeclRef> = Vec::new();
        let mut n = 0;
        for s in self.sema.builders.values().flat_map(|v| v.iter()) {
            let Some(TyKind::Union(u)) = s.item.map(|t| types.kind(t).clone()) else {
                continue;
            };
            if s.form != StepForm::UnionList || seen.contains(&u) {
                continue;
            }
            seen.push(u);
            if let Some(DeclInfo::Union { cases }) = self.sema.info(u) {
                n += cases
                    .iter()
                    .flat_map(|c| c.fields.iter())
                    .filter(|f| f.declares && kind_of(f.ty) == Some(k))
                    .count();
            }
        }
        n
    }

    /// A `language`'s root builder that no other builder holds in a field.
    fn is_language_root(&self, b: DeclRef) -> bool {
        let Some(ty) = self.sema.types.find(&TyKind::Record(b)) else {
            return false;
        };
        self.is_root_builder(b)
            && !self
                .sema
                .builders
                .iter()
                .any(|(_, steps)| steps.iter().any(|s| s.item == Some(ty)))
    }
}
