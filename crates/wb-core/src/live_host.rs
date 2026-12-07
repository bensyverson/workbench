//! What a live run stands on: the texts it checked (kept for as long as the run), the Program built from the text in
//! force, and the host a Grip's drag needs over both (bench-eval's write-back, the checker's ranges, a rebuild
//! through the run's log). Lifted from `wb-ui`'s `tests/it/grips/rig.rs`.

use bench_check::{Checked, FileId, MemorySources, check};
use bench_eval::{Budget, Literal, Program, Val};
use wb_base::Edit;
use wb_run::{Run, Store};
use wb_ui::grip_math::Bounds;
use wb_ui::grip_target::target_bounds;
use wb_ui::grips::{GripHost, Refusal};

/// The checked text and built Program of one text, kept while the text stays the one in force.
pub(crate) struct Cache<'a> {
    base: String,
    pub ck: &'a Checked,
    pub program: Program<'a>,
}

impl<'a> Cache<'a> {
    pub fn new(store: &'a Store, provider: &'a MemorySources, name: &str, text: &str) -> Result<Cache<'a>, String> {
        let ck = store.keep(check(name, text, provider));
        if !ck.ok() {
            return Err(format!("the text does not check: {:?}", ck.codes()));
        }
        let program = Program::new(ck, Budget::default()).map_err(|e| format!("{e:?}"))?;
        Ok(Cache {
            base: text.to_owned(),
            ck,
            program,
        })
    }

    /// Moves the cache to `text`: nothing when it is already there.
    pub fn on(&mut self, store: &'a Store, provider: &'a MemorySources, name: &str, text: &str) -> Result<(), String> {
        if self.base != text {
            *self = Cache::new(store, provider, name, text)?;
        }
        Ok(())
    }
}

/// A Grip's host: the run, the cache and where the texts are kept.
pub(crate) struct RunHost<'r, 'a> {
    pub run: &'r mut Run<'a>,
    pub cache: &'r mut Cache<'a>,
    pub store: &'a Store,
    pub provider: &'a MemorySources,
    pub name: &'r str,
    /// The text the run began on, in force until a rebuild.
    pub original: &'r str,
    /// How many rebuilds the host made.
    pub rebuilds: &'r mut usize,
}

impl<'r, 'a> RunHost<'r, 'a> {
    fn on(&mut self, base: &str) -> Result<&mut Program<'a>, Refusal> {
        self.cache
            .on(self.store, self.provider, self.name, base)
            .map_err(|message| Refusal { code: "H012", message })?;
        Ok(&mut self.cache.program)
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
        let w = self
            .on(base)?
            .write_back(address, literal, &|f: FileId| (f == FileId(0)).then(|| owned.clone()))
            .map_err(|r| Refusal {
                code: r.code(),
                message: format!("{address}: {r:?}"),
            })?;
        Ok(w.edit)
    }

    fn bounds(&mut self, base: &str, address: &str) -> Bounds {
        let root = address.split(['.', '[']).next().unwrap_or("");
        let Ok(program) = self.on(base) else {
            return Bounds::default();
        };
        let decl = match program.program_value(root) {
            Some(Val::Record(r)) => r.decl,
            _ => return Bounds::default(),
        };
        let own = target_bounds(self.cache.ck, decl, address);
        match self.cache.program.param_range(address) {
            Ok(Some((lo, hi))) => own.within(lo, hi),
            _ => own,
        }
    }

    fn rebuild(&mut self, text: &str) -> Result<(), String> {
        *self.rebuilds += 1;
        self.run
            .rebuild_now(text)
            .map_err(|e| format!("{} {}", e.code, e.message))
    }
}
