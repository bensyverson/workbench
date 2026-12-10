//! The LIR interpreter's run of one entry call, as `LirEngine::run` does it, kept as a [`Step`]:
//! what the C child's reply is compared with.

use bench_ir::Program as Ir;
use bench_lir::bridge::Bridge;
use bench_lir::codec::Codec;
use bench_lir::lir::{self, Const};
use bench_lir::lower::entry_abi;
use bench_lir::{Imports, LirError, Machine, Returned, align_up};
use bench_rt::{Budget, Val};
use std::time::Instant;

pub const OK: u32 = 0;
pub const FAILED: u32 = 1;
pub const TRAP: u32 = 2;
pub const INTERNAL: u32 = 3;

/// Everything one call is held to: the way it ended, the counts, the blocks left, the result's
/// bytes and a hash of the whole memory.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Step {
    pub class: u32,
    pub trap_kind: u32,
    pub trap_site: u32,
    pub steps: u64,
    pub cells: u64,
    pub peak: u32,
    pub live: u32,
    pub copies: u32,
    pub mem_len: u32,
    pub hash: u64,
    pub result: Vec<u8>,
    /// Wall time of the entry call alone (not part of the comparison).
    pub ns: u64,
    /// Of `ns`, the time the child waited on the parent inside bridged calls (the C child only).
    pub cb_ns: u64,
    /// Memory from the null guard's end, kept only by `run_keep` (a dump to locate a difference).
    pub mem: Vec<u8>,
}

impl Step {
    /// The differences from `other`, named; empty when the two agree.
    pub fn diff(&self, other: &Step, hashed: bool) -> Vec<String> {
        let mut d = Vec::new();
        let mut chk = |name: &str, a: String, b: String| {
            if a != b {
                d.push(format!("{name}: {a} vs {b}"));
            }
        };
        chk("class", self.class.to_string(), other.class.to_string());
        if self.class == TRAP {
            chk("trap kind", self.trap_kind.to_string(), other.trap_kind.to_string());
            chk("trap site", self.trap_site.to_string(), other.trap_site.to_string());
        }
        chk("steps", self.steps.to_string(), other.steps.to_string());
        chk("cells", self.cells.to_string(), other.cells.to_string());
        chk("peak depth", self.peak.to_string(), other.peak.to_string());
        chk("live blocks", self.live.to_string(), other.live.to_string());
        chk("copies", self.copies.to_string(), other.copies.to_string());
        chk("memory length", self.mem_len.to_string(), other.mem_len.to_string());
        if self.class == OK || self.class == FAILED {
            chk(
                "result bytes",
                format!("{:02x?}", self.result),
                format!("{:02x?}", other.result),
            );
        }
        if hashed {
            chk(
                "memory hash",
                format!("{:016x}", self.hash),
                format!("{:016x}", other.hash),
            );
        }
        d
    }
}

/// The hash both sides compute over memory from the null guard's end: words, multiply, fold.
pub fn hash_memory(bytes_from_guard: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for w in bytes_from_guard.as_chunks::<8>().0 {
        let w = u64::from_le_bytes(*w);
        h = (h ^ w).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        h ^= h >> 32;
    }
    h
}

/// bench-math behind the imports the interpreter serves (bench-lir's `host_math`, which is not
/// public, restated for the five the two Programs import), and the bridge.
pub struct Host<'b>(pub Option<&'b Bridge>);

impl Imports for Host<'_> {
    fn bridge(&self) -> Option<&Bridge> {
        self.0
    }
    fn call(&mut self, import: &lir::Import, args: &[Const]) -> Result<Vec<Const>, String> {
        let xs: Vec<f64> = args
            .iter()
            .map(|c| match c {
                Const::F64(x) => Ok(*x),
                _ => Err(format!("{} takes f64s", import.name)),
            })
            .collect::<Result<_, _>>()?;
        use bench_math as m;
        let r = match (import.name.as_str(), xs.as_slice()) {
            ("sin", [x]) => m::sin(*x),
            ("cos", [x]) => m::cos(*x),
            ("exp", [x]) => m::exp(*x),
            ("sign", [x]) => m::sign(*x),
            ("hypot3", [x, y, z]) => m::hypot3(*x, *y, *z),
            ("fmod", [x, y]) => x % y,
            _ => return Err(format!("no import {}", import.name)),
        };
        Ok(vec![Const::F64(r)])
    }
}

