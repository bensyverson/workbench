//! What a live run stands on: the Programs built from the texts it shows (the text in force, and a drag's base beside its
//! preview), each holding its checked text, which it shares with the run's build of the same text, and the host a Grip's
//! drag needs over both (bench-eval's write-back, the checker's ranges, a rebuild through the run's log). Lifted from
//! `wb-ui`'s `tests/it/grips/rig.rs`.
//!
//! A checked text lives as long as a holder of it (this cache, a build the run can bring back) and no longer, so a drag
//! that previews a new text every frame keeps a bounded number of them (issue `AwBTjS`).

use bench_check::{Checked, FileId, SourceProvider, check};
use bench_eval::{Budget, CheckedRef, HeldProgram, Literal, Program, Val, WriteRefusal, Written};
use std::collections::BTreeMap;
use wb_base::Edit;
use wb_run::Phase;
use wb_run::Run;
use wb_ui::controls::Control;
use wb_ui::grip_math::Bounds;
use wb_ui::grip_target::{GripMove, target_bounds};
use wb_ui::grips::{Basis, FileEdit, GripHost, Refusal, Standing, apply_edits};

/// What a Grip host needs of the run that holds the Program: the text and package files in force, a build of a text it
/// can share, and a rebuild through its log. A single Program's `Run` and a workbench's composed run (`live_bench`) both
/// are one; only the composed run keeps versions of the package files, so only it writes a package file's literal
/// (project/2026-12-07-package-file-writes-design.md).
pub(crate) trait HostRun<'a> {
    /// The entry text the last rebuild that changed the build put in force; `None` before any.
    fn edited(&self) -> Option<&str>;
    /// The name of the version of the package files in force (empty: the files the run began with).
    fn version(&self) -> String {
        String::new()
    }
    /// The checked text of a build the run holds of `text` over the package files `provider`.
    fn checked_of(&self, provider: &dyn SourceProvider, text: &str) -> Option<CheckedRef<'a>>;
    /// Puts `to` in force at once, all or none, through the run's log: the message when it does not build.
    fn rebuild_now(&mut self, to: &Basis) -> Result<(), String>;
    /// Puts the last rebuild the run logged in `phase`: a gesture's preview is no input of the person's.
    fn set_last_rebuild_phase(&mut self, phase: Phase);
    /// The params the run has set (a played slider or a wire's delivery): name and value. A Program built
    /// from the run's text reads them too, so the views read what the run reads.
    fn set_params(&self) -> Vec<(String, f64)> {
        Vec::new()
    }
    /// The package files of the version named `version`, when the run keeps versions.
    fn files_of(&self, _version: &str) -> Option<&'a dyn SourceProvider> {
        None
    }
    /// The text of the package file `path` (`<package label>/<path in the package>`) in the version named `version`,
    /// when it is one the run can write.
    fn file_text(&self, _version: &str, _path: &str) -> Option<String> {
        None
    }
    /// The name of the version that is `version` with each file `(path, text)` holding that text, held for the run's
    /// life; `None` when the run keeps no versions.
    fn with_files(&mut self, _version: &str, _files: &[(String, String)]) -> Option<String> {
        None
    }
}

impl<'a> HostRun<'a> for Run<'a> {
    fn edited(&self) -> Option<&str> {
        Run::edited(self)
    }

    fn set_params(&self) -> Vec<(String, f64)> {
        self.set_params().iter().map(|(n, x)| (n.clone(), *x)).collect()
    }

    fn checked_of(&self, _provider: &dyn SourceProvider, text: &str) -> Option<CheckedRef<'a>> {
        // the run holds the one set of package files it was opened with
        Run::checked_of(self, text)
    }

    fn rebuild_now(&mut self, to: &Basis) -> Result<(), String> {
        if !to.version.is_empty() {
            return Err(format!(
                "H012 the run holds no version `{}` of the package files",
                to.version
            ));
        }
        Run::rebuild_now(self, &to.text).map_err(|e| format!("{} {}", e.code, e.message))
    }

    fn set_last_rebuild_phase(&mut self, phase: Phase) {
        Run::set_last_rebuild_phase(self, phase);
    }
}

/// How many texts the cache holds: a drag's base, which every frame writes against, and its preview, which every frame
/// renders.
const SLOTS: usize = 2;

/// One text, the package files it was checked against, and the Program built from it.
struct Slot<'a> {
    text: String,
    /// Where the files are: only compared, never read. A gesture that writes a package file previews the same text over
    /// other files, which is another Program.
    files: *const (),
    program: HeldProgram<'a>,
}

