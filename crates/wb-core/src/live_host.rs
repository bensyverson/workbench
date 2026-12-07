//! What a live run stands on: the Programs built from the texts it shows (the text in force, and a drag's base beside its
//! preview), each holding its checked text, which it shares with the run's build of the same text, and the host a Grip's
//! drag needs over both (bench-eval's write-back, the checker's ranges, a rebuild through the run's log). Lifted from
//! `wb-ui`'s `tests/it/grips/rig.rs`.
//!
//! A checked text lives as long as a holder of it (this cache, a build the run can bring back) and no longer, so a drag
//! that previews a new text every frame keeps a bounded number of them (issue `AwBTjS`).

use bench_check::{Checked, FileId, MemorySources, check};
use bench_eval::{Budget, CheckedRef, HeldProgram, Literal, Program, Val};
use wb_base::Edit;
use wb_run::Run;
use wb_ui::grip_math::Bounds;
use wb_ui::grip_target::target_bounds;
use wb_ui::grips::{GripHost, Refusal};

/// How many texts the cache holds: a drag's base, which every frame writes against, and its preview, which every frame
/// renders.
const SLOTS: usize = 2;

/// One text and the Program built from it.
struct Slot<'a> {
    text: String,
    program: HeldProgram<'a>,
}

/// The Programs of the last texts shown, the one it is on first.
pub(crate) struct Cache<'a> {
    slots: Vec<Slot<'a>>,
}

impl<'a> Cache<'a> {
    /// A cache on `text`, checked here.
    pub fn new(provider: &MemorySources, name: &str, text: &str) -> Result<Cache<'a>, String> {
        let slot = Cache::build(check(name, text, provider).into(), text)?;
        Ok(Cache { slots: vec![slot] })
    }

    fn build(ck: CheckedRef<'a>, text: &str) -> Result<Slot<'a>, String> {
        if !ck.ok() {
            return Err(format!("the text does not check: {:?}", ck.codes()));
        }
        let program = HeldProgram::new(ck, Budget::default()).map_err(|e| format!("{e:?}"))?;
        Ok(Slot {
            text: text.to_owned(),
            program,
        })
    }

    /// Moves the cache to `text`: nothing when it is on it, the Program it holds when it holds one, else one built on the
    /// run's checked text when a build the run holds is of it, else on the text checked here.
    pub fn on(&mut self, run: &Run<'a>, provider: &MemorySources, name: &str, text: &str) -> Result<(), String> {
        if let Some(at) = self.slots.iter().position(|s| s.text == text) {
            let slot = self.slots.remove(at);
            self.slots.insert(0, slot);
            return Ok(());
        }
        let ck = run
            .checked_of(text)
            .unwrap_or_else(|| check(name, text, provider).into());
        self.slots.insert(0, Cache::build(ck, text)?);
        self.slots.truncate(SLOTS);
        Ok(())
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
    pub run: &'r mut Run<'a>,
    pub cache: &'r mut Cache<'a>,
    pub provider: &'a MemorySources,
    pub name: &'r str,
    /// The text the run began on, in force until a rebuild.
    pub original: &'r str,
    /// How many rebuilds the host made.
    pub rebuilds: &'r mut usize,
}

impl RunHost<'_, '_> {
    fn on(&mut self, base: &str) -> Result<(), Refusal> {
        self.cache
            .on(self.run, self.provider, self.name, base)
            .map_err(|message| Refusal { code: "H012", message })
    }
}

impl GripHost for RunHost<'_, '_> {
    fn in_force(&self) -> String {
        self.run.edited().unwrap_or(self.original).to_owned()
    }

    fn write(&mut self, base: &str, address: &str, value: f64, whole: bool) -> Result<Edit, Refusal> {
        let literal = if whole {
            Literal::Int(value as i64)
        } else {
            Literal::F64(value)
        };
        let owned = base.to_owned();
        self.on(base)?;
        let w = self
            .cache
            .with(|_, p| p.write_back(address, literal, &|f: FileId| (f == FileId(0)).then(|| owned.clone())))
            .map_err(|r| Refusal {
                code: r.code(),
                message: format!("{address}: {r:?}"),
            })?;
        Ok(w.edit)
    }

    fn bounds(&mut self, base: &str, address: &str) -> Bounds {
        let root = address.split(['.', '[']).next().unwrap_or("");
        if self.on(base).is_err() {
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

    fn rebuild(&mut self, text: &str) -> Result<(), String> {
        *self.rebuilds += 1;
        self.run
            .rebuild_now(text)
            .map_err(|e| format!("{} {}", e.code, e.message))
    }
}
