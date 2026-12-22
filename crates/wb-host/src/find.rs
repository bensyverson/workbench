//! Finding the set a checked Program uses: each row of the table has a finder that reads the checked tree, so nothing
//! declares it (`[host.by-use]`).

use crate::capability::{CapabilitySet, DEFS, Def};
use bench_check::{Checked, DeclInfo, DeclRef, LanguageInfo, TyKind, request_effect};

/// The set `lang` uses, by the table [`DEFS`].
pub fn uses_of_language(ck: &Checked, lang: &LanguageInfo) -> CapabilitySet {
    uses_with(&DEFS, ck, lang)
}

/// The set `lang` uses by `defs` (a test passes its own rows).
pub fn uses_with(defs: &[Def], ck: &Checked, lang: &LanguageInfo) -> CapabilitySet {
    defs.iter().filter(|d| (d.find)(ck, lang)).map(|d| d.cap).collect()
}

/// The set of the Program held by the `let` `decl` (a workbench's part, or a Program run alone): that of its `language`
/// block. A `let` that holds no Program uses nothing.
pub fn uses_of_program(ck: &Checked, decl: DeclRef) -> CapabilitySet {
    uses_of_program_with(&DEFS, ck, decl)
}

/// [`uses_of_program`] by the table `defs`.
pub fn uses_of_program_with(defs: &[Def], ck: &Checked, decl: DeclRef) -> CapabilitySet {
    match language_of(ck, decl) {
        Some(lang) => uses_with(defs, ck, lang),
        None => CapabilitySet::new(),
    }
}

/// The `language` block of the Program the `let` `decl` holds; `None` for a `let` that holds no Program.
pub fn language_of(ck: &Checked, decl: DeclRef) -> Option<&LanguageInfo> {
    let Some(DeclInfo::Const { ty }) = ck.decl(decl) else {
        return None;
    };
    let TyKind::Record(root) = ck.types.kind(*ty) else {
        return None;
    };
    ck.languages.iter().find(|l| l.root == *root)
}

/// The top-level `let` called `name` (a workbench's part, `[wb.part-let]`), in the first file that has one.
pub fn let_named(ck: &Checked, name: &str) -> Option<DeclRef> {
    ck.files.iter().enumerate().find_map(|(fi, f)| {
        (0..f.decls.len() as u32)
            .map(|index| DeclRef {
                file: bench_check::FileId(fi as u32),
                index,
            })
            .find(|d| ck.decl_name(*d) == Some(name) && matches!(ck.decl(*d), Some(DeclInfo::Const { .. })))
    })
}

/// `host.date`: a `step` parameter of the `host` package's `WallTime` (HOST.md `[host.date]`; the checker's A095 holds
/// the rules around it).
pub(crate) fn date(ck: &Checked, lang: &LanguageInfo) -> bool {
    let Some(step) = lang.hooks.iter().find(|h| h.name == "step") else {
        return false;
    };
    step.sig.params.iter().any(|p| is_host_type(ck, p.ty, "WallTime"))
}

/// `host.store`: a `persist` field of the record `init` returns (`[host.persist]`; the checker's A092 keeps the mark off
/// every other record).
pub(crate) fn store(ck: &Checked, lang: &LanguageInfo) -> bool {
    let Some(init) = lang.hooks.iter().find(|h| h.name == "init") else {
        return false;
    };
    !bench_check::kept_fields(ck, init.sig.ret).is_empty()
}

/// `host.file.pick`: a `step` input of the `host` package's `File` (a `.file` Control and the `pick` and `drop`
/// gestures play one; nothing else can give a Program a `File`).
pub(crate) fn file_pick(ck: &Checked, lang: &LanguageInfo) -> bool {
    let Some(step) = lang.hooks.iter().find(|h| h.name == "step") else {
        return false;
    };
    step.sig.params.iter().any(|p| match ck.types.kind(p.ty) {
        TyKind::List { elem, .. } => is_host_type(ck, *elem, "File"),
        _ => is_host_type(ck, p.ty, "File"),
    })
}

/// `host.file.save`: a `step` list of the `host` package's `Save`, which only an event output can be (`[host.effect]`;
/// the checker's A099 refuses a request as an input).
pub(crate) fn file_save(ck: &Checked, lang: &LanguageInfo) -> bool {
    sends(ck, lang, &["Save"])
}

/// `host.image`: a `step` list of the `host` package's `Decode` or `Encode` (`[host.decode]`).
pub(crate) fn image(ck: &Checked, lang: &LanguageInfo) -> bool {
    sends(ck, lang, &["Decode", "Encode"])
}

/// `host.net.call`: a `step` list of the `host` package's `Fetch` (`[host.fetch]`).
pub(crate) fn net_call(ck: &Checked, lang: &LanguageInfo) -> bool {
    sends(ck, lang, &["Fetch"])
}

/// `host.model`: a `step` list of the `host` package's `Ask` (`[host.model]`).
pub(crate) fn model(ck: &Checked, lang: &LanguageInfo) -> bool {
    sends(ck, lang, &["Ask"])
}

/// `host.tool`: a `step` list of the `host` package's `Invoke` (`[host.invoke]`).
pub(crate) fn tool(ck: &Checked, lang: &LanguageInfo) -> bool {
    sends(ck, lang, &["Invoke"])
}

/// Whether `step` has a list of one of the request records `names`.
fn sends(ck: &Checked, lang: &LanguageInfo, names: &[&str]) -> bool {
    let Some(step) = lang.hooks.iter().find(|h| h.name == "step") else {
        return false;
    };
    step.sig.params.iter().any(|p| match ck.types.kind(p.ty) {
        TyKind::List { elem, .. } => request_effect(ck, *elem).is_some_and(|e| names.contains(&e.request)),
        _ => false,
    })
}

/// Whether `ty` is the record `name` of the built-in `host` package.
fn is_host_type(ck: &Checked, ty: bench_check::TyId, name: &str) -> bool {
    let TyKind::Record(d) = ck.types.kind(ty) else {
        return false;
    };
    ck.file(d.file).pkg.as_deref() == Some("host") && ck.decl_name(*d) == Some(name)
}

/// The set of the Programs held by the `let`s called `names` (a workbench's parts, `[wb.part-let]`): the union of each
/// one's, so a part's capabilities belong to the workbench (WORKBENCH.md). A name no `let` holds adds nothing.
pub fn uses_of_parts<'n>(ck: &Checked, names: impl IntoIterator<Item = &'n str>) -> CapabilitySet {
    uses_of_parts_with(&DEFS, ck, names)
}

/// [`uses_of_parts`] by the table `defs`.
pub fn uses_of_parts_with<'n>(defs: &[Def], ck: &Checked, names: impl IntoIterator<Item = &'n str>) -> CapabilitySet {
    let mut set = CapabilitySet::new();
    for name in names {
        if let Some(d) = let_named(ck, name) {
            set.extend(&uses_of_program_with(defs, ck, d));
        }
    }
    set
}

/// The set of every Program the entry file's `let`s hold: what a page built from the file offers to use.
pub fn uses_of_entry(ck: &Checked) -> CapabilitySet {
    let Some(entry) = ck.files.first() else {
        return CapabilitySet::new();
    };
    let mut set = CapabilitySet::new();
    for index in 0..entry.decls.len() as u32 {
        let d = DeclRef {
            file: bench_check::FileId(0),
            index,
        };
        set.extend(&uses_of_program(ck, d));
    }
    set
}
