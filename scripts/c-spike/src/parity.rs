//! `parity`: every call of a scenario list, and each with its budgets cut, run on the LIR
//! interpreter and on the C child, held to one another on the way it ended (value, failure, trap
//! kind and site), the counts, the live blocks, the result's bytes and a hash of all of memory.

use crate::engine::CEngine;
use crate::harness::{self, Built};
use crate::reference::{Reference, Step, TRAP};
use bench_rt::{Budget, Val};
use std::collections::BTreeMap;

pub struct Case {
    pub entry: &'static str,
    pub args: Vec<Val>,
}

fn f(x: f64) -> Val {
    Val::F64(x)
}

fn i(n: i64) -> Val {
    Val::Int(n)
}

pub fn big() -> Budget {
    Budget {
        steps: 100_000_000_000,
        depth: 372,
        cells: 100_000_000_000,
    }
}

/// FM voices: ordinary notes, edges, the conversion trap, and 200 audio-rate blocks of 128 samples.
fn fm_cases() -> Vec<Case> {
    let mut v = Vec::new();
    let mut voice = |hz: f64, s: f64, sr: f64| {
        v.push(Case {
            entry: "voice",
            args: vec![f(hz), f(s), f(sr)],
        })
    };
    voice(440.0, 0.01, 44100.0);
    voice(110.5, 0.05, 22050.0);
    voice(880.0, 0.02, 48000.0);
    voice(261.63, 0.0, 44100.0);
    voice(0.0, 0.02, 8000.0);
    voice(440.0, 0.001, 44100.0);
    voice(12345.678, 0.03, 96000.0);
    voice(440.0, -1.0, 44100.0);
    voice(f64::NAN, 0.01, 44100.0);
    voice(f64::INFINITY, 0.01, 44100.0);
    voice(440.0, 1e30, 44100.0);
    voice(440.0, f64::NAN, 44100.0);
    voice(440.0, 0.01, 0.0);
    voice(440.0, 0.5, 44100.0);
    for k in 0..200 {
        voice(55.0 * 2f64.powf(f64::from(k) / 24.0), 128.0 / 44100.0, 44100.0);
    }
    v
}

fn optics_cases() -> Vec<Case> {
    let mut v = Vec::new();
    v.push(Case {
        entry: "dgBuild",
        args: vec![],
    });
    v.push(Case {
        entry: "bridgeOne",
        args: vec![],
    });
    v.push(Case {
        entry: "bridgeNone",
        args: vec![],
    });
    for n in [1, 2, 3, 5, 7] {
        for theta in [0.0, 0.05, 0.15, -0.1, f64::NAN] {
            v.push(Case {
                entry: "dgSpot",
                args: vec![i(n), f(theta)],
            });
        }
    }
    for m in [1, 2, 3, 5, 9, 17] {
        for theta in [0.0, 0.1, 0.3, f64::NAN] {
            v.push(Case {
                entry: "dgRaw",
                args: vec![i(m), f(theta)],
            });
        }
    }
    v
}

pub fn cases(program: &str) -> Vec<Case> {
    match program {
        "fm" => fm_cases(),
        _ => optics_cases(),
    }
}

/// The budgets a base run's counts suggest cutting: one step short, half, one, none; likewise for cells
/// and depth.
fn cuts(base: &Step) -> Vec<(String, Budget)> {
    let b = big();
    let mut out = Vec::new();
    for s in [base.steps.saturating_sub(1), base.steps / 2, 1, 0] {
        out.push((format!("steps={s}"), Budget { steps: s, ..b }));
    }
    if base.cells > 0 {
        for c in [base.cells - 1, base.cells / 2, 0] {
            out.push((format!("cells={c}"), Budget { cells: c, ..b }));
        }
    }
    if base.peak > 0 {
        for d in [base.peak - 1, base.peak / 2, 0] {
            out.push((format!("depth={d}"), Budget { depth: d, ..b }));
        }
    }
    out
}

#[derive(Default)]
pub struct Tally {
    pub calls: usize,
    pub traps: usize,
    pub by_class: BTreeMap<String, usize>,
    pub mismatches: Vec<String>,
    pub bridged: u64,
    pub hashed_bytes: u64,
    /// Calls whose memory differed only in NaN words (both sides a NaN), and how many words.
    pub nan_only: usize,
    pub nan_words: usize,
}