impl Slot<'_> {
    fn is(&self, provider: &dyn SourceProvider, text: &str) -> bool {
        self.text == text && std::ptr::eq(self.files, std::ptr::from_ref(provider).cast::<()>())
    }
}

/// The Programs of the last texts shown, the one it is on first.
pub(crate) struct Cache<'a> {
    slots: Vec<Slot<'a>>,
    /// The params in force when the slots' Programs were built: when the run's set has moved past it, the Programs
    /// are of another build and the slots are dropped.
    set: Vec<(String, f64)>,
}

impl<'a> Cache<'a> {
    /// A cache on `text`, checked here, with no params set (a run at open sets none).
    pub fn new(provider: &dyn SourceProvider, name: &str, text: &str) -> Result<Cache<'a>, String> {
        Cache::of_checked(check(name, text, provider).into(), provider, text)
    }

    /// A cache on `text`, whose check against `provider` is `ck` (one a run of the same text holds), with no params set.
    pub fn of_checked(ck: CheckedRef<'a>, provider: &dyn SourceProvider, text: &str) -> Result<Cache<'a>, String> {
        let slot = Cache::build(ck, provider, text, &[])?;
        Ok(Cache {
            slots: vec![slot],
            set: Vec::new(),
        })
    }

    fn build(
        ck: CheckedRef<'a>,
        provider: &dyn SourceProvider,
        text: &str,
        set: &[(String, f64)],
    ) -> Result<Slot<'a>, String> {
        if !ck.ok() {
            return Err(format!("the text does not check: {:?}", ck.codes()));
        }
        let overrides = wb_run::param_overrides(&ck, set);
        let program = HeldProgram::with_params(ck, Budget::default(), &overrides).map_err(|e| format!("{e:?}"))?;
        Ok(Slot {
            text: text.to_owned(),
            files: std::ptr::from_ref(provider).cast::<()>(),
            program,
        })
    }

    /// The params the Programs held were built with.
    pub fn set(&self) -> &[(String, f64)] {
        &self.set
    }

    /// Drops the slots when the run's set params have moved past the ones the Programs were built with: a played
    /// param rebuilds what the views read, through the same `param_overrides` a run's build takes.
    fn sync(&mut self, set: &[(String, f64)]) {
        if set != self.set.as_slice() {
            self.slots.clear();
            self.set = set.to_vec();
        }
    }

    /// Moves the cache to `text`: nothing when it is on it, the Program it holds when it holds one, else one built on the
    /// run's checked text when a build the run holds is of it, else on the text checked here.
    pub fn on(
        &mut self,
        run: &dyn HostRun<'a>,
        provider: &dyn SourceProvider,
        name: &str,
        text: &str,
    ) -> Result<(), String> {
        self.sync(&run.set_params());
        if let Some(at) = self.slots.iter().position(|s| s.is(provider, text)) {
            let slot = self.slots.remove(at);
            self.slots.insert(0, slot);
            return Ok(());
        }
        let ck = run
            .checked_of(provider, text)
            .unwrap_or_else(|| check(name, text, provider).into());
        self.slots.insert(0, Cache::build(ck, provider, text, &self.set)?);
        self.slots.truncate(SLOTS);
        Ok(())
    }

    /// Moves the cache to `text`, checked here (a composed run holds no single `Run` whose build could be shared).
    /// The Programs take the params the last [`on`](Self::on) saw in force: a set that has moved is taken at the
    /// next `on`, which drops these slots.
    pub fn on_text(&mut self, provider: &dyn SourceProvider, name: &str, text: &str) -> Result<(), String> {
        if let Some(at) = self.slots.iter().position(|s| s.is(provider, text)) {
            let slot = self.slots.remove(at);
            self.slots.insert(0, slot);
            return Ok(());
        }
        self.slots.insert(
            0,
            Cache::build(check(name, text, provider).into(), provider, text, &self.set)?,
        );
        self.slots.truncate(SLOTS);
        Ok(())
    }

    /// The edit that writes `literal` at `address` of the text it is on, which is `base` (a write applies to the text the
    /// Program was built from, the entry file's; another file of the build is the edit's file, for the caller to judge).
    /// The one write path of a Grip, a Control with a target and a workbench's slider.
    pub fn write_at(&self, base: &str, address: &str, literal: Literal) -> Result<Written, Refusal> {
        self.write_with(base, address, |p, text_of| p.write_back(address, literal, text_of))
    }

    /// The edit that writes `literal` as the `param(...)` of the entry file's top-level `let <slider>`.
    pub fn write_slider(&self, base: &str, slider: &str, literal: Literal) -> Result<Written, Refusal> {
        self.write_with(base, slider, |p, text_of| p.write_param_let(slider, literal, text_of))
    }

    fn write_with(
        &self,
        base: &str,
        what: &str,
        write: impl FnOnce(&mut Program<'_>, &dyn Fn(FileId) -> Option<String>) -> Result<Written, WriteRefusal>,
    ) -> Result<Written, Refusal> {
        self.with(|ck, p| {
            write(p, &|f: FileId| {
                Some(if f == FileId(0) {
                    base.to_owned()
                } else {
                    ck.file(f).text.clone()
                })
            })
        })
        .map_err(|r| Refusal {
            code: r.code(),
            message: format!("{what}: {r:?}"),
        })
    }

    /// The text it is on.
    pub fn text(&self) -> &str {
        &self.slots[0].text
    }

    /// The checked text it is on.
    pub fn checked(&self) -> CheckedRef<'a> {
        self.slots[0].program.checked().clone()
    }

    /// Runs `f` on the checked text it is on and the Program built from it.
    pub fn with<R>(&self, f: impl for<'l> FnOnce(&'l Checked, &mut Program<'l>) -> R) -> R {
        self.slots[0].program.with(|p| f(p.checked(), p))
    }
}

