#![doc = include_str!("../README.md")]

mod advice;
mod advice_match;
mod builtin;
mod call;
mod chain;
mod check_count;
pub mod checked;
pub mod codes;
mod compare;
mod core_table;
mod corecall;
mod ctor;
mod cx;
mod decls;
mod effect;
mod expr;
mod fix;
mod flow;
mod format;
mod frames;
mod handles;
mod infer;
mod member;
mod modaction;
mod modbuilder;
mod modcheck;
mod modcontrol;
mod moddata;
mod modfile;
mod modlang;
mod modname;
mod modparams;
mod modpartial;
mod modpath;
mod modports;
mod modui;
mod names;
mod ops;
mod pat;
mod persist;
mod ranges;
mod reads;
mod recur;
mod scope;
mod sema;
mod sigcall;
mod source;
mod stmt;
pub mod ty;
mod typeres;
pub mod visit;

pub use builtin::is_builtin as is_builtin_package;
pub use builtin::names as builtin_package_names;
pub use check_count::checks_on_this_thread;
pub use checked::*;
pub use effect::{EFFECTS, Effect, OnLoss, outcome_effect, request_effect};
pub use fix::{AppliedFix, FixOptions, Fixed, FixedFile, MAX_PASSES, Stop, fix};
pub use format::{Format, Hex, MAX_DECIMALS, MAX_HEX_WIDTH};
pub use moddata::name_problem;
pub use persist::{KeptField, PERSIST_CAP, PERSIST_TEXT, keep_fields, kept_fields};
pub use reads::StateReads;
pub use source::{MemorySources, PackageNote, SourceProvider, glob_stem};
pub use ty::{Fails, FloatTy, IntTy, TyId, TyKind, Types};

use bench_syntax::parse;
use sema::Sema;
use source::{SourceFile, load};

/// The file name the core library has in a program (the last file).
pub const CORE_PATH: &str = core_table::CORE_PATH;

/// Checks a program: the entry file and every file and package it uses, found through
/// `provider`. Never panics; every problem is a diagnostic.
pub fn check(entry_path: &str, entry_text: &str, provider: &dyn SourceProvider) -> Checked {
    check_with_core(entry_path, entry_text, provider, "")
}

/// [`check`] with `host_decls` added to the core file: signatures written as the core's are (`fn name(x: T) -> U {}`),
/// which the host that runs the program answers itself (`bench_eval::HostCalls`).
pub fn check_with_core(entry_path: &str, entry_text: &str, provider: &dyn SourceProvider, host_decls: &str) -> Checked {
    check_count::note_check();
    let mut diags: Vec<FileDiagnostic> = Vec::new();
    let mut src = load(entry_path, entry_text, provider, &mut diags);
    // The core is the last file: its declarations are the built-in signatures.
    let core_file = FileId(src.files.len() as u32);
    src.files.push(SourceFile {
        path: CORE_PATH.to_string(),
        package: true,
        pkg: None,
        text: String::new(),
        parsed: parse(&(core_table::core_source() + host_decls)),
        uses: Vec::new(),
    });
    let user_files = src.files.len() - 1;
    for (i, f) in src.files.iter().enumerate().take(user_files) {
        for d in &f.parsed.diagnostics {
            diags.push(FileDiagnostic {
                file: FileId(i as u32),
                diagnostic: d.clone(),
            });
        }
    }
    let mut scopes = scope::collect_own(&src.files, core_file, &mut diags);
    scope::resolve_uses(&src.files[..user_files], &mut scopes[..user_files], &mut diags);
    scope::check_package_exports(&src.files[..user_files], &scopes[..user_files], &mut diags);
    src.scopes = scopes;

    let mut sema = Sema::new(&src, core_file);
    sema.core = core_table::index_core(&src.files[core_file.0 as usize].parsed.file.decls, core_file);
    let all: Vec<DeclRef> = src
        .files
        .iter()
        .enumerate()
        .flat_map(|(fi, f)| {
            (0..f.parsed.file.decls.len()).map(move |di| DeclRef {
                file: FileId(fi as u32),
                index: di as u32,
            })
        })
        .collect();
    for &d in &all {
        if src.is_broken(d.file) {
            sema.set_slot(d, sema::Slot::Done(DeclInfo::Invalid));
        } else {
            decls::resolve_decl(&src, &mut sema, d);
        }
    }
    decls::check_record_cycles(&src, &mut sema);
    for &d in &all {
        if d.file != core_file && !src.is_broken(d.file) {
            decls::check_decl(&src, &mut sema, d);
        }
    }
    for fi in 0..src.files.len() {
        let f = FileId(fi as u32);
        if f != core_file && !src.is_broken(f) {
            modports::check_case_limit_places(&src, &mut sema, f);
        }
    }
    persist::check(&src, &mut sema);
    frames::check_tag_places(&src, &mut sema);
    handles::check_every_part(&src, &mut sema);
    modcheck::check_build_only(&src, &mut sema);
    modpath::check_path_kept(&src, &mut sema);
    modparams::check_param_names(&src, &mut sema);
    modpartial::check_partial_builder(&src, &mut sema);
    recur::check_polymorphic_recursion(&mut sema);
    let (const_order, const_needs) = decls::const_order(&src, &mut sema);
    let language_frames = sema
        .languages
        .iter()
        .map(|l| (l.decl, handles::part_frames(&src, l)))
        .collect();
    let mut checked = assemble(src, sema, diags, core_file, (const_order, const_needs), language_frames);
    flow::run(&mut checked);
    advice::run(&mut checked);
    checked
}