/// `Some(n)` when the two memories differ only in `n` aligned 8-byte words that are a NaN in both.
fn nan_only_difference(a: &[u8], b: &[u8]) -> Option<usize> {
    if a.len() != b.len() {
        return None;
    }
    let nan = |w: u64| (w >> 52) & 0x7ff == 0x7ff && w & 0x000f_ffff_ffff_ffff != 0;
    let mut n = 0;
    for (x, y) in a.chunks(8).zip(b.chunks(8)) {
        if x == y {
            continue;
        }
        let (wx, wy) = (
            u64::from_le_bytes(x.try_into().ok()?),
            u64::from_le_bytes(y.try_into().ok()?),
        );
        if !(nan(wx) && nan(wy)) {
            return None;
        }
        n += 1;
    }
    Some(n)
}

pub fn run(built: &Built, only_entry: Option<&str>) -> Result<Tally, String> {
    let reference = Reference::new(&built.lowered.ir, &built.lowered.lir);
    let proc = harness::spawn(&built.exe)?;
    let mut ce = CEngine {
        proc,
        lir: &built.lowered.lir,
        bridge: reference.bridge.as_ref(),
    };
    let mut t = Tally::default();
    let check = |label: &str, case: &Case, budget: Budget, ce: &mut CEngine, t: &mut Tally| -> Result<Step, String> {
        let (want, args) = reference.run(case.entry, &case.args, budget, true)?;
        let k = built.entry_index(case.entry);
        let (got, cb) = ce.call(k, &args, budget, true)?;
        t.calls += 1;
        t.bridged += u64::from(cb.count);
        t.hashed_bytes += u64::from(want.mem_len);
        let kind = match want.class {
            0 => "value".to_string(),
            1 => "failed".to_string(),
            2 => {
                t.traps += 1;
                format!("trap kind {}", want.trap_kind)
            }
            _ => "internal".to_string(),
        };
        *t.by_class.entry(kind).or_default() += 1;
        let d = got.diff(&want, true);
        if !d.is_empty() {
            // Only the memory hash differing: look at the bytes. A NaN's sign and payload are not
            // fixed by IEEE 754 when two NaNs meet, and an optimizing compiler orders the operands
            // as it likes; the canonical state hash writes every NaN as the one quiet NaN.
            let hash_only = d
                .iter()
                .all(|x| x.starts_with("memory hash") || x.starts_with("result bytes"));
            if hash_only || std::env::var("C_SPIKE_LOCATE").is_ok() {
                reference.keep.set(true);
                let (again, _) = reference.run(case.entry, &case.args, budget, true)?;
                reference.keep.set(false);
                let theirs = ce.dump()?;
                let words = nan_only_difference(&again.mem, &theirs);
                let result_ok = want.result == got.result || nan_only_difference(&want.result, &got.result).is_some();
                if hash_only && words.is_some() && result_ok {
                    t.nan_only += 1;
                    t.nan_words += words.unwrap_or(0);
                    return Ok(want);
                }
                let n = again.mem.len().min(theirs.len());
                let firsts: Vec<usize> = (0..n).filter(|k| again.mem[*k] != theirs[*k]).take(6).collect();
                eprintln!(
                    "locate {}{:?} {label}: first differing bytes at {:?} (address - 16); interp {:02x?} child {:02x?}",
                    case.entry,
                    case.args,
                    firsts,
                    firsts.iter().map(|k| again.mem[*k]).collect::<Vec<_>>(),
                    firsts.iter().map(|k| theirs[*k]).collect::<Vec<_>>()
                );
            }
            t.mismatches
                .push(format!("{}({:?}) {label}: {}", case.entry, case.args, d.join("; ")));
        }
        Ok(want)
    };
    for case in cases(built.prog.name) {
        if only_entry.is_some_and(|e| e != case.entry) {
            continue;
        }
        let base = check("base", &case, big(), &mut ce, &mut t)?;
        if base.class == TRAP {
            continue;
        }
        for (label, b) in cuts(&base) {
            check(&label, &case, b, &mut ce, &mut t)?;
        }
    }
    ce.proc.quit();
    Ok(t)
}
