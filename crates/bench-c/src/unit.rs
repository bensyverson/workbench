//! The translation unit: the constants the runtime needs, the runtime, the math prototypes, the result
//! types, the constants image, `bench_begin`, then every function.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use bench_lir::lir::*;
use bench_lir::region;
use bench_lir::run_block as rb;
use bench_rt::TrapKind;

use crate::error::EmitError;
use crate::func::{self, RT_CHUNK_NAME, c_name, math_import, platform_import};
use crate::scalar;

/// What the C is told beyond the Program.
#[derive(Default)]
pub struct Options<'a> {
    /// A source line for a byte offset of a file (`SrcSpan`'s file number and range start), so a trap
    /// site's comment can say `line 12`. Without it the comment gives the span's bytes.
    pub line_of: Option<&'a dyn Fn(u32, usize) -> Option<usize>>,
    /// What the build does with the run's step and cell budgets (default: [`Budgets::Keep`]).
    pub budgets: Budgets,
}

/// What a build does with the run's step and cell budgets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Budgets {
    /// The run counts as the interpreter does: `Tick`, `Charge`, `Reserve`, `Hold` and `Settle` emit, and
    /// a run traps `steps` or `cells` past its budget.
    #[default]
    Keep,
    /// The accounting is left out: `Tick`, `Charge`, `Reserve`, `Hold` and `Settle` emit no code, the
    /// runtime's charge helpers go with them, and `Enter`/`Leave` keep only the depth count. A stripped
    /// build never traps `steps` or `cells` and runs on past the budget a kept build would trap at; the
    /// checked arithmetic, the bounds checks, `fail` and `trap` statements, the out-of-memory trap and
    /// the frame ceiling all stay. For timing a program that does not trap: never a product mode.
    Strip,
}

/// The emitted C and what it needs around it.
#[derive(Debug)]
pub struct Emitted {
    /// One C11 translation unit. It needs `<math.h>`, `<setjmp.h>`, `<stdint.h>` and `<string.h>`, which it
    /// includes itself, libm, and `MATH_C` (`bench_math.c`) when `math` is not empty.
    pub c: String,
    /// The math functions the code calls, by C name (`bm_sin`): link `MATH_C` for them.
    pub math: Vec<String>,
    /// The platform functions the code calls, by C name, which the host defines:
    /// `int32_t bench_blob_size(const uint8_t *hash, uint32_t len)` (the size of the blob whose hex
    /// hash is those bytes, -1 for none) and
    /// `void bench_blob_copy(const uint8_t *hash, uint32_t len, uint32_t from, uint8_t *dst, uint32_t n)`.
    pub platform: Vec<String>,
    /// Each function of the Program, in order: how to call it from a wrapper.
    pub functions: Vec<FnInfo>,
    /// Bytes of `c` that are the Program's functions (not the runtime): a size to watch.
    pub functions_bytes: usize,
    /// Which budgets this build was made with: [`Budgets::Strip`] left the steps and cells accounting
    /// out, so this build never traps `steps` or `cells`.
    pub budgets: Budgets,
}

/// A function as C names it: `symbol(Cx *x, <params as u32, u64, float, double>)` returns `result`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FnInfo {
    /// The LIR name (`main`, `rt_alloc`, `entry$main`).
    pub name: String,
    pub symbol: String,
    /// The struct it returns (fields `s` for a status, then `r0`, `r1`...), `None` for `void`.
    pub result: Option<String>,
}

/// The platform functions' prototypes and the emitted code's checked calls of them, in a unit that
/// reads a blob.
const PLATFORM_C: &str = "
/* ---- the host's platform functions: the blob store ---- */
i32 bench_blob_size(const uint8_t *hash, u32 len);
void bench_blob_copy(const uint8_t *hash, u32 len, u32 from, uint8_t *dst, u32 n);
BFN u32 rb_blob_size(Cx *x, u32 hash, u32 len) {
  chk(x, hash, len);
  i32 n = bench_blob_size(x->mem + hash, len);
  /* a hash the store holds no blob for says so here, before the LIR's halt calls the region short */
  if (n < 0) bench_die(x, \"there is no blob under that hash\");
  return (u32)n;
}
BFN void rb_blob_copy(Cx *x, u32 hash, u32 len, u32 from, u32 dst, u32 n) {
  chk(x, hash, len);
  chk(x, dst, n);
  bench_blob_copy(x->mem + hash, len, from, x->mem + dst, n);
}
";

pub struct Unit<'a> {
    pub lir: &'a Program,
    pub opts: &'a Options<'a>,
    rtypes: BTreeMap<String, (bool, Vec<ScalarTy>)>,
    math: BTreeMap<&'static str, usize>,
    platform: BTreeSet<&'static str>,
    protos: String,
    bodies: String,
}