/// A Grip's host: the run, the cache and where the texts are kept.
pub(crate) struct RunHost<'r, 'a> {
    pub run: &'r mut dyn HostRun<'a>,
    pub cache: &'r mut Cache<'a>,
    /// The package files of a version the run does not name (a run that keeps none: the files it began with).
    pub provider: &'a dyn SourceProvider,
    pub name: &'r str,
    /// The text the run began on, in force until a rebuild.
    pub original: &'r str,
    /// How many rebuilds the host made.
    pub rebuilds: &'r mut usize,
}

impl<'a> RunHost<'_, 'a> {
    /// The package files of the version named `version`.
    fn provider_of(&self, version: &str) -> &'a dyn SourceProvider {
        self.run.files_of(version).unwrap_or(self.provider)
    }

    /// The cache moved to `base` over the package files in force.
    fn on(&mut self, base: &str) -> Result<(), Refusal> {
        let version = self.run.version();
        self.on_in(&version, base)
    }

    /// The cache moved to `text` over the package files of the version named `version`.
    fn on_in(&mut self, version: &str, text: &str) -> Result<(), Refusal> {
        let provider = self.provider_of(version);
        self.cache
            .on(self.run, provider, self.name, text)
            .map_err(|message| Refusal { code: "H012", message })
    }

    /// `text` over the package files in force.
    pub(crate) fn basis_of(&self, text: &str) -> Basis {
        Basis {
            text: text.to_owned(),
            version: self.run.version(),
        }
    }

    /// What the Programs of `base` hold at the targets of `controls` that have one, by Control name: the value each shows
    /// (`[control.record]`: its first value is the target's). A target that cannot be read shows nothing.
    pub(crate) fn target_fields(
        &mut self,
        base: &str,
        controls: &[wb_ui::controls::Control],
    ) -> BTreeMap<String, wb_ui::controls::Field> {
        let mut out = BTreeMap::new();
        if controls.iter().all(|c| c.to.is_none()) || self.on(base).is_err() {
            return out;
        }
        self.cache.with(|ck, program| {
            for c in controls {
                if let Some(f) =
                    c.to.as_deref()
                        .and_then(|to| program.value_at(to))
                        .and_then(|v| wb_ui::controls_read::field_of(ck, &v))
                {
                    out.insert(c.name.clone(), f);
                }
            }
        });
        out
    }

    /// What `base` holds at `address`, as a Control's field shows it; `None` when it names no place or a kind of value no
    /// field is.
    pub(crate) fn field_at(&mut self, base: &str, address: &str) -> Option<wb_ui::controls::Field> {
        self.on(base).ok()?;
        self.field_here(address)
    }

    /// `field_at` of the Program built on `base`.
    fn field_in(&mut self, base: &Basis, address: &str) -> Option<wb_ui::controls::Field> {
        self.on_in(&base.version, &base.text).ok()?;
        self.field_here(address)
    }

    fn field_here(&self, address: &str) -> Option<wb_ui::controls::Field> {
        self.cache
            .with(|ck, p| p.value_at(address).and_then(|v| wb_ui::controls_read::field_of(ck, &v)))
    }

    /// The members of the enum the place at `address` holds a member of (a `select`'s options); `None` for any other place.
    pub(crate) fn members_at(&mut self, base: &str, address: &str) -> Option<Vec<String>> {
        self.on(base).ok()?;
        self.cache.with(|ck, p| match p.value_at(address)? {
            Val::Enum(d, _) => match ck.decl(d)? {
                bench_check::DeclInfo::Enum { members } => Some(members.clone()),
                _ => None,
            },
            _ => None,
        })
    }

    /// The literal a value a view sent writes at `address` of `base`, of the place's own type
    /// (`wb_ui::control_input::literal_for`).
    pub(crate) fn literal_of_field(
        &mut self,
        base: &Basis,
        address: &str,
        sent: &wb_ui::controls::Field,
    ) -> Option<Literal> {
        let place = self.field_in(base, address);
        wb_ui::control_input::literal_for(place.as_ref(), sent)
    }

    /// The edit that writes `literal` of any type at `address` of `base`, in the file that holds it: a Grip's number and a
    /// Control's value of its own type take this one path. A literal of a package file is written when the run keeps
    /// versions of the package files and holds that file as it was checked; else it is refused (`H012`).
    pub(crate) fn write_in(&mut self, base: &Basis, address: &str, literal: Literal) -> Result<FileEdit, Refusal> {
        self.on_in(&base.version, &base.text)?;
        let w = self.cache.write_at(&base.text, address, literal)?;
        let replaced = |text: &str| text.get(w.edit.range.start..w.edit.range.end).unwrap_or("").to_owned();
        if w.file == FileId(0) {
            return Ok(FileEdit {
                file: None,
                replaced: replaced(&base.text),
                edit: w.edit,
            });
        }
        let ck = self.cache.checked();
        let f = ck.file(w.file);
        let path = f.pkg.as_ref().map(|label| format!("{label}/{}", f.path));
        match path {
            Some(p) if self.run.file_text(&base.version, &p).as_deref() == Some(f.text.as_str()) => Ok(FileEdit {
                file: Some(p),
                replaced: replaced(&f.text),
                edit: w.edit,
            }),
            _ => Err(Refusal {
                code: "H012",
                message: format!(
                    "{address} is written in the file `{}`, which is not a package file the page holds",
                    f.path
                ),
            }),
        }
    }

    /// The edit that writes `literal` at `address` of the entry text `base`, over the package files in force; a literal of
    /// another file is refused (`H012`), since the edit is of the entry text alone.
    pub(crate) fn write_literal(&mut self, base: &str, address: &str, literal: Literal) -> Result<Edit, Refusal> {
        let w = self.write_in(&self.basis_of(base), address, literal)?;
        match w.file {
            None => Ok(w.edit),
            Some(file) => Err(Refusal {
                code: "H012",
                message: format!("{address} is written in the package file `{file}`, not the entry text"),
            }),
        }
    }
}

