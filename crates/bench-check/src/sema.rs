//! The checker's mutable state: the type interner, what each declaration resolved to, the
//! side tables and the findings.

use crate::checked::*;
use crate::codes;
use crate::core_table::CoreIndex;
use crate::source::Sources;
use crate::ty::Types;
use bench_syntax::ast::{Decl, ExprId};
use wb_base::{Diagnostic, OrderedMap, Severity, Span};

pub(crate) fn diagnostic(code: &str, message: String, tip: &str, range: Span) -> Diagnostic {
    let severity = codes::CODES.iter().find(|c| c.code == code).map(|c| c.severity);
    debug_assert!(severity.is_some(), "unregistered code {code}");
    Diagnostic {
        code: code.to_string(),
        severity: severity.unwrap_or(Severity::Error),
        message,
        tip: tip.to_string(),
        range,
        edits: Vec::new(),
        applicability: wb_base::Applicability::Safe,
    }
}

/// A declaration's state while resolving: aliases and constants resolve on demand, so a use may
/// meet one half way (a cycle).
pub(crate) enum Slot {
    Pending,
    InProgress,
    Done(DeclInfo),
}

pub(crate) struct FileSema {
    pub decls: Vec<Slot>,
    /// Whether the body, value or defaults of each declaration were checked.
    pub checked: Vec<bool>,
    pub bodies: Vec<BodyInfo>,
    pub exprs: Vec<Option<ExprInfo>>,
    pub patterns: Vec<Option<PatInfo>>,
    pub stmts: Vec<Option<StmtInfo>>,
    pub narrow_uses: Vec<ExprId>,
    pub gpu_sites: Vec<crate::checked::GpuSite>,
    pub tags: Vec<(bench_syntax::ast::TypeId, FrameTag)>,
    pub aliases: Vec<(bench_syntax::ast::TypeId, DeclRef)>,
}

pub(crate) struct Sema {
    pub types: Types,
    pub files: Vec<FileSema>,
    pub core_file: FileId,
    pub core: CoreIndex,
    pub diags: Vec<FileDiagnostic>,
    /// The constants and functions each declaration's code mentions, for the constants' order.
    pub deps: OrderedMap<DeclRef, Vec<DeclRef>>,
    /// How many aliases are being resolved inside one another.
    pub alias_depth: u32,
    /// Calls of one generic function of yours from another, for `recur`.
    pub generic_calls: Vec<crate::recur::GenericCall>,
    /// The steps of each builder (`modbuilder.rs`).
    pub builders: OrderedMap<DeclRef, Vec<StepSig>>,
    /// The functions a chain calls as steps (`[step.function]`), for `[decide.partial-builder]`.
    pub step_fns: Vec<DeclRef>,
    /// The type of `<n>.entry` for each data name kind (`[dataname.entry]`).
    /// The hook of a `language` block being checked.
    pub current_hook: Option<&'static str>,
    /// What the build-time hooks (`check`, `describe`) call, for `[check.build-only]`.
    pub check_deps: Vec<DeclRef>,
    /// What the run-time hooks (`clock`, `init`, `step`, `text`) call.
    pub run_deps: Vec<DeclRef>,
    /// Inside a lambda written in a top-level `let`: it runs while a Program plays (`[decide.build-only-code]`).
    pub program_lambda: bool,
    /// Each call of `reads` or `site` outside a hook: the function holding it, the file and where.
    pub reads_sites: Vec<(DeclRef, FileId, wb_base::Span, crate::modcheck::BuildOnly)>,
    pub data_entry: OrderedMap<DeclRef, crate::ty::TyId>,
    /// The decoded JSON of each `file` declaration whose data file the host held and that decoded
    /// into its type (`[settle.data-checked]`).
    pub data_files: OrderedMap<DeclRef, wb_base::Value>,
    /// The bytes of each `file <c>: Bytes` the host held (`[file.bytes]`).
    pub data_bytes: OrderedMap<DeclRef, Vec<u8>>,
    /// The names of each `name ... from` kind whose file was read, in file order (`[dataname.typo]`).
    pub data_names: OrderedMap<DeclRef, Vec<String>>,
    /// The files each glob `file` declaration matched, when the host could list them.
    pub data_globs: OrderedMap<DeclRef, Vec<String>>,
    /// Each glob `file` declaration's files by name without the extension, in path order: the decoded
    /// JSON, or the text of a text glob. Only when every matched file was served.
    pub data_glob_files: OrderedMap<DeclRef, OrderedMap<String, wb_base::Value>>,
    /// The `file` constant each data name kind reads its names from.
    pub data_sources: OrderedMap<DeclRef, DeclRef>,
    /// The root builder of each package's `language` block.
    pub roots: Vec<DeclRef>,
    /// The names each Program (a `let` of a language's root builder) declared, by kind, for a
    /// handle path to read (`<part>.in.<port>.<name>`).
    pub program_names: OrderedMap<DeclRef, Vec<(crate::ty::TyId, String)>>,
    /// The part `let`s a `.part(...)` took, for B020.
    pub parted: Vec<DeclRef>,
    /// Each `language` block and its hooks, for `Checked::languages`.
    pub languages: Vec<LanguageInfo>,
    /// Each `ui` block, for `Checked::uis`.
    pub uis: Vec<UiInfo>,
    /// The Controls each `ui` block declares, with their types (`[ui.names]`): read on demand, then
    /// set by `check_ui` once each entry is checked (a to-Control is `Control<Value<T>>`).
    pub ui_controls: OrderedMap<DeclRef, Vec<(String, crate::ty::TyId)>>,
    /// While a `ui` block's `page` entry is checked: the block and the views and panels it declares, which the
    /// entry names bare (`[ui.page]`).
    pub page_views: Option<(DeclRef, Vec<String>)>,
}