impl<'a> Unit<'a> {
    /// The C type a function returns: a struct of its status and results, `void` for neither.
    pub fn rtype(&mut self, status: bool, results: &[ScalarTy]) -> String {
        if !status && results.is_empty() {
            return "void".into();
        }
        let name = format!(
            "R_{}{}",
            if status { "s" } else { "" },
            results.iter().map(|t| scalar::letter(*t)).collect::<String>()
        );
        self.rtypes.insert(name.clone(), (status, results.to_vec()));
        name
    }

    pub fn callee_name(&self, id: FuncId) -> Result<String, EmitError> {
        match self.lir.func(id) {
            Some(f) => Ok(c_name(id.0, &f.name)),
            None => Err(EmitError::Invalid(format!("no function f{}", id.0))),
        }
    }

    pub fn use_math(&mut self, sym: &'static str, arity: usize) {
        self.math.insert(sym, arity);
    }

    pub fn use_platform(&mut self, sym: &'static str) {
        self.platform.insert(sym);
    }

    pub fn add_function(&mut self, proto: String, body: String) {
        self.protos.push_str(&proto);
        self.bodies.push_str(&body);
    }

    fn rtype_decls(&self) -> String {
        let mut out = String::new();
        for (name, (status, results)) in &self.rtypes {
            let mut fields = String::new();
            if *status {
                fields.push_str("u32 s; ");
            }
            for (i, t) in results.iter().enumerate() {
                let _ = write!(fields, "{} r{i}; ", scalar::cty(*t));
            }
            let _ = writeln!(out, "typedef struct {{ {fields}}} {name};");
        }
        out
    }

    fn math_decls(&self) -> String {
        let mut out = String::new();
        for (sym, arity) in &self.math {
            let params = vec!["double"; *arity].join(", ");
            let _ = writeln!(out, "double {sym}({params});");
        }
        out
    }
}

fn constants(data_base: u32) -> String {
    let mut s = String::new();
    let _ = writeln!(s, "#define BENCH_GUARD {}u", region::NULL_GUARD);
    let _ = writeln!(s, "#define BENCH_MIN_CHUNK {}u", region::MIN_CHUNK);
    let _ = writeln!(s, "#define RB_AT {}u", region::RUN_BLOCK_AT);
    let _ = writeln!(s, "#define BENCH_DATA_BASE {data_base}u");
    for (n, v) in [
        ("RB_STEPS_LEFT", rb::STEPS_LEFT),
        ("RB_CELLS_LEFT", rb::CELLS_LEFT),
        ("RB_DEPTH", rb::DEPTH),
        ("RB_PEAK", rb::PEAK),
        ("RB_DEPTH_LIMIT", rb::DEPTH_LIMIT),
        ("RB_HELD", rb::HELD),
        ("RB_TRAP_KIND", rb::TRAP_KIND),
        ("RB_TRAP_SITE", rb::TRAP_SITE),
        ("RB_LIVE", rb::LIVE),
        ("RB_COPIES", rb::COPIES),
        ("RB_ALLOC_SITE", rb::ALLOC_SITE),
    ] {
        let _ = writeln!(s, "#define {n} {v}u");
    }
    let _ = writeln!(s, "#define TRAP_CELLS {}u", rb::trap_code(TrapKind::Cells));
    let _ = writeln!(s, "#define TRAP_DEPTH {}u", rb::trap_code(TrapKind::Depth));
    let _ = writeln!(s, "#define BENCH_MAX_FRAMES {}u", bench_lir::MAX_FRAMES);
    let _ = writeln!(
        s,
        "#define BENCH_MAX_STACK_WORDS {}u",
        bench_lir::interp::MAX_STACK_WORDS
    );
    s
}