/// Checks one file with no imports.
pub fn check_source(text: &str) -> Checked {
    check("main.bench", text, &MemorySources::new())
}

fn assemble(
    src: source::Sources,
    sema: Sema,
    mut diags: Vec<FileDiagnostic>,
    core_file: FileId,
    (const_order, const_needs): (Vec<DeclRef>, wb_base::OrderedMap<DeclRef, Vec<DeclRef>>),
    language_frames: wb_base::OrderedMap<DeclRef, Vec<String>>,
) -> Checked {
    let Sema {
        types,
        files: tables,
        diags: found,
        builders,
        languages,
        uis,
        data_files,
        data_bytes,
        data_names,
        data_globs,
        data_glob_files,
        data_sources,
        ..
    } = sema;
    diags.extend(found);
    // Findings of one file are sorted by where they start; a stable sort keeps the order they
    // were found in for equal starts. A finding made twice (a body reached twice) is kept once.
    diags.sort_by_key(|d| (d.file, d.diagnostic.range.start));
    let mut seen: wb_base::OrderedMap<(FileId, usize, usize, String, String), ()> = wb_base::OrderedMap::new();
    let mut unique: Vec<FileDiagnostic> = Vec::new();
    for d in diags {
        let key = (
            d.file,
            d.diagnostic.range.start,
            d.diagnostic.range.end,
            d.diagnostic.code.clone(),
            d.diagnostic.message.clone(),
        );
        if seen.insert(key, ()).is_none() {
            unique.push(d);
        }
    }
    let files = src
        .files
        .into_iter()
        .zip(tables)
        .map(|(f, t)| CheckedFile {
            path: f.path,
            package: f.package,
            pkg: f.pkg,
            text: f.text,
            parsed: f.parsed,
            decls: t
                .decls
                .into_iter()
                .map(|s| match s {
                    sema::Slot::Done(i) => i,
                    _ => DeclInfo::Invalid,
                })
                .collect(),
            bodies: t.bodies,
            exprs: t.exprs,
            patterns: t.patterns,
            stmts: t.stmts,
            narrow_uses: t.narrow_uses,
            gpu_sites: t.gpu_sites,
            tags: t.tags,
            aliases: t.aliases,
        })
        .collect();
    Checked {
        files,
        types,
        core_file,
        const_order,
        const_needs,
        diagnostics: unique,
        builders,
        languages,
        uis,
        data_files,
        data_bytes,
        data_names,
        data_globs,
        data_glob_files,
        data_sources,
        language_frames,
    }
}