impl Sema {
    pub fn new(src: &Sources, core_file: FileId) -> Sema {
        let files = src
            .files
            .iter()
            .map(|f| FileSema {
                decls: f.parsed.file.decls.iter().map(|_| Slot::Pending).collect(),
                checked: vec![false; f.parsed.file.decls.len()],
                bodies: f.parsed.file.decls.iter().map(|_| BodyInfo::default()).collect(),
                exprs: vec![None; f.parsed.ast.exprs.len()],
                patterns: vec![None; f.parsed.ast.patterns.len()],
                stmts: vec![None; f.parsed.ast.stmts.len()],
                narrow_uses: Vec::new(),
                gpu_sites: Vec::new(),
                tags: Vec::new(),
                aliases: Vec::new(),
            })
            .collect();
        Sema {
            types: Types::new(),
            files,
            core_file,
            core: CoreIndex::default(),
            diags: Vec::new(),
            deps: OrderedMap::new(),
            alias_depth: 0,
            generic_calls: Vec::new(),
            builders: OrderedMap::new(),
            step_fns: Vec::new(),
            languages: Vec::new(),
            uis: Vec::new(),
            ui_controls: OrderedMap::new(),
            page_views: None,
            data_entry: OrderedMap::new(),
            data_files: OrderedMap::new(),
            data_bytes: OrderedMap::new(),
            data_names: OrderedMap::new(),
            data_globs: OrderedMap::new(),
            data_glob_files: OrderedMap::new(),
            data_sources: OrderedMap::new(),
            current_hook: None,
            check_deps: Vec::new(),
            run_deps: Vec::new(),
            program_lambda: false,
            reads_sites: Vec::new(),
            roots: Vec::new(),
            program_names: OrderedMap::new(),
            parted: Vec::new(),
        }
    }

    pub fn err(&mut self, file: FileId, code: &str, span: Span, message: String, tip: &str) {
        self.diags.push(FileDiagnostic {
            file,
            diagnostic: diagnostic(code, message, tip, span),
        });
    }

    /// A finding that also says how to fix it mechanically.
    #[allow(clippy::too_many_arguments)]
    pub fn err_edits(
        &mut self,
        file: FileId,
        code: &str,
        span: Span,
        message: String,
        tip: &str,
        edits: Vec<wb_base::Edit>,
        applicability: wb_base::Applicability,
    ) {
        let mut diagnostic = diagnostic(code, message, tip, span);
        diagnostic.edits = edits;
        diagnostic.applicability = applicability;
        self.diags.push(FileDiagnostic { file, diagnostic });
    }

    pub fn slot(&self, d: DeclRef) -> Option<&Slot> {
        self.files.get(d.file.0 as usize)?.decls.get(d.index as usize)
    }

    /// A resolved declaration, if it is done and not refused.
    pub fn info(&self, d: DeclRef) -> Option<&DeclInfo> {
        match self.slot(d)? {
            Slot::Done(DeclInfo::Invalid) => None,
            Slot::Done(i) => Some(i),
            _ => None,
        }
    }

    pub fn set_slot(&mut self, d: DeclRef, slot: Slot) {
        if let Some(s) = self
            .files
            .get_mut(d.file.0 as usize)
            .and_then(|f| f.decls.get_mut(d.index as usize))
        {
            *s = slot;
        }
    }

    pub fn note_dep(&mut self, from: DeclRef, to: DeclRef) {
        match self.current_hook {
            Some("check" | "describe") if !self.check_deps.contains(&to) => self.check_deps.push(to),
            Some("clock" | "init" | "step" | "text") if !self.run_deps.contains(&to) => self.run_deps.push(to),
            None if self.program_lambda && !self.run_deps.contains(&to) => self.run_deps.push(to),
            _ => {}
        }
        let mut v = self.deps.get(&from).cloned().unwrap_or_default();
        if !v.contains(&to) {
            v.push(to);
            self.deps.insert(from, v);
        }
    }

    pub fn is_core(&self, d: DeclRef) -> bool {
        d.file == self.core_file
    }

    pub fn set_expr(&mut self, file: FileId, e: ExprId, info: ExprInfo) {
        if let Some(slot) = self.files[file.0 as usize].exprs.get_mut(e.index()) {
            *slot = Some(info);
        }
    }
}

/// The name and a short description of a declaration, for messages.
pub(crate) fn decl_name(src: &Sources, d: DeclRef) -> &str {
    src.files[d.file.0 as usize].parsed.file.decls[d.index as usize]
        .head()
        .name
        .as_str()
}

pub(crate) fn decl_of(src: &Sources, d: DeclRef) -> &Decl {
    &src.files[d.file.0 as usize].parsed.file.decls[d.index as usize]
}