/// The constants image and `bench_begin`, which starts a run: the memory cleared back to the run block and
/// the image, the budgets written, as `Machine::begin` does.
fn begin(lir: &Program) -> String {
    let mut s = String::new();
    if lir.data.is_empty() {
        s.push_str("static const uint8_t bench_data[1] = {0};\n#define BENCH_DATA_LEN 0u\n");
    } else {
        let _ = writeln!(s, "static const uint8_t bench_data[{}] = {{", lir.data.len());
        for chunk in lir.data.chunks(24) {
            let row: Vec<String> = chunk.iter().map(|b| b.to_string()).collect();
            let _ = writeln!(s, "  {},", row.join(","));
        }
        let _ = writeln!(s, "}};\n#define BENCH_DATA_LEN {}u", lir.data.len());
    }
    s.push_str(
        "
/* Starts a run: the memory in use cleared, the run block's budgets set, the constants image placed.
 * The host owns x->mem (x->mem_limit zero bytes at least) and arms x->fail with setjmp first. */
BFN void bench_begin(Cx *x, u64 steps, u64 cells, u32 depth) {
  u64 start = ((u64)BENCH_DATA_BASE + BENCH_DATA_LEN + 15) & ~(u64)15;
  if (start < BENCH_DATA_BASE) start = BENCH_DATA_BASE;
  if (start > x->mem_limit) bench_die(x, \"the region is out of memory\");
  memset(x->mem, 0, x->mem_len);
  x->mem_len = (u32)start;
  x->frames = 0;
  x->words = 0;
  x->last_enter = 0;
  rb_set64(x, RB_STEPS_LEFT, steps);
  rb_set64(x, RB_CELLS_LEFT, cells);
  rb_set32(x, RB_DEPTH_LIMIT, depth);
  rb_set32(x, RB_HELD, 0xffffffffu);
  if (BENCH_DATA_LEN) memcpy(x->mem + BENCH_DATA_BASE, bench_data, BENCH_DATA_LEN);
}
",
    );
    s
}

/// Any import the C build has no library for, by name.
fn check_imports(lir: &Program) -> Result<(), EmitError> {
    for imp in &lir.imports {
        if imp.name != RT_CHUNK_NAME && math_import(&imp.name).is_none() && platform_import(&imp.name).is_none() {
            return Err(EmitError::Import {
                module: imp.module.clone(),
                name: imp.name.clone(),
            });
        }
    }
    Ok(())
}

/// C11 for a verified `Program`: every function, over one linear memory at the LIR's own addresses.
pub fn emit(lir: &Program, opts: &Options<'_>) -> Result<Emitted, EmitError> {
    check_imports(lir)?;
    let data_base = if lir.data.is_empty() || lir.data_base == 0 {
        region::DATA_BASE
    } else {
        lir.data_base
    };
    let mut u = Unit {
        lir,
        opts,
        rtypes: BTreeMap::new(),
        math: BTreeMap::new(),
        platform: BTreeSet::new(),
        protos: String::new(),
        bodies: String::new(),
    };
    for id in 0..lir.funcs.len() as u32 {
        func::emit_func(&mut u, id)?;
    }
    let mut c = String::new();
    c.push_str(
        "/* C11 emitted by bench-c from a verified bench-lir Program. Not for editing.\n \
         * Build: cc -std=c11 -O1 -ffp-contract=off [-DBOUNDS] -c this.c (and bench_math.c, -lm, when it calls bm_*). */\n",
    );
    c.push_str("#include <math.h>\n#include <setjmp.h>\n#include <stdint.h>\n#include <string.h>\n\n");
    c.push_str(&constants(data_base));
    c.push('\n');
    if opts.budgets == Budgets::Strip {
        c.push_str(
            "/* A stripped build: the steps and cells accounting is left out. */\n#define BENCH_BUDGETS_STRIPPED 1\n\n",
        );
    }
    c.push_str(crate::RUNTIME_C);
    c.push('\n');
    c.push_str(&u.math_decls());
    if !u.platform.is_empty() {
        c.push_str(PLATFORM_C);
    }
    c.push_str("\n/* ---- the Program ---- */\n");
    c.push_str(&u.rtype_decls());
    c.push_str(&u.protos);
    c.push('\n');
    c.push_str(&begin(lir));
    c.push('\n');
    let functions_start = c.len();
    c.push_str(&u.bodies);
    let functions_bytes = c.len() - functions_start;
    let math = u.math.keys().map(|s| s.to_string()).collect();
    let platform = u.platform.iter().map(|s| s.to_string()).collect();
    let functions = lir
        .funcs
        .iter()
        .enumerate()
        .map(|(i, f)| FnInfo {
            name: f.name.clone(),
            symbol: c_name(i as u32, &f.name),
            result: Some(u.rtype(f.status, &f.results)).filter(|r| r != "void"),
        })
        .collect();
    Ok(Emitted {
        c,
        math,
        platform,
        functions,
        functions_bytes,
        budgets: opts.budgets,
    })
}
