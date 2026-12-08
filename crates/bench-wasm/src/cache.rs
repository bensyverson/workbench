//! The module cache's keys. A module is cached under its program's shape (`bench_ir::print_shape`:
//! what the code depends on, without spans or params' build-time values), so a slider's preview,
//! which edits a param's literal and moves every later span of the file, finds the module the last
//! text made. The lowering keeps the sites' spans and the params' build-time values in tables, and
//! a hit carries the module's tables over to the program it runs now (`bench_lir::lower::rebase`):
//! a trap is reported at the current text's span, and a param not set reads the current value.
//! A module whose code holds a build-time value (`param_immediates`) is cached under its values
//! too, and one whose tables cannot be carried over under its exact print.

use crate::Strip;
use crate::engine::{CACHE_SIZE, Compiler, EMITTER_VERSION, Why};
use bench_ir::{Program, Shape, print_inits, print_shape};
use bench_lir::lower::{build_bits, rebase};
use std::fmt::Write;
use std::rc::Rc;
use wb_base::sha256_hex;

/// The cache key of a program's `shape` under `label` (an entry, or a session's hooks): the
/// emitter's version and the shape's text.
pub fn cache_key(shape: &Shape, label: &str) -> String {
    sha256_hex(format!("{EMITTER_VERSION}\n{label}\n{}", shape.text).as_bytes())
}

/// The params' build-time values of `ir`, digested.
fn builds(ir: &Program) -> String {
    let mut s = String::new();
    for d in &ir.params {
        let _ = write!(s, "{:?};", ir.consts.get(d.konst.index()).map(|c| &c.value));
    }
    sha256_hex(s.as_bytes())
}

/// What a lookup found under a key.
enum Found {
    /// A module whose tables are now the program's.
    Hit,
    Absent,
    /// A module whose tables cannot be carried over to the program.
    Stuck,
}

impl Compiler {
    /// The key of `ir`'s `shape` under `label` and the current emitter switches.
    fn key_of(&self, shape: &Shape, ir: &Program, label: &str) -> String {
        let mut key = cache_key(shape, label);
        if self.strip != Strip::NONE {
            key = format!("{key}+{:?}", self.strip);
        }
        if self.pinned.contains(&key) {
            key = format!("{key}+{}", builds(ir));
        }
        key
    }

    /// The key a module of `ir`'s `entry` is cached under.
    pub(crate) fn key(&self, ir: &Program, entry: &str) -> String {
        self.key_of(&print_shape(ir, &[entry]), ir, entry)
    }

    pub(crate) fn ensure(&mut self, ir: &Program, entry: &str) -> Result<String, Why> {
        self.ensure_with(entry, ir, &[entry])
    }

    /// The key of the module of `entries` of `ir` (all exported, in order) under `label`: found,
    /// with its tables made `ir`'s, or made and cached.
    pub(crate) fn ensure_with(&mut self, label: &str, ir: &Program, entries: &[&str]) -> Result<String, Why> {
        let shape = print_shape(ir, entries);
        let key = self.key_of(&shape, ir, label);
        match self.find(&key, &shape, ir) {
            Found::Hit => Ok(key),
            Found::Absent => self.make_under(key, shape, ir, entries, false),
            Found::Stuck => {
                let exact = bench_ir::print_program_with(ir, &bench_ir::PrintOptions { expr_spans: true });
                let key = format!("{key}+{}", sha256_hex(exact.as_bytes()));
                match self.find(&key, &shape, ir) {
                    Found::Hit => Ok(key),
                    _ => self.make_under(key, shape, ir, entries, true),
                }
            }
        }
    }

    /// The module under `key`, its tables carried over to `ir` (whose shape is `shape`) if they
    /// are another program's.
    fn find(&mut self, key: &str, shape: &Shape, ir: &Program) -> Found {
        let Some(m) = self.cache.get_mut(key) else {
            return Found::Absent;
        };
        let same = m.spans == shape.spans
            && build_bits(&m.prog, ir).is_some_and(|b| m.prog.params.iter().zip(&b).all(|(s, b)| s.build == *b));
        if !same {
            let Some(p) = rebase(&m.prog, &m.spans, &shape.spans, ir) else {
                return Found::Stuck;
            };
            m.prog = Rc::new(p);
            m.spans.clone_from(&shape.spans);
            m.inits = Default::default();
        }
        // The memo answers for the initializers of the program it was made under, which a shape does not cover.
        let sig = print_inits(ir);
        if m.init_sig != sig {
            m.inits = Default::default();
            m.init_sig = sig;
        }
        self.stats.hits += 1;
        self.touch(key);
        Found::Hit
    }

    /// Makes the module of `entries` and caches it under `key` (or, when its code holds the
    /// params' build-time values and `exact` is false, under `key` and those values, `key` being
    /// pinned to them from now on); its key.
    fn make_under(
        &mut self,
        mut key: String,
        shape: Shape,
        ir: &Program,
        entries: &[&str],
        exact: bool,
    ) -> Result<String, Why> {
        if let Some(why) = self.refused.get(&key) {
            self.stats.hits += 1;
            return Err(why.clone());
        }
        self.stats.misses += 1;
        let mut module = self.make(ir, entries).inspect_err(|why| {
            // Only a fact about the program is remembered: a refusal for room (eviction frees it) is tried again.
            if matches!(why, Why::Resources(_)) {
                return;
            }
            if self.refused.len() >= CACHE_SIZE {
                self.refused.clear();
            }
            self.refused.insert(key.clone(), why.clone());
        })?;
        module.spans = shape.spans;
        module.init_sig = print_inits(ir);
        if module.prog.param_immediates && !exact {
            self.pinned.insert(key.clone());
            key = format!("{key}+{}", builds(ir));
        }
        while self.cache.len() >= CACHE_SIZE {
            // A module a session uses is not evicted: its run block is the session's.
            let oldest = self
                .cache
                .iter()
                .filter(|(k, _)| !self.module_in_use(k))
                .min_by_key(|(_, m)| m.used)
                .map(|(k, _)| k.clone());
            let Some(m) = oldest.and_then(|k| self.cache.remove(&k)) else {
                self.release(&module);
                return Err(Why::Resources("every cached module is held by a session".into()));
            };
            self.release(&m);
            self.stats.evicted += 1;
        }
        self.cache.insert(key.clone(), module);
        self.touch(&key);
        Ok(key)
    }

    /// Marks the module used now: eviction takes the least recently used one nothing holds.
    pub(crate) fn touch(&mut self, key: &str) {
        self.tick += 1;
        if let Some(m) = self.cache.get_mut(key) {
            m.used = self.tick;
        }
    }
}