impl RunHost<'_, '_> {
    /// The edit that writes `literal` as the `param(...)` of the entry text's top-level `let <slider>` (the write a
    /// workbench's slider makes, `Cache::write_slider`) over the package files in force.
    pub(crate) fn write_slider(&mut self, base: &str, slider: &str, literal: Literal) -> Result<Edit, Refusal> {
        self.on(base)?;
        Ok(self.cache.write_slider(base, slider, literal)?.edit)
    }
}

impl GripHost for RunHost<'_, '_> {
    fn in_force(&self) -> Basis {
        self.basis_of(self.run.edited().unwrap_or(self.original))
    }

    fn write(&mut self, base: &Basis, address: &str, value: f64, whole: bool) -> Result<FileEdit, Refusal> {
        self.write_in(base, address, number_literal(value, whole))
    }

    fn bounds(&mut self, base: &Basis, address: &str) -> Bounds {
        let root = address.split(['.', '[']).next().unwrap_or("");
        if self.on_in(&base.version, &base.text).is_err() {
            return Bounds::default();
        }
        self.cache.with(|ck, program| {
            let decl = match program.program_value(root) {
                Some(Val::Record(r)) => r.decl,
                _ => return Bounds::default(),
            };
            let own = target_bounds(ck, decl, address);
            match program.param_range(address) {
                Ok(Some((lo, hi))) => own.within(lo, hi),
                _ => own,
            }
        })
    }