pub struct Reference<'p> {
    pub ir: &'p Ir,
    pub lir: &'p lir::Program,
    pub bridge: Option<Bridge>,
    /// Keep the memory of each run in its `Step` (see `Step::mem`).
    pub keep: std::cell::Cell<bool>,
}

impl<'p> Reference<'p> {
    pub fn new(ir: &'p Ir, lir: &'p lir::Program) -> Reference<'p> {
        let bridge = (!lir.prims.is_empty()).then(|| Bridge::new(ir, lir));
        Reference {
            ir,
            lir,
            bridge,
            keep: std::cell::Cell::new(false),
        }
    }

    /// One call on the interpreter: its step, and the entry's args area as the child must be given
    /// it (the count word and each argument by the entry ABI).
    pub fn run(&self, entry: &str, args: &[Val], budget: Budget, want_hash: bool) -> Result<(Step, Vec<u8>), String> {
        let ir = self.ir;
        let (_, fid) = ir
            .entries
            .iter()
            .find(|(n, _)| n == entry)
            .ok_or_else(|| format!("no entry {entry}"))?;
        let abi = entry_abi(ir, *fid).map_err(|e| e.to_string())?;
        let wrapper = self
            .lir
            .find_func(&format!("entry${entry}"))
            .ok_or_else(|| format!("no wrapper for {entry}"))?;
        let codec = Codec {
            types: &ir.types,
            params: &ir.params,
        };
        let mut m = Machine::new(self.lir);
        m.begin(budget);
        let res_off = align_up(abi.args_size, 16);
        let base = m
            .region_mut()
            .chunk(res_off + abi.result_size + 16)
            .ok_or("out of memory")?;
        let res_at = base + res_off;
        m.region_mut().write_u32(base, args.len() as u32);
        for (v, (ty, off)) in args.iter().zip(&abi.params) {
            codec
                .write(&mut m, *ty, v, base + off)
                .ok_or("the codec cannot write an argument")?;
        }
        let args_bytes = m.region().bytes(base, abi.args_size).ok_or("args area")?.to_vec();
        let mut host = Host(self.bridge.as_ref());
        let t = Instant::now();
        let run = m.call(
            wrapper,
            &[Const::I32(base as i32), Const::I32(res_at as i32)],
            &mut host,
        );
        let ns = t.elapsed().as_nanos() as u64;
        let r = m.region();
        let counts = r.counts();
        let mem_len = r.chunks().last().map_or(0, |(a, l)| a + l);
        let mut s = Step {
            steps: counts.steps,
            cells: counts.cells,
            peak: counts.depth,
            live: r.live_blocks(),
            copies: r.copies(),
            mem_len,
            ns,
            ..Step::default()
        };
        s.class = match &run {
            Ok(Returned::Value(_)) => OK,
            Ok(Returned::Failed(_)) => FAILED,
            Err(LirError::Trap(_)) => TRAP,
            Err(LirError::Internal(_)) => INTERNAL,
        };
        if let Err(LirError::Internal(msg)) = &run {
            return Err(format!("the interpreter hit an internal error: {msg}"));
        }
        if let Some((kind, site)) = r.trap().filter(|_| s.class == TRAP) {
            s.trap_kind = bench_lir::run_block::trap_code(kind);
            s.trap_site = site.0;
        }
        s.result = r.bytes(res_at, abi.result_size).ok_or("result area")?.to_vec();
        if want_hash {
            let mem = r.bytes(16, mem_len - 16).ok_or("memory")?;
            s.hash = hash_memory(mem);
            if self.keep.get() {
                s.mem = mem.to_vec();
            }
        }
        Ok((s, args_bytes))
    }
}