    fn held(&mut self, base: &Basis, address: &str) -> Option<f64> {
        match self.field_in(base, address)? {
            wb_ui::controls::Field::Num(x) => Some(x),
            wb_ui::controls::Field::Int(i) => Some(i as f64),
            _ => None,
        }
    }

    fn rebuild(&mut self, to: &Basis) -> Result<(), String> {
        *self.rebuilds += 1;
        self.run.rebuild_now(to)
    }

    fn set_last_phase(&mut self, standing: Standing) {
        self.run.set_last_rebuild_phase(match standing {
            Standing::Preview => Phase::Preview,
            Standing::Commit => Phase::Commit,
        });
    }

    /// The entry text's edits applied in place; each package file's applied to that file as `base`'s version holds it,
    /// and the files held as the version they make.
    fn apply(&mut self, base: &Basis, edits: &[FileEdit]) -> Result<Basis, Refusal> {
        let mut text_edits = Vec::new();
        let mut files: Vec<(String, Vec<Edit>)> = Vec::new();
        for e in edits {
            match &e.file {
                None => text_edits.push(e.edit.clone()),
                Some(path) => match files.iter_mut().find(|(p, _)| p == path) {
                    Some((_, es)) => es.push(e.edit.clone()),
                    None => files.push((path.clone(), vec![e.edit.clone()])),
                },
            }
        }
        let text = apply_edits(&base.text, &bench_eval::join_inserts(&text_edits));
        if files.is_empty() {
            return Ok(Basis {
                text,
                version: base.version.clone(),
            });
        }
        let refused = |path: &str| Refusal {
            code: "H012",
            message: format!("the file `{path}` is not a package file the page holds"),
        };
        let mut changed = Vec::new();
        for (path, es) in files {
            let held = self.run.file_text(&base.version, &path).ok_or_else(|| refused(&path))?;
            changed.push((path, apply_edits(&held, &bench_eval::join_inserts(&es))));
        }
        let version = self
            .run
            .with_files(&base.version, &changed)
            .ok_or_else(|| refused(&changed[0].0))?;
        Ok(Basis { text, version })
    }
}

/// The move's `step` from the Controls naming its targets, when they carry one and the gesture declares none: a
/// number Control's slider snaps its target to the Control's step (`[control.kinds]`), so a Grip on the same place
/// snaps as the slider would — the drag's own rounding (`grip_math::round_number`, the slider's one) does it once
/// the move carries the step. A translate Grip has two targets and the move carries the one step for both, so the
/// step applies only when every target is named by a Control and every Control naming a target carries that same
/// step: a step on one axis alone, or two axes' disagreeing, leaves the move alone rather than snapping both. The
/// gesture's own `step:` wins.
pub(crate) fn with_control_step(mv: GripMove, controls: &[Control]) -> GripMove {
    if mv.step.is_some() {
        return mv;
    }
    let names = |c: &Control, target: &str| {
        c.to.as_deref() == Some(target) || c.instances.iter().flatten().any(|i| i.to.as_deref() == Some(target))
    };
    // Every target must be named, and every Control naming a target must carry the one step: the namers' steps
    // that disagree, or a target no Control names, or a namer with no step, leave the move alone.
    let mut step: Option<f64> = None;
    for target in &mv.targets {
        let steps: Vec<Option<f64>> = controls.iter().filter(|c| names(c, target)).map(|c| c.step()).collect();
        let Some(s) = steps.first().copied().flatten() else {
            return mv;
        };
        if !steps.iter().all(|x| *x == Some(s)) || step.is_some_and(|prev| prev != s) {
            return mv;
        }
        step = Some(s);
    }
    match step {
        Some(step) => GripMove { step: Some(step), ..mv },
        None => mv,
    }
}

/// The literal that writes `value` at a place that is `whole` or not. A fraction at a whole place stays a float, so the
/// write refuses it (`NotWhole`) rather than the place holding a truncated number.
fn number_literal(value: f64, whole: bool) -> Literal {
    if whole && value.fract() == 0.0 && value.abs() < 9.0e15 {
        Literal::Int(value as i64)
    } else {
        Literal::F64(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fraction_at_a_whole_place_is_not_truncated() {
        assert_eq!(number_literal(4.0, true), Literal::Int(4));
        assert_eq!(number_literal(4.5, true), Literal::F64(4.5));
        assert_eq!(number_literal(f64::INFINITY, true), Literal::F64(f64::INFINITY));
        assert_eq!(number_literal(4.5, false), Literal::F64(4.5));
        assert_eq!(number_literal(4.0, false), Literal::F64(4.0));
    }
}
