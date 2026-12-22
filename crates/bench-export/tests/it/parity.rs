//! The export's parity bar, through the export folder (leaf o54jI4). A stranger gets a folder from `wb export c`:
//! this file takes the same folder (`export_c`), builds it with the `cc` line it prints (under `-Wall -Wextra -Werror
//! -std=c11`, the flavors below), and drives it with seeded logs through ONE generic `main.c` the harness writes
//! (it reads a script of gives, sets and steps from stdin and prints each instant's state hash and text). What the
//! C run prints is compared with `wb-run`'s own run of the same Program (`Run`, what `wb play --hash-every step`
//! runs): a give's verdict, a step's status, the state hash and the text of every instant.
//!
//! The one thing the harness adds to the folder is a wrapper unit, `<p>_t.c`, which includes `<p>.c` and exposes the
//! state's hash (the unit's own `bs_<p>_sd` table and hash walker): a stranger has the record's checkpoint hashes,
//! not one for each instant. The wrapper takes the place of `<p>.c` in the printed line; every other word of the
//! line is the folder's own.

use crate::cc::{compilers, scratch};
use crate::fixtures::Fixture;
use crate::oracle_memo::Memo;
use crate::ports::{Arg, Op, Oracle};
use bench_c::Budgets;
use bench_check::{Checked, DeclInfo, FloatTy, IntTy, MemorySources, TyId, TyKind, check};
use bench_eval::{Budget, Program as EvalProgram};
use bench_export::export::{Folder, Target, export_c};
use bench_export::header::Header;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, LazyLock, Mutex, OnceLock};
use wb_run::composed::Composed;
use wb_run::{Input, PortKind, RunOptions, Seconds, WallReading, WorkbenchRun};

// ---- the corpus ----

/// One source file of the corpus, built: its Programs and workbenches are the targets.
struct Source {
    fix: Fixture,
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A workbench folder under `base` (its entry file and the `packages/*/` beside it, with each package's `data/`),
/// built. The error says why a file does not build.
fn example_under(base: PathBuf, dir: &str, entry: &str) -> Result<Source, String> {
    let base = base.join(dir);
    let read = |p: &Path| std::fs::read_to_string(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
    let mut m = MemorySources::new();
    if let Ok(entries) = std::fs::read_dir(base.join("packages")) {
        for e in entries {
            let pd = e.expect("entry").path();
            let pname = pd.file_name().and_then(|n| n.to_str()).expect("name").to_string();
            let mut files: Vec<(String, String)> = Vec::new();
            for f in std::fs::read_dir(&pd).expect("package") {
                let fp = f.expect("entry").path();
                if fp.extension().is_some_and(|x| x == "bench") {
                    let fname = fp.file_name().and_then(|n| n.to_str()).expect("name").to_string();
                    files.push((fname, read(&fp)));
                }
            }
            let refs: Vec<(&str, &str)> = files.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
            m = m.with_package_files(&pname, &refs);
            // a package's `data/` files, which its `file` declarations read
            if let Ok(rd) = std::fs::read_dir(pd.join("data")) {
                for f in rd {
                    let fp = f.expect("entry").path();
                    let fname = fp.file_name().and_then(|n| n.to_str()).expect("name").to_string();
                    m = m.with_package_data_file(&pname, &format!("data/{fname}"), &std::fs::read(&fp).expect("read"));
                }
            }
        }
    }
    let ck = check(entry, &read(&base.join(entry)), &m);
    if !ck.ok() {
        return Err(format!(
            "{dir}/{entry} does not check: {:?}",
            ck.diagnostics
                .iter()
                .map(|d| d.diagnostic.message.clone())
                .collect::<Vec<_>>()
        ));
    }
    let ck: &'static Checked = Box::leak(Box::new(ck));
    let built =
        EvalProgram::build(ck, Budget::default()).map_err(|e| format!("{dir}/{entry} does not build: {e:?}"))?;
    Ok(Source {
        fix: Fixture {
            name: dir.to_string(),
            ck,
            eval: built.program,
            program: String::new(),
        },
    })
}

/// A workbench folder of `examples/`, built.
fn example(dir: &str, entry: &str) -> Result<Source, String> {
    example_under(root().join("examples"), dir, entry)
}

/// A workbench folder of the test fixtures (`crates/fixtures/`), built: the gallery's stand-ins used to live
/// under `examples/workbench-page/`.
fn fixture(dir: &str, entry: &str) -> Result<Source, String> {
    example_under(root().join("crates/fixtures"), dir, entry)
}

/// A source given as text (a leg of the stage 2 dogfood, a fixture of this crate's tests).
fn from_fixture(fix: Fixture) -> Source {
    Source { fix }
}

/// What a target of a source is.
enum Tgt {
    Program(String),
    Workbench(String, Box<wb_run::composed::Composed>),
}

/// The targets of a source, in the order the file lists them: a Program (it has a `language`) or a workbench.
fn targets(s: &mut Source) -> Vec<Tgt> {
    let workbenches = wb_workbench::workbenches(s.fix.ck, &s.fix.eval);
    let mut out = Vec::new();
    for name in s.fix.eval.programs() {
        if workbenches.contains(&name) {
            let c = wb_workbench::compose(s.fix.ck, &mut s.fix.eval, &name);
            if let Some(rec) = c.record {
                out.push(Tgt::Workbench(name, Box::new(rec)));
            }
        } else if wb_run::language_of(s.fix.ck, &s.fix.eval, &name).is_some() {
            out.push(Tgt::Program(name));
        }
    }
    out
}

/// The gallery's entries (`examples/gallery/gallery.json`) as (directory, entry file).
fn gallery() -> Vec<(String, String)> {
    let text = std::fs::read_to_string(root().join("examples/gallery/gallery.json")).expect("gallery.json");
    let v = wb_base::json::parse(&text).expect("gallery.json is JSON");
    v.as_array()
        .expect("an array")
        .iter()
        .map(|e| {
            let path = e.get("path").and_then(|p| p.as_str()).expect("path");
            let rel = path.strip_prefix("examples/").expect("under examples");
            let (dir, entry) = rel.rsplit_once('/').expect("an entry file");
            (dir.to_string(), entry.to_string())
        })
        .collect()
}

/// Every source of the corpus, by label: the gallery's entries, the two test fixtures of
/// `crates/fixtures/workbench-page` (the camera and the survey, which the gallery's entries replaced), the stage 2
/// legs, the kinds source, and the four-part pipeline of `compose.rs`. Each builds when
/// it is called, on the thread that uses it (a built program is not `Send`); a file that does not build panics there.
fn corpus_sources() -> Vec<(String, Box<dyn Fn() -> Source + Send + Sync>)> {
    let mut v: Vec<(String, Box<dyn Fn() -> Source + Send + Sync>)> = Vec::new();
    let entries = gallery();
    for (dir, entry) in entries {
        let label = dir.clone();
        v.push((
            label,
            Box::new(move || example(&dir, &entry).unwrap_or_else(|e| panic!("{e}"))),
        ));
    }
    // The test fixtures, under the labels they carried as `examples/` entries.
    for (dir, entry) in [
        ("workbench-page/camera", "camera.bench"),
        ("workbench-page/survey", "survey.bench"),
    ] {
        let label = dir.to_string();
        v.push((
            label,
            Box::new(move || fixture(dir, entry).unwrap_or_else(|e| panic!("{e}"))),
        ));
    }
    for leg in ["langplay-sonnet", "langplay-haiku", "data-sonnet", "data-haiku"] {
        v.push((leg.to_string(), Box::new(move || from_fixture(Fixture::leg(leg)))));
    }
    v.push(("kinds".into(), Box::new(|| from_fixture(Fixture::kinds()))));
    v.push((
        "pipeline".into(),
        Box::new(|| {
            from_fixture(crate::compose::workbench(
                crate::compose::PIPELINE,
                &[("pipe", crate::compose::PIPE)],
            ))
        }),
    ));
    // the slow ones first, so the last thread to finish is not the one that began last
    v.sort_by_key(|(l, _)| {
        !matches!(
            l.as_str(),
            "reaction-diffusion" | "lens-bench" | "playground" | "grotesk"
        )
    });
    v
}

// ---- values the logs draw ----

/// A xorshift stream, so a log is its seed (`WB_SEED=<n>` replays one).
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1)
    }
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
}

fn seed_base() -> u64 {
    std::env::var("WB_SEED")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0x5eed)
}

const WORDS: [&str; 7] = ["", "a", "héllo", "日本", "x y", "𝄞", "streak 7"];

/// What one parameter of a give, set or slider takes, from its checked type.
#[derive(Clone, Debug)]
enum Gen {
    Int {
        lo: i64,
        hi: i64,
        ranged: bool,
    },
    Float {
        lo: f64,
        hi: f64,
        single: bool,
        ranged: bool,
    },
    Bool,
    Text,
    Enum(Vec<String>),
}

fn leak(s: &str) -> &'static str {
    Box::leak(s.to_string().into_boxed_str())
}

/// The generator for a value of type `ty`, or `None` when the type is no plain parameter (an optional, a list, a
/// file, a record inside a record, a char).
fn gen_of(ck: &Checked, ty: TyId) -> Option<Gen> {
    let (base, range) = match ck.types.kind(ty) {
        TyKind::Range { base, lo, hi } => (*base, Some((f64::from_bits(*lo), f64::from_bits(*hi)))),
        _ => (ty, None),
    };
    match ck.types.kind(base) {
        TyKind::Int(it) => {
            let (lo, hi) = match it {
                IntTy::U8 => (0, 255),
                IntTy::U16 => (0, 65_535),
                IntTy::I16 => (-32_768, 32_767),
                IntTy::U32 | IntTy::U64 => (0, 1_000_000),
                IntTy::Int | IntTy::I64 => (-1_000_000, 1_000_000),
            };
            Some(match range {
                Some((a, b)) if a.is_finite() && b.is_finite() => Gen::Int {
                    lo: a.max(-1.0e12) as i64,
                    hi: (b.min(1.0e12) as i64).max(a.max(-1.0e12) as i64),
                    ranged: true,
                },
                _ => Gen::Int { lo, hi, ranged: false },
            })
        }
        TyKind::Float(ft) => {
            let single = matches!(ft, FloatTy::F32);
            Some(match range {
                Some((a, b)) if a.is_finite() && b.is_finite() => Gen::Float {
                    lo: a,
                    hi: b,
                    single,
                    ranged: true,
                },
                _ => Gen::Float {
                    lo: -100.0,
                    hi: 100.0,
                    single,
                    ranged: false,
                },
            })
        }
        TyKind::Bool => Some(Gen::Bool),
        TyKind::String => Some(Gen::Text),
        TyKind::Enum(d) => match ck.decl(*d) {
            Some(DeclInfo::Enum { members }) => Some(Gen::Enum(members.clone())),
            _ => None,
        },
        _ => None,
    }
}

fn draw(g: &Gen, r: &mut Rng) -> Arg {
    match g {
        Gen::Int { lo, hi, ranged } => {
            if *ranged && r.below(12) == 0 {
                return Arg::I(if r.below(2) == 0 { lo - 1 } else { hi + 1 });
            }
            let span = (hi - lo) as u64 + 1;
            Arg::I(match r.below(10) {
                0 => *lo,
                1 => *hi,
                _ => lo + r.below(span) as i64,
            })
        }
        Gen::Float { lo, hi, single, ranged } => {
            let x = if *ranged && r.below(12) == 0 {
                if r.below(2) == 0 { lo - 1.0 } else { hi + 1.0 }
            } else {
                match r.below(10) {
                    0 => *lo,
                    1 => *hi,
                    _ => lo + r.unit() * (hi - lo),
                }
            };
            Arg::F(if *single { f64::from(x as f32) } else { x })
        }
        Gen::Bool => Arg::B(r.below(2) == 1),
        Gen::Text => Arg::S(WORDS[r.below(WORDS.len() as u64) as usize].to_string()),
        Gen::Enum(m) => {
            let i = r.below(m.len() as u64) as usize;
            Arg::E(i as u32, leak(&m[i]))
        }
    }
}

/// An argument as the generic main reads it from a script line.
fn token(a: &Arg) -> String {
    match a {
        Arg::F(x) => format!("{x:?}"),
        Arg::I(i) => i.to_string(),
        Arg::B(b) => u8::from(*b).to_string(),
        Arg::S(s) if s.is_empty() => "-".to_string(),
        Arg::S(s) => s.bytes().map(|b| format!("{b:02x}")).collect(),
        Arg::E(i, _) => i.to_string(),
        Arg::Raw(b) => b.iter().map(|b| format!("{b:02x}")).collect(),
    }
}

fn json_arg(a: &Arg) -> String {
    match a {
        Arg::F(x) => format!("{x:?}"),
        Arg::I(i) => i.to_string(),
        Arg::B(b) => b.to_string(),
        Arg::S(s) => format!("{s:?}"),
        Arg::E(_, n) => format!("{n:?}"),
        Arg::Raw(_) => unreachable!("no raw argument is drawn"),
    }
}

/// The JSON of a port's record from its fields and arguments (no fields: the bare value).
fn json_of(fields: &[&str], args: &[Arg]) -> wb_base::Value {
    let text = if fields.is_empty() {
        json_arg(&args[0])
    } else {
        let parts: Vec<String> = fields
            .iter()
            .zip(args)
            .map(|(f, a)| format!("{f:?}: {}", json_arg(a)))
            .collect();
        format!("{{{}}}", parts.join(", "))
    };
    wb_base::json::parse(&text).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

// ---- what a Program can be driven by: the calls its header declares ----

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Event,
    Value,
    Slider,
    /// `<p>_adjust_<control>`: a `target` entry.
    Adjust,
}

/// One C function a log calls: a give, a set or a slider.
#[derive(Clone, Debug)]
struct CallSpec {
    /// The C function.
    func: String,
    /// The oracle's input name.
    input: String,
    kind: Kind,
    /// The record's field names; none for a bare value.
    fields: Vec<&'static str>,
    /// One generator for each C parameter after the run.
    slots: Vec<Gen>,
}

/// A function the header declares: its parameters' (type, name) after the run.
type Protos = HashMap<String, Vec<(String, String)>>;

/// The `wb_status` functions of a header.
fn protos(header: &str) -> Protos {
    let mut out = Protos::new();
    for (at, _) in header.match_indices("wb_status ") {
        let rest = &header[at + "wb_status ".len()..];
        let Some(open) = rest.find('(') else { continue };
        let name = &rest[..open];
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            continue;
        }
        let Some(close) = rest[open..].find(')') else { continue };
        let params: Vec<(String, String)> = rest[open + 1..open + close]
            .split(',')
            .skip(1)
            .map(|p| {
                let p = p.trim();
                let cut = p.rfind([' ', '*']).map_or(0, |i| i + 1);
                (p[..cut].trim().to_string(), p[cut..].to_string())
            })
            .collect();
        out.insert(name.to_string(), params);
    }
    out
}

/// The calls the Program `program`'s ports and params give a log. `func` names the C function of a port or of a
/// union case (`give` or `set`, then the port, then the case) and `input` the oracle's input of it. A port that has
/// no plain C parameters (a file pick, a list) is not driven and is named in the second answer, with why.
fn calls_of(
    fix: &Fixture,
    program: &str,
    protos: &Protos,
    func: &dyn Fn(&str, &str) -> String,
    input: &dyn Fn(&str) -> String,
) -> (Vec<CallSpec>, Vec<String>) {
    let ck = fix.ck;
    let lang = wb_run::language_of(ck, &fix.eval, program).expect("a language");
    let mut calls = Vec::new();
    let mut skipped = Vec::new();
    let record_slots = |ty: TyId| -> Option<(Vec<&'static str>, Vec<Gen>)> {
        let TyKind::Record(d) = ck.types.kind(ty) else {
            return None;
        };
        let Some(DeclInfo::Record { fields }) = ck.decl(*d) else {
            return None;
        };
        let mut names = Vec::new();
        let mut slots = Vec::new();
        for f in fields {
            names.push(leak(&f.name));
            slots.push(gen_of(ck, f.ty)?);
        }
        if names.is_empty() {
            // a record with no fields is `{}` for the oracle (no fields and no arguments would be `null`, which a
            // union case with no fields is); one name and no argument makes the object
            names.push("_");
        }
        Some((names, slots))
    };
    let mut add = |port: &str, case: Option<&str>, kind: Kind, shape: Option<(Vec<&'static str>, Vec<Gen>)>| {
        let verb = if kind == Kind::Value { "set" } else { "give" };
        let name = match case {
            Some(c) => format!("{port}_{c}"),
            None => port.to_string(),
        };
        let f = func(verb, &name);
        match shape {
            None => skipped.push(format!("{f}: a parameter has no plain C form")),
            Some((fields, slots)) => match protos.get(&f) {
                None => skipped.push(format!("{f}: the header declares none")),
                Some(p) if p.len() != slots.len() => {
                    skipped.push(format!("{f}: {} parameters in C, {} fields", p.len(), slots.len()))
                }
                Some(_) => calls.push(CallSpec {
                    func: f,
                    input: input(case.unwrap_or(port)),
                    kind,
                    fields,
                    slots,
                }),
            },
        }
    };
    for port in &lang.ports {
        if port.effect.is_some() {
            continue;
        }
        match &port.kind {
            PortKind::EventIn { cases: Some(_), .. } => {
                let TyKind::Union(d) = ck.types.kind(port.item) else {
                    continue;
                };
                let Some(DeclInfo::Union { cases }) = ck.decl(*d) else {
                    continue;
                };
                for c in cases {
                    let mut names = Vec::new();
                    let mut slots = Some(Vec::new());
                    for f in &c.fields {
                        names.push(leak(&f.name));
                        match (gen_of(ck, f.ty), slots.as_mut()) {
                            (Some(g), Some(s)) => s.push(g),
                            _ => slots = None,
                        }
                    }
                    add(&port.name, Some(&c.name), Kind::Event, slots.map(|s| (names, s)));
                }
            }
            PortKind::EventIn { .. } | PortKind::EventLast { .. } => {
                add(&port.name, None, Kind::Event, record_slots(port.item));
            }
            PortKind::Value { .. } => {
                let shape = match record_slots(port.item) {
                    Some(s) => Some(s),
                    None => gen_of(ck, port.item).map(|g| (Vec::new(), vec![g])),
                };
                add(&port.name, None, Kind::Value, shape);
            }
            _ => {}
        }
    }
    (calls, skipped)
}

/// The adjusts a header declares, as calls: an optional target's takes `has` first. A vector is not drawn.
fn adjust_calls(ck: &Checked, header: &Header) -> Vec<CallSpec> {
    header
        .adjustable()
        .filter_map(|(func, address, ty)| {
            let slots = match ck.types.kind(ty) {
                TyKind::Optional(inner) => vec![Gen::Bool, gen_of(ck, *inner)?],
                _ => vec![gen_of(ck, ty)?],
            };
            Some(CallSpec {
                func: func.to_string(),
                input: address.to_string(),
                kind: Kind::Adjust,
                fields: Vec::new(),
                slots,
            })
        })
        .collect()
}

/// One op of a log: a call of `calls[k]` with these arguments, or a step.
#[derive(Clone, Debug)]
enum Sc {
    Call(usize, Vec<Arg>),
    Step,
}

/// A log from one seed: about two ops in five are steps, the rest calls; it ends in a step.
fn log_of(calls: &[CallSpec], seed: u64, len: usize) -> Vec<Sc> {
    let mut r = Rng::new(seed);
    let mut v = Vec::new();
    for _ in 0..len {
        if calls.is_empty() || r.below(5) < 2 {
            v.push(Sc::Step);
        } else {
            let k = r.below(calls.len() as u64) as usize;
            let args = calls[k].slots.iter().map(|g| draw(g, &mut r)).collect();
            v.push(Sc::Call(k, args));
        }
    }
    v.push(Sc::Step);
    v
}

// ---- the C side: the folder, its generic main and its build ----

/// `ms` of the wall clock's first reading: 2026-12-12T12:00:00Z.
const DAY1: i64 = 1_797_076_800_000;

/// The argument conversion of one C parameter type in the generic main.
fn conv(ty: &str) -> String {
    match ty {
        "double" | "float" => format!("({ty})strtod(tok(), NULL)"),
        "bool" => "(bool)atoi(tok())".to_string(),
        "const char *" => "text_arg()".to_string(),
        t if t.starts_with("int") || t.starts_with("uint") => format!("({t})strtoll(tok(), NULL, 10)"),
        t => format!("({t})atoi(tok())"),
    }
}

/// The shared top of a generic main: the script's tokens, a text argument and hex.
const MAIN_TOP: &str = r#"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
static void hex(const uint8_t *b, size_t n) { size_t i; for (i = 0; i < n; i++) printf("%02x", b[i]); }
static char *cursor;
static const char *tok(void) { char *t = strtok(cursor, " \n"); cursor = NULL; return t ? t : "0"; }
static char textbuf[16][4096];
static int textn;
static __attribute__((unused)) const char *text_arg(void) {
  const char *t = tok();
  char *out = textbuf[textn++ % 16];
  size_t n = 0;
  if (t[0] == '-' && t[1] == 0) { out[0] = 0; return out; }
  for (; t[0] && t[1]; t += 2) { char h[3] = {t[0], t[1], 0}; out[n++] = (char)strtol(h, NULL, 16); }
  out[n] = 0;
  return out;
}
"#;

/// The generic main of a Program: `G <k> <args>` calls the k-th call, `S [<epoch ms>]` steps; every status is
/// printed, and after a step that did not trap the state's hash and the text.
fn program_main(p: &str, calls: &[CallSpec], protos: &Protos, has_step: bool, has_text: bool) -> String {
    let wall = protos.get(&format!("{p}_step")).is_some_and(|x| !x.is_empty());
    let mut cases = String::new();
    for (k, c) in calls.iter().enumerate() {
        let args: String = protos[&c.func].iter().map(|(t, _)| format!(", {}", conv(t))).collect();
        cases.push_str(&format!("      case {k}: s = {}(run{args}); break;\n", c.func));
    }
    let text = if has_text {
        format!(
            "  {{ wb_text t; wb_status s = {p}_text(run, &t); if (s != WB_OK) printf(\"text %d\\n\", s); else {{ printf(\"T \"); hex((const uint8_t *)t.utf8, t.len); printf(\"\\n\"); }} }}\n"
        )
    } else {
        String::new()
    };
    let step = if !has_step {
        "s = WB_BAD_CALL;".to_string()
    } else if wall {
        format!(
            "{{ wb_WallTime now; now.epochMs = strtoll(tok(), NULL, 10); now.offsetMinutes = 0; s = {p}_step(run, now); }}"
        )
    } else {
        format!("s = {p}_step(run);")
    };
    let up = p.to_ascii_uppercase();
    format!(
        r#"#include "{p}.h"
#include "wb_cli.h"
{MAIN_TOP}
int wbh_hash({p}_run *run, uint8_t out[32]);
static void report({p}_run *run) {{
  uint8_t out[32];
  int r = wbh_hash(run, out);
  printf("H "); if (r) printf("E%d", r); else hex(out, 32); printf("\n");
{text}}}
int main(int argc, char **argv) {{
  unsigned seed = argc > 1 ? (unsigned)atoi(argv[1]) : 0u;
  size_t size = argc > 2 ? (size_t)atol(argv[2]) : (size_t){up}_MEMORY_MIN * 4 + ((size_t)1 << 22);
  unsigned char *buf = malloc(size + 16);
  wb_cli *cli = wb_cli_new(NULL, NULL);
  wb_options o; {p}_run *run = NULL; wb_status s; char line[16384];
  memset(&o, 0, sizeof o); o.seed = seed;
  s = {p}_open(buf + 3, size, wb_cli_host(cli), &o, &run);
  printf("open %d\n", s);
  if (s != WB_OK) {{ if (run) {p}_close(run); wb_cli_free(cli); free(buf); return 0; }}
  report(run);
  while (fgets(line, sizeof line, stdin)) {{
    cursor = line;
    switch (line[0]) {{
    case 'G': {{
      int k; strtok(cursor, " \n"); cursor = NULL; k = atoi(tok());
      switch (k) {{
{cases}      default: s = WB_BAD_CALL; break;
      }}
      printf("give %d\n", s);
      break;
    }}
    case 'S':
      strtok(cursor, " \n"); cursor = NULL;
      {step}
      printf("step %d\n", s);
      if (s == WB_TRAPPED) {{ printf("trap %s\n", {p}_trap(run).name); }} else {{ report(run); }}
      break;
    default: break;
    }}
  }}
  printf("close %d\n", {p}_close(run));
  wb_cli_free(cli);
  free(buf);
  return 0;
}}
"#
    )
}

/// The wrapper unit that takes `<p>.c`'s place in the build: the unit and a function that hashes its state.
fn hash_wrapper(p: &str, fname: &str) -> String {
    format!(
        "#include \"{p}.c\"\nint {fname}({p}_run *run, uint8_t out[32]) {{\n  bh_frame frames[256];\n  return bs_{p}_bh_state_hash(&bs_{p}_sd_desc, run->bs.x.mem, run->bs.x.mem_len, bs_{p}_prog.state_home, frames, 256, out);\n}}\n"
    )
}

/// A way to build the folder: the compiler (and its `-arch`), the `-O` level and the flags that go with it, and what
/// the export does with the step budgets.
#[derive(Clone, Debug)]
struct Flavor {
    name: &'static str,
    cc: Vec<String>,
    flags: Vec<&'static str>,
    budgets: Budgets,
    /// Whether the warnings in `KNOWN_WARNINGS` are let through (the defect probes build without them).
    known: bool,
}

impl Flavor {
    /// A build that strips the budgets cannot trap where the oracle's budget does: a log the oracle traps in is
    /// out of its budget, and is not compared.
    fn skip_traps(&self) -> bool {
        matches!(self.budgets, Budgets::Strip)
    }
}

fn flavor(name: &'static str, cc: &[&str], flags: &[&'static str], budgets: Budgets) -> Flavor {
    Flavor {
        name,
        cc: cc.iter().map(|s| s.to_string()).collect(),
        flags: flags.to_vec(),
        budgets,
        known: true,
    }
}

/// Targets whose export does not build warning-free, with the flag that lets it through here: each is a defect
/// of the export, held by a red probe until it is fixed. Empty today: the wire-less workbench builds
/// warning-free (leaf nwXHM3), and its probe holds that.
const KNOWN_WARNINGS: &[(&str, &str)] = &[];

/// The units that include a vendored single-file library: compiled apart, without warnings (README, Traps).
/// Empty today: the stb glue scopes the vendored header's unused-function warning to the include, so it
/// builds like any other unit (leaf nwXHM3).
const LAX: [&str; 0] = [];

const SANITIZE: [&str; 3] = ["-O0", "-fsanitize=address,undefined", "-fno-sanitize-recover=undefined"];

/// What the folder is built into: one scratch folder of its own for each target and flavor.
struct Built {
    bin: PathBuf,
}

fn digest(parts: &[&[u8]]) -> String {
    let mut all = Vec::new();
    for p in parts {
        all.extend_from_slice(&(p.len() as u64).to_le_bytes());
        all.extend_from_slice(p);
    }
    wb_base::sha256_hex(&all)
}

/// Builds `folder` for `fl` the way its README says: its own `cc` line, run inside the folder, with the harness's
/// `main.c` and the `wrappers` (name, text) that take the place of the units of the same name; `-Wall -Wextra
/// -Werror` and the flavor's flags are added. The compile is shared by everything that asks for the same bytes.
fn build(
    label: &str,
    folder: &Folder,
    main: &str,
    wrappers: &[(String, String)],
    fl: &Flavor,
) -> Result<Built, String> {
    static CACHE: OnceLock<Mutex<HashMap<String, PathBuf>>> = OnceLock::new();
    static N: AtomicU32 = AtomicU32::new(0);
    let mut parts: Vec<&[u8]> = vec![folder.cc.as_bytes(), main.as_bytes(), fl.name.as_bytes()];
    for (n, b) in &folder.files {
        parts.push(n.as_bytes());
        parts.push(b);
    }
    for (n, t) in wrappers {
        parts.push(n.as_bytes());
        parts.push(t.as_bytes());
    }
    let w = fl.cc.join(" ");
    parts.push(w.as_bytes());
    let key = digest(&parts);
    let cache = CACHE.get_or_init(Default::default);
    if let Some(hit) = cache.lock().expect("cache").get(&key) {
        return Ok(Built { bin: hit.clone() });
    }
    let dir = scratch(&format!(
        "parity-{}-{}",
        label.replace(['/', ':'], "-"),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    for (name, bytes) in &folder.files {
        let to = dir.join(name);
        std::fs::create_dir_all(to.parent().expect("a folder")).expect("mkdir");
        std::fs::write(&to, bytes).expect("write");
    }
    std::fs::write(dir.join("main.c"), main).expect("write main");
    for (name, text) in wrappers {
        std::fs::write(dir.join(name), text).expect("write wrapper");
    }
    let mut args: Vec<String> = Vec::new();
    let mut words = folder.cc.split_whitespace().skip(1); // `cc`
    while let Some(w) = words.next() {
        match w {
            "-O1" => args.extend(fl.flags.iter().map(|s| s.to_string())),
            "-std=c11" => args.extend(["-std=c11", "-Wall", "-Wextra", "-Werror"].map(String::from)),
            // the cache says where the binary goes
            "-o" => {
                words.next();
            }
            other if fl.known && LAX.contains(&other) => {
                // a vendored unit listed in LAX is compiled apart, without warnings (none is listed today)
                let mut c = vec![
                    "-std=c11".to_string(),
                    "-w".to_string(),
                    "-ffp-contract=off".to_string(),
                ];
                c.extend(fl.flags.iter().map(|s| s.to_string()));
                let object = format!("{other}.o");
                let out = Command::new(&fl.cc[0])
                    .args(&fl.cc[1..])
                    .args(&c)
                    .args(["-c", other, "-o", &object])
                    .current_dir(&dir)
                    .output()
                    .map_err(|e| format!("{}: {e}", fl.cc[0]))?;
                if !out.status.success() {
                    return Err(format!(
                        "{label} ({}): {other} does not compile: {}",
                        fl.name,
                        String::from_utf8_lossy(&out.stderr)
                    ));
                }
                args.push(object);
            }
            other => {
                let wrapped = other.strip_suffix(".c").map(|u| format!("{u}_t.c"));
                match wrapped {
                    Some(name) if wrappers.iter().any(|(n, _)| *n == name) => args.push(name),
                    _ => args.push(other.to_string()),
                }
            }
        }
    }
    if fl.known {
        // after `-Wextra`, which would switch the warning on again
        args.extend(
            KNOWN_WARNINGS
                .iter()
                .filter(|(l, _)| *l == label)
                .map(|(_, f)| f.to_string()),
        );
    }
    let words: Vec<std::ffi::OsString> = args.iter().map(Into::into).collect();
    let (bin, disk) = (dir.join("bin"), crate::cc_cache::dir());
    let out = crate::cc_cache::compile(&fl.cc, &words, &[], Some(&dir), Path::new("bin"), &disk)?;
    if !(out.status.success() && out.stderr.is_empty()) {
        return Err(format!(
            "{label} ({}): the folder's cc line fails: {} {}\n{}",
            fl.name,
            fl.cc.join(" "),
            args.join(" "),
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    cache.lock().expect("cache").insert(key, bin.clone());
    Ok(Built { bin })
}

/// Runs the built driver on a script; its whole output.
fn run_bin(bin: &Path, seed: u32, script: &str) -> Result<String, String> {
    let mut child = Command::new(bin)
        .arg(seed.to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("spawns: {e}"))?;
    let mut stdin = child.stdin.take().expect("stdin");
    let text = script.to_string();
    let writer = std::thread::spawn(move || {
        let _ = stdin.write_all(text.as_bytes());
    });
    let mut stdout = child.stdout.take().expect("stdout");
    let mut stderr = child.stderr.take().expect("stderr");
    let out_reader = std::thread::spawn(move || {
        let mut v = Vec::new();
        let _ = stdout.read_to_end(&mut v);
        v
    });
    let err_reader = std::thread::spawn(move || {
        let mut v = Vec::new();
        let _ = stderr.read_to_end(&mut v);
        v
    });
    // a run that never ends is a failure, not a hung suite
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(120);
    let status = loop {
        match child.try_wait().map_err(|e| format!("runs: {e}"))? {
            Some(s) => break s,
            None if std::time::Instant::now() > deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("the driver did not end in 120 s".to_string());
            }
            None => std::thread::sleep(std::time::Duration::from_millis(1)),
        }
    };
    let _ = writer.join();
    let stdout = out_reader.join().unwrap_or_default();
    let stderr = err_reader.join().unwrap_or_default();
    if !status.success() {
        return Err(format!(
            "the driver ended {status:?}: {}\n{}",
            String::from_utf8_lossy(&stderr),
            String::from_utf8_lossy(&stdout)
        ));
    }
    String::from_utf8(stdout).map_err(|e| format!("the output is not utf-8: {e}"))
}

// ---- one Program: the oracle's run, the C run, the comparison ----

/// What the oracle did with each op.
#[derive(Debug)]
enum Expect {
    /// A call accepted (`None`) or refused with a code.
    Call(Option<String>),
    Idle,
    Ran {
        hash: String,
        text: Option<String>,
    },
    Trap,
}

#[derive(Debug, Default, Clone)]
struct Stats {
    logs: usize,
    calls: usize,
    refused: usize,
    steps: usize,
    idle: usize,
    traps: usize,
    /// Logs left out because the oracle ran out of budget (a build that strips the budgets does not).
    skipped: usize,
}

impl Stats {
    fn add(&mut self, o: &Stats) {
        self.logs += o.logs;
        self.calls += o.calls;
        self.refused += o.refused;
        self.steps += o.steps;
        self.idle += o.idle;
        self.traps += o.traps;
        self.skipped += o.skipped;
    }
}

/// A Program made ready: its folder's files, what a log may call and how its main is written.
struct Rig {
    label: String,
    prefix: String,
    folder: Folder,
    calls: Vec<CallSpec>,
    skipped: Vec<String>,
    has_step: bool,
    has_text: bool,
    wall: bool,
    main: String,
    wrappers: Vec<(String, String)>,
}

fn rig(fix: &mut Fixture, label: &str, program: &str, budgets: Budgets) -> Result<Rig, String> {
    let folder = export_c(fix.ck, &mut fix.eval, Target::Program(program), budgets).map_err(|e| e.to_string())?;
    let header = String::from_utf8(
        folder
            .files
            .iter()
            .find(|(n, _)| *n == format!("{program}.h"))
            .expect("the header")
            .1
            .clone(),
    )
    .expect("utf-8");
    let protos = protos(&header);
    fix.program = program.to_string();
    let p = program.to_string();
    let (mut calls, skipped) = calls_of(
        fix,
        program,
        &protos,
        &|verb, name| format!("{p}_{verb}_{name}"),
        &|name| name.to_string(),
    );
    let declared = bench_export::header::header(fix.ck, &mut fix.eval, program).map_err(|e| e.to_string())?;
    calls.extend(adjust_calls(fix.ck, &declared));
    let has_step = protos.contains_key(&format!("{p}_step"));
    let has_text = protos.contains_key(&format!("{p}_text"));
    let wall = protos.get(&format!("{p}_step")).is_some_and(|x| !x.is_empty());
    let main = program_main(&p, &calls, &protos, has_step, has_text);
    Ok(Rig {
        label: label.to_string(),
        prefix: p.clone(),
        folder,
        calls,
        skipped,
        has_step,
        has_text,
        wall,
        main,
        wrappers: vec![(format!("{p}_t.c"), hash_wrapper(&p, "wbh_hash"))],
    })
}

/// What the oracle did with a Program's log: at init, at each op, and the wall reading each step is told.
type Pass = (Expect, Vec<Expect>, Vec<i64>);

/// The passes made so far, shared by every flavor of every test (`oracle_memo`).
static PASSES: LazyLock<Memo<Pass>> = LazyLock::new(Memo::new);
static WPASSES: LazyLock<Memo<Vec<WExpect>>> = LazyLock::new(Memo::new);

/// The exports made so far: most flavors differ only in how the same C is compiled, and a font takes 18 s to export.
static RIGS: LazyLock<Memo<Result<Arc<Rig>, String>>> = LazyLock::new(Memo::new);
static WRIGS: LazyLock<Memo<Result<Arc<WRig>, String>>> = LazyLock::new(Memo::new);

/// The export of target `label` with these budgets, or why it is refused, made once for each program text.
fn shared_rig<R>(
    memo: &Memo<Result<Arc<R>, String>>,
    fix: &mut Fixture,
    label: &str,
    budgets: Budgets,
    make: impl FnOnce(&mut Fixture) -> Result<R, String>,
) -> Result<Arc<R>, String> {
    let key = pass_scope(fix, &format!("{label} {budgets:?}"), &[], (false, false));
    let made = memo.get(&key, || Some(make(fix).map(Arc::new)));
    Result::clone(&made.expect("a rig is made or refused"))
}

/// Everything an oracle's pass reads but its log: the text of every file of the checked program, which Program or
/// workbench is played, and what the script's call numbers mean. Not the emitted C, nor what the export does with
/// budgets: the oracle never sees them. A package's `data/` files are named by the fixture alone, as they do not
/// change while the tests run.
fn pass_scope(fix: &Fixture, program: &str, calls: &[CallSpec], clock: (bool, bool)) -> String {
    let said = format!("{program} {calls:?} {clock:?}");
    let mut parts: Vec<&[u8]> = vec![fix.name.as_bytes(), said.as_bytes()];
    for f in &fix.ck.files {
        parts.extend([f.path.as_bytes(), f.text.as_bytes()]);
    }
    digest(&parts)
}

/// The key of one log's pass.
fn pass_key(scope: &str, script: &[Sc], seed: u32) -> String {
    format!("{scope} {seed} {script:?}")
}

/// Plays `script` through the oracle (wb-run's `Run`); what each op did, and the wall reading each step is told.
fn oracle_pass(fix: &Fixture, rig: &Rig, script: &[Sc], seed: u32) -> Pass {
    let mut oracle = Oracle::new(fix, seed);
    if matches!(oracle.run.clock(), wb_run::Clock::Frame) {
        // a frame clock steps at 1/60 s headless, as the export's does
        oracle.period = Seconds::new(1, 60);
    }
    let init = oracle.seen(None);
    let first = Expect::Ran {
        hash: init.hash,
        text: init.text,
    };
    let mut want = Vec::new();
    let mut epochs = Vec::new();
    let mut prev_ms = 0i64;
    for op in script {
        match op {
            Sc::Call(k, args) => {
                let c = &rig.calls[*k];
                let op = match c.kind {
                    Kind::Value => Op::set(&c.func, &c.input, &c.fields, args.clone()),
                    Kind::Adjust => Op::adjust(&c.input, args),
                    _ => Op::give(&c.func, &c.input, &c.fields, args.clone()),
                };
                want.push(Expect::Call(oracle.input(&op).err().map(|e| e.code.to_string())));
            }
            Sc::Step => {
                let ms = oracle.next().floor_div(Seconds::MILLI);
                epochs.push(DAY1 + ms);
                if !rig.has_step || !(oracle.period.is_some() || oracle.run.next_instant().is_some()) {
                    want.push(Expect::Idle);
                    continue;
                }
                if rig.wall {
                    // the clock as it stood at the last instant, as `wb run --now` tells it
                    oracle
                        .run
                        .observe_wall(WallReading {
                            epoch_ms: DAY1 + prev_ms,
                            offset_minutes: 0,
                        })
                        .expect("clock");
                }
                prev_ms = ms;
                match oracle.step_res() {
                    Ok(seen) => want.push(Expect::Ran {
                        hash: seen.hash,
                        text: seen.text,
                    }),
                    Err(_) => {
                        want.push(Expect::Trap);
                        break;
                    }
                }
            }
        }
    }
    (first, want, epochs)
}

fn hex_of(text: &str) -> String {
    text.bytes().map(|b| format!("{b:02x}")).collect()
}

/// The script's text for the C run: the ops up to the oracle's trap, each step with the wall clock it is told.
fn script_text(rig: &Rig, script: &[Sc], n: usize, epochs: &[i64]) -> String {
    let mut text = String::new();
    let mut si = 0;
    for op in &script[..n] {
        match op {
            Sc::Call(k, args) => {
                text.push_str(&format!("G {k}"));
                for a in args {
                    text.push(' ');
                    text.push_str(&token(a));
                }
                text.push('\n');
            }
            Sc::Step => {
                text.push_str(&format!("S {}\n", epochs[si]));
                si += 1;
            }
        }
    }
    let _ = rig;
    text
}

/// The hash and, for a Program with `text`, the text lines a report prints.
fn read_state(
    next: &mut dyn FnMut(&mut Vec<String>, &str) -> Option<String>,
    bad: &mut Vec<String>,
    has_text: bool,
) -> (String, Option<String>) {
    let h = next(bad, "the hash").unwrap_or_default();
    let hash = h.strip_prefix("H ").unwrap_or(&h).to_string();
    let text = if has_text {
        let t = next(bad, "the text").unwrap_or_default();
        Some(t.strip_prefix("T ").unwrap_or(&t).to_string())
    } else {
        None
    };
    (hash, text)
}

/// Compares what the C run printed with what the oracle did; every disagreement is a line of the answer.
fn compare(rig: &Rig, script: &[Sc], first: &Expect, want: &[Expect], out: &str, stats: &mut Stats) -> Vec<String> {
    let mut bad = Vec::new();
    let mut lines = out.lines();
    let mut next = |bad: &mut Vec<String>, what: &str| -> Option<String> {
        let l = lines.next().map(str::to_string);
        if l.is_none() {
            bad.push(format!("the C run printed nothing for {what}"));
        }
        l
    };
    match next(&mut bad, "open") {
        Some(l) if l == "open 0" => {}
        Some(l) => {
            bad.push(format!("open: {l}"));
            return bad;
        }
        None => return bad,
    }
    let mut last_hash = String::new();
    // after the open
    if let Expect::Ran { hash, text } = first {
        let (h, t) = read_state(&mut next, &mut bad, rig.has_text);
        if h != *hash {
            bad.push(format!("init hash: C {h}, oracle {hash}"));
        }
        if t != text.as_deref().map(hex_of) {
            bad.push(format!("init text: C {t:?}, oracle {text:?}"));
        }
        last_hash = h;
    }
    for (i, w) in want.iter().enumerate() {
        match w {
            Expect::Call(verdict) => {
                stats.calls += 1;
                let Some(l) = next(&mut bad, "a give") else { break };
                let status: i32 = l.strip_prefix("give ").and_then(|s| s.parse().ok()).unwrap_or(-1);
                match (status, verdict) {
                    (0, None) => {}
                    (3, Some(c)) if c == "N012" || c == "N011" || c == "N008" => stats.refused += 1,
                    (s, v) => bad.push(format!(
                        "op {i} {:?}: C answered {s} to a call, the oracle {v:?}",
                        script[i]
                    )),
                }
            }
            Expect::Idle | Expect::Ran { .. } | Expect::Trap => {
                let Some(l) = next(&mut bad, "a step") else { break };
                let status: i32 = l.strip_prefix("step ").and_then(|s| s.parse().ok()).unwrap_or(-1);
                match w {
                    Expect::Idle => {
                        stats.idle += 1;
                        if status != 1 && !(status == 6 && !rig.has_step) {
                            bad.push(format!("op {i}: C answered {status} to a step, the oracle was idle"));
                            break;
                        }
                        if status == 1 {
                            let (h, _) = read_state(&mut next, &mut bad, rig.has_text);
                            if h != last_hash {
                                bad.push(format!("op {i}: an idle step changed the state"));
                            }
                        } else {
                            // no step hook: the C answers WB_BAD_CALL and prints the report after it
                            let _ = read_state(&mut next, &mut bad, rig.has_text);
                        }
                    }
                    Expect::Ran { hash, text } => {
                        stats.steps += 1;
                        if status != 0 {
                            bad.push(format!("op {i}: C answered {status} to a step, the oracle ran it"));
                            break;
                        }
                        let (h, t) = read_state(&mut next, &mut bad, rig.has_text);
                        if h != *hash {
                            bad.push(format!("op {i}: step {}: hash C {h}, oracle {hash}", stats.steps));
                        }
                        if t != text.as_deref().map(hex_of) {
                            bad.push(format!("op {i}: step {}: text C {t:?}, oracle {text:?}", stats.steps));
                        }
                        last_hash = h;
                    }
                    Expect::Trap => {
                        stats.traps += 1;
                        if status != 2 {
                            bad.push(format!("op {i}: the oracle trapped, C answered {status}"));
                        }
                        break;
                    }
                    Expect::Call(_) => unreachable!(),
                }
            }
        }
        if bad.len() > 3 {
            break;
        }
    }
    bad
}

/// Plays `logs` seeded logs of `rig` through `bin` and the oracle.
fn play(fix: &mut Fixture, rig: &Rig, bin: &Path, logs: u64, len: usize, skip_traps: bool) -> (Vec<String>, Stats) {
    fix.program = rig.prefix.clone();
    let base = seed_base();
    let mut bad = Vec::new();
    let mut stats = Stats::default();
    let fix = &*fix;
    let scope = pass_scope(fix, &rig.prefix, &rig.calls, (rig.has_step, rig.wall));
    let scripts: Vec<Vec<Sc>> = (0..logs).map(|k| log_of(&rig.calls, base + k, len)).collect();
    let seed_of = |k: usize| (k % 7) as u32;
    let keys: Vec<String> = scripts
        .iter()
        .enumerate()
        .map(|(k, s)| pass_key(&scope, s, seed_of(k)))
        .collect();
    PASSES.each(&keys, |i| {
        let (k, seed, script) = (i as u64, seed_of(i), &scripts[i]);
        let passed = PASSES.get(&keys[i], || {
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| oracle_pass(fix, rig, script, seed))).ok()
        });
        let Some(passed) = passed else {
            bad.push(format!(
                "{} log {k} (WB_SEED {}): the oracle's run failed on {script:?}",
                rig.label,
                base + k
            ));
            return;
        };
        let (first, want, epochs) = &*passed;
        if skip_traps && matches!(want.last(), Some(Expect::Trap)) {
            stats.skipped += 1;
            return;
        }
        let text = script_text(rig, script, want.len(), epochs);
        stats.logs += 1;
        match run_bin(bin, seed, &text) {
            Err(e) => bad.push(format!("{} log {k} (WB_SEED {}): {e}", rig.label, base + k)),
            Ok(out) => {
                for m in compare(rig, script, first, want, &out, &mut stats) {
                    bad.push(format!("{} log {k} (WB_SEED {}): {m}", rig.label, base + k));
                }
            }
        }
    });
    (bad, stats)
}

// ---- a composition: the workbench's own functions, its parts and its sliders ----

/// A composed workbench made ready.
struct WRig {
    label: String,
    parts: Vec<String>,
    folder: Folder,
    calls: Vec<CallSpec>,
    skipped: Vec<String>,
    main: String,
    wrappers: Vec<(String, String)>,
}

/// The generic main of a workbench: `G <k> <args>` calls the k-th call, `S` takes the next instant; a step prints
/// its status, the instant in whole milliseconds and, for each part, whether it stepped, whether a trap stopped it
/// and its state's hash.
fn workbench_main(w: &str, parts: &[String], calls: &[CallSpec], protos: &Protos) -> String {
    let mut cases = String::new();
    for (k, c) in calls.iter().enumerate() {
        let args: String = protos[&c.func].iter().map(|(t, _)| format!(", {}", conv(t))).collect();
        cases.push_str(&format!("      case {k}: s = {}(run{args}); break;\n", c.func));
    }
    let mut externs = String::new();
    let mut report = String::new();
    for n in parts {
        externs.push_str(&format!("int wbh_hash_{n}({n}_run *run, uint8_t out[32]);\n"));
        report.push_str(&format!(
            "  {{ uint8_t h[32]; int r = 1; if (!{w}_stopped_{n}(run)) r = wbh_hash_{n}({w}_part_{n}(run), h);\n    printf(\"Q {n} %d %d \", {w}_stepped_{n}(run), {w}_stopped_{n}(run)); if (r) printf(\"-\"); else hex(h, 32); printf(\"\\n\"); }}\n"
        ));
    }
    let up = w.to_ascii_uppercase();
    format!(
        r#"#include "{w}.h"
#include "wb_cli.h"
{MAIN_TOP}
{externs}
static void report({w}_run *run) {{
  printf("T %llu\n", (unsigned long long){w}_instant_ms(run));
{report}}}
int main(int argc, char **argv) {{
  unsigned seed = argc > 1 ? (unsigned)atoi(argv[1]) : 0u;
  size_t size = argc > 2 ? (size_t)atol(argv[2]) : (size_t){up}_MEMORY_MIN * 4 + ((size_t)1 << 22);
  unsigned char *buf = malloc(size + 16);
  wb_cli *cli = wb_cli_new(NULL, NULL);
  wb_options o; {w}_run *run = NULL; wb_status s; char line[16384];
  memset(&o, 0, sizeof o); o.seed = seed;
  s = {w}_open(buf + 3, size, wb_cli_host(cli), &o, &run);
  printf("open %d\n", s);
  if (s != WB_OK) {{ wb_cli_free(cli); free(buf); return 0; }}
  while (fgets(line, sizeof line, stdin)) {{
    cursor = line;
    switch (line[0]) {{
    case 'G': {{
      int k; strtok(cursor, " \n"); cursor = NULL; k = atoi(tok());
      switch (k) {{
{cases}      default: s = WB_BAD_CALL; break;
      }}
      printf("give %d\n", s);
      break;
    }}
    case 'S': s = {w}_step(run); printf("step %d\n", s); report(run); break;
    default: break;
    }}
  }}
  printf("close %d\n", {w}_close(run));
  wb_cli_free(cli);
  free(buf);
  return 0;
}}
"#
    )
}

fn wrig(fix: &mut Fixture, label: &str, name: &str, c: &Composed, budgets: Budgets) -> Result<WRig, String> {
    let folder = export_c(fix.ck, &mut fix.eval, Target::Workbench(c), budgets).map_err(|e| e.to_string())?;
    let text = |file: &str| -> String {
        String::from_utf8(
            folder
                .files
                .iter()
                .find(|(n, _)| n == file)
                .unwrap_or_else(|| panic!("no {file}"))
                .1
                .clone(),
        )
        .expect("utf-8")
    };
    let protos = protos(&text(&format!("{name}.h")));
    let parts: Vec<String> = c.parts.iter().map(|p| p.name.clone()).collect();
    let mut calls = Vec::new();
    let mut skipped = Vec::new();
    for part in &parts {
        let w = name.to_string();
        let pn = part.clone();
        let pn2 = part.clone();
        let (cs, sk) = calls_of(
            fix,
            part,
            &protos,
            &move |verb, port| format!("{w}_{verb}_{pn}_{port}"),
            &move |port| format!("{pn2}.{port}"),
        );
        calls.extend(cs);
        skipped.extend(sk);
        let declared = bench_export::header::header(fix.ck, &mut fix.eval, part).map_err(|e| e.to_string())?;
        for mut c in adjust_calls(fix.ck, &declared) {
            let tail = c
                .func
                .strip_prefix(&format!("{part}_adjust_"))
                .expect("an adjust of the part");
            c.func = format!("{name}_adjust_{part}_{tail}");
            c.input = format!("{part}.{}", c.input);
            assert!(
                protos.contains_key(&c.func),
                "{}: the workbench declares no such adjust",
                c.func
            );
            calls.push(c);
        }
    }
    // a slider no param wire feeds
    for p in &c.params {
        let func = format!("{name}_adjust_{}", p.name);
        if !protos.contains_key(&func) {
            skipped.push(format!("{func}: the header declares none (a param wire feeds it)"));
            continue;
        }
        let range = c
            .parts
            .iter()
            .filter_map(|part| wb_run::language_of(fix.ck, &fix.eval, &part.name))
            .flat_map(|l| l.params)
            .find(|q| q.name == p.name)
            .and_then(|q| q.range);
        let g = match (p.kind, range) {
            ("int", Some((lo, hi))) => Gen::Int {
                lo: lo as i64,
                hi: hi as i64,
                ranged: true,
            },
            (_, Some((lo, hi))) => Gen::Float {
                lo,
                hi,
                single: false,
                ranged: true,
            },
            ("int", None) => Gen::Int {
                lo: 0,
                hi: 100,
                ranged: false,
            },
            _ => Gen::Float {
                lo: 0.0,
                hi: 100.0,
                single: false,
                ranged: false,
            },
        };
        calls.push(CallSpec {
            func,
            input: p.name.clone(),
            kind: Kind::Slider,
            fields: Vec::new(),
            slots: vec![g],
        });
    }
    let main = workbench_main(name, &parts, &calls, &protos);
    let wrappers = parts
        .iter()
        .map(|p| (format!("{p}_t.c"), hash_wrapper(p, &format!("wbh_hash_{p}"))))
        .collect();
    Ok(WRig {
        label: label.to_string(),
        parts,
        folder,
        calls,
        skipped,
        main,
        wrappers,
    })
}

/// What the oracle did with one op of a workbench's log.
#[derive(Debug)]
enum WExpect {
    /// A call accepted or not; the part it names (a part a trap stopped answers the C run `WB_BAD_CALL`).
    Call {
        ok: bool,
        part: Option<String>,
        stopped: bool,
    },
    Idle,
    /// The instant, each part's hash if it stepped, and the parts stopped.
    Ran {
        ms: u64,
        parts: Vec<(String, Option<String>)>,
        stopped: Vec<String>,
    },
}

fn woracle_pass(fix: &Fixture, rig: &WRig, composed: &Composed, script: &[Sc], seed: u32) -> Vec<WExpect> {
    let mut run = WorkbenchRun::start(
        fix.ck,
        composed,
        RunOptions {
            seed,
            ..Default::default()
        },
    )
    .unwrap_or_else(|e| panic!("{}: the oracle does not start: {e:?}", rig.label));
    let mut last: Option<u64> = None;
    let mut want = Vec::new();
    for op in script {
        let stamp = Seconds::new(last.map_or(0, |l| l as i64 + 1), 1000).expect("stamp");
        match op {
            Sc::Call(k, args) => {
                let c = &rig.calls[*k];
                let v = json_of(&c.fields, args);
                let i = match c.kind {
                    Kind::Event => Input::event(stamp, &c.input, v),
                    Kind::Value => Input::value(stamp, &c.input, v),
                    Kind::Slider => Input::param(stamp, &c.input, v),
                    Kind::Adjust => {
                        let x = match &args[..] {
                            [Arg::B(false), _] => "null".to_string(),
                            [.., x] => json_arg(x),
                            [] => unreachable!("an adjust takes a value"),
                        };
                        Input::target(stamp, &c.input, wb_base::json::parse(&x).expect("json"))
                    }
                };
                let part = c.input.split_once('.').map(|(p, _)| p.to_string());
                let stopped = part.as_ref().is_some_and(|p| run.stopped().iter().any(|(n, _)| n == p));
                let ok = run.input(i).is_ok();
                want.push(WExpect::Call { ok, part, stopped });
            }
            Sc::Step => match run.step() {
                None => want.push(WExpect::Idle),
                Some(t) => {
                    let ms = (t.as_f64() * 1000.0).round() as u64;
                    last = Some(ms);
                    let stepped: Vec<(String, Option<String>)> = run
                        .hashes()
                        .last()
                        .filter(|h| h.t == t)
                        .map(|h| {
                            h.parts
                                .iter()
                                .map(|(p, x)| (p.clone(), x.map(|x| wb_run::hex(&x))))
                                .collect()
                        })
                        .unwrap_or_default();
                    let mut stopped: Vec<String> = run.stopped().into_iter().map(|(n, _)| n).collect();
                    stopped.sort();
                    want.push(WExpect::Ran {
                        ms,
                        parts: stepped,
                        stopped,
                    });
                }
            },
        }
    }
    want
}

fn wscript_text(script: &[Sc]) -> String {
    let mut text = String::new();
    for op in script {
        match op {
            Sc::Call(k, args) => {
                text.push_str(&format!("G {k}"));
                for a in args {
                    text.push(' ');
                    text.push_str(&token(a));
                }
                text.push('\n');
            }
            Sc::Step => text.push_str("S\n"),
        }
    }
    text
}

fn wcompare(rig: &WRig, script: &[Sc], want: &[WExpect], out: &str, stats: &mut Stats) -> Vec<String> {
    let mut bad = Vec::new();
    let mut lines = out.lines();
    if lines.next() != Some("open 0") {
        return vec![format!("open: {}", out.lines().next().unwrap_or(""))];
    }
    for (i, w) in want.iter().enumerate() {
        match w {
            WExpect::Call { ok, part, stopped } => {
                stats.calls += 1;
                let status: i32 = lines
                    .next()
                    .and_then(|l| l.strip_prefix("give "))
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(-1);
                match (status, *ok) {
                    (0, true) => {}
                    (3, false) => stats.refused += 1,
                    // a part a trap stopped takes no give in C (its run is over); the oracle's log takes it
                    (6, _) if *stopped && part.is_some() => {}
                    (s, o) => bad.push(format!(
                        "op {i} {:?}: C answered {s} to a call, the oracle ok={o}",
                        script[i]
                    )),
                }
            }
            WExpect::Idle | WExpect::Ran { .. } => {
                let status: i32 = lines
                    .next()
                    .and_then(|l| l.strip_prefix("step "))
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(-1);
                let ms: Option<u64> = lines
                    .next()
                    .and_then(|l| l.strip_prefix("T "))
                    .and_then(|s| s.parse().ok());
                let mut q: Vec<(String, bool, bool, String)> = Vec::new();
                for _ in &rig.parts {
                    let l = lines.next().unwrap_or_default();
                    let f: Vec<&str> = l.split(' ').collect();
                    if f.len() == 5 && f[0] == "Q" {
                        q.push((f[1].to_string(), f[2] == "1", f[3] == "1", f[4].to_string()));
                    }
                }
                match w {
                    WExpect::Idle => {
                        stats.idle += 1;
                        if status != 1 {
                            bad.push(format!("op {i}: C answered {status} to a step, the oracle was idle"));
                            break;
                        }
                    }
                    WExpect::Ran {
                        ms: want_ms,
                        parts,
                        stopped,
                    } => {
                        stats.steps += 1;
                        if status != 0 {
                            bad.push(format!("op {i}: C answered {status} to a step, the oracle ran it"));
                            break;
                        }
                        if ms != Some(*want_ms) {
                            bad.push(format!("op {i}: the instant: C {ms:?}, oracle {want_ms}"));
                        }
                        for (name, stepped, _, hash) in &q {
                            let o = parts.iter().find(|(p, _)| p == name);
                            if *stepped != o.is_some() {
                                bad.push(format!(
                                    "op {i} at {want_ms} ms: part `{name}` stepped in C: {stepped}, oracle: {}",
                                    o.is_some()
                                ));
                            } else if let Some((_, Some(h))) = o
                                && h != hash
                            {
                                bad.push(format!(
                                    "op {i} at {want_ms} ms: hash of `{name}`: C {hash}, oracle {h}"
                                ));
                            }
                        }
                        let mut sc: Vec<String> = q.iter().filter(|p| p.2).map(|p| p.0.clone()).collect();
                        sc.sort();
                        if sc != *stopped {
                            bad.push(format!("op {i}: parts stopped: C {sc:?}, oracle {stopped:?}"));
                        }
                        if !stopped.is_empty() {
                            stats.traps += 1;
                        }
                    }
                    WExpect::Call { .. } => unreachable!(),
                }
            }
        }
        if bad.len() > 3 {
            break;
        }
    }
    bad
}

fn wplay(
    fix: &mut Fixture,
    rig: &WRig,
    composed: &Composed,
    bin: &Path,
    logs: u64,
    len: usize,
) -> (Vec<String>, Stats) {
    let base = seed_base();
    let mut bad = Vec::new();
    let mut stats = Stats::default();
    let fix = &*fix;
    let scope = pass_scope(fix, &rig.label, &rig.calls, (true, false));
    let scripts: Vec<Vec<Sc>> = (0..logs)
        .map(|k| {
            let mut script = vec![Sc::Step];
            script.extend(log_of(&rig.calls, base + k, len));
            script
        })
        .collect();
    let seed_of = |k: usize| (k % 5) as u32;
    let keys: Vec<String> = scripts
        .iter()
        .enumerate()
        .map(|(k, s)| pass_key(&scope, s, seed_of(k)))
        .collect();
    WPASSES.each(&keys, |i| {
        let (k, seed, script) = (i as u64, seed_of(i), &scripts[i]);
        let passed = WPASSES.get(&keys[i], || {
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                woracle_pass(fix, rig, composed, script, seed)
            }))
            .ok()
        });
        let Some(want) = passed else {
            bad.push(format!(
                "{} log {k} (WB_SEED {}): the oracle's run failed",
                rig.label,
                base + k
            ));
            return;
        };
        stats.logs += 1;
        match run_bin(bin, seed, &wscript_text(script)) {
            Err(e) => bad.push(format!("{} log {k} (WB_SEED {}): {e}", rig.label, base + k)),
            Ok(out) => {
                for m in wcompare(rig, script, &want, &out, &mut stats) {
                    bad.push(format!("{} log {k} (WB_SEED {}): {m}", rig.label, base + k));
                }
            }
        }
    });
    (bad, stats)
}

// ---- the corpus, driven ----

/// The targets `export_c` refuses, each with a fragment of its reason. A target that should be in the list and is
/// not (it exports now), or one in the list that exports, or a reason that changed, fails the test: the list is the
/// harness's statement of what the export cannot do yet, and it is explicit so nothing is skipped silently.
/// `pub(crate)`: memory.rs's MEMORY_MIN sweep skips exactly these Programs and no others.
pub(crate) const REFUSED: &[(&str, &str)] = &[
    ("data-desk:roastery", "port `act` holds `Col?`"),
    ("page-layout:book", "port `metrics` holds `[f64 max 95]`, a list"),
    (
        "page-layout:typesetting",
        "part `font` has a `.frame` clock (a display part)",
    ),
    (
        "sequencer-studio:piano",
        "the port `hit` is one input for each declared name",
    ),
    ("sequencer-studio:voice", "the audio output `sound` has no C form yet"),
    ("sequencer-studio:studio", "part `bells` has a `.tick` clock of 1/120 s"),
    ("dmg:game", "the audio output `sound` has no C form yet"),
    ("fm-synth:epiano", "the audio output `audio` has no C form yet"),
    ("fm-synth:bass", "the audio output `audio` has no C form yet"),
    ("fm-synth:bell", "the audio output `audio` has no C form yet"),
    ("fm-synth:brass", "the audio output `audio` has no C form yet"),
    ("fm-synth:chain", "the audio output `audio` has no C form yet"),
    ("fm-synth:clav", "the audio output `audio` has no C form yet"),
    ("fm-synth:gong", "the audio output `audio` has no C form yet"),
    ("fm-synth:hat", "the audio output `audio` has no C form yet"),
    ("fm-synth:lead", "the audio output `audio` has no C form yet"),
    ("fm-synth:marimba", "the audio output `audio` has no C form yet"),
    ("fm-synth:organ", "the audio output `audio` has no C form yet"),
    ("fm-synth:pad", "the audio output `audio` has no C form yet"),
    ("fm-synth:sine", "the audio output `audio` has no C form yet"),
    (
        "workbench-page/survey:ground",
        "the port `probe` is one input for each declared name",
    ),
    (
        "workbench-page/survey:survey",
        "part `ground` has a `.tick` clock of 1/20 s",
    ),
    ("survey:ground", "the port `probe` is one input for each declared name"),
    ("survey:survey", "part `ground` has a `.tick` clock of 1/30 s"),
    (
        "virtual-camera:virtualCamera",
        "part `camera` has a `.frame` clock (a display part)",
    ),
];

#[derive(Default)]
struct Outcome {
    /// Labels of the targets that exported and were driven.
    exported: Vec<String>,
    /// (label, reason) of each target the export refused.
    refused: Vec<(String, String)>,
    /// Every disagreement and every build failure.
    bad: Vec<String>,
    stats: Stats,
    /// Per target: what was driven and what was not.
    notes: Vec<String>,
    /// What each exported target played, by label.
    per: Vec<(String, Stats)>,
    /// What each target did not drive: (label, function, why).
    undriven: Vec<(String, String)>,
}

/// How many threads build and play at once.
fn workers() -> usize {
    std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(2, 8)
}

/// How much of each target a run plays, by label: the number of logs and the ops in each. No logs builds the folder
/// and opens it and plays nothing.
type Plan = dyn Fn(&str) -> (u64, usize) + Sync;

/// Every log of every target: twenty logs of twenty-four ops.
fn everything(_: &str) -> (u64, usize) {
    (LOGS, OPS)
}

/// The logs a Kiw run plays on a target.
const LOGS: u64 = 20;
/// The ops of a log (calls and steps), before the step that ends it.
const OPS: usize = 24;

/// The targets whose oracle (the tree interpreter) is slow, with what the default suite plays of them: reaction-diffusion's
/// 65,536-cell dish takes the oracle 0.33 s a step (75 s for twenty logs), lens-bench's design 0.4 s a log, and the
/// cameras' stage (a 128 by 96 photograph computed in a hook) 0.35 s an op. All twenty logs of each run under the
/// prerelease ignore attribute.
fn quick(label: &str) -> (u64, usize) {
    match label {
        "reaction-diffusion:dish" => (2, 4),
        "lens-bench:design" => (5, OPS),
        "lens-bench:lensBench" => (6, 14),
        "virtual-camera:stage" | "designed-camera:stage" => (1, 6),
        // the designed camera exports now that its scene has no `.frame` clock, and its stage renders the
        // photograph on every change of the lens, so it is as slow as those (69.5 s at twenty logs, 2026-12-16)
        "designed-camera:designedCamera" => (2, 8),
        _ => (LOGS, OPS),
    }
}

/// Exports every target of the corpus that `only` names, builds each exported one with every flavor and plays what
/// `plan` says of it through the build and the oracle.
fn drive(flavors: &[Flavor], plan: &Plan, only: &(dyn Fn(&str) -> bool + Sync)) -> Outcome {
    let srcs = corpus_sources();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let out = Mutex::new(Outcome::default());
    std::thread::scope(|sc| {
        for _ in 0..workers() {
            sc.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::SeqCst);
                    let Some((label, mk)) = srcs.get(i) else { break };
                    let mut s = mk();
                    for t in targets(&mut s) {
                        let (name, composed) = match &t {
                            Tgt::Program(n) => (n.clone(), None),
                            Tgt::Workbench(n, c) => (n.clone(), Some(c)),
                        };
                        let tl = format!("{label}:{name}");
                        if !only(&tl) {
                            continue;
                        }
                        let (logs, len) = plan(&tl);
                        let mut local = Outcome::default();
                        for (fi, fl) in flavors.iter().enumerate() {
                            let t0 = std::time::Instant::now();
                            let made = match composed {
                                None => shared_rig(&RIGS, &mut s.fix, &tl, fl.budgets, |fix| {
                                    rig(fix, &tl, &name, fl.budgets)
                                })
                                .map(|r| {
                                    let b = build(&tl, &r.folder, &r.main, &r.wrappers, fl);
                                    (
                                        (
                                            r.calls.iter().map(|c| c.func.clone()).collect::<Vec<_>>(),
                                            r.skipped.clone(),
                                        ),
                                        b.map(|b| (b, Some(r), None)),
                                    )
                                }),
                                Some(c) => shared_rig(&WRIGS, &mut s.fix, &tl, fl.budgets, |fix| {
                                    wrig(fix, &tl, &name, c, fl.budgets)
                                })
                                .map(|r| {
                                    let b = build(&tl, &r.folder, &r.main, &r.wrappers, fl);
                                    (
                                        (
                                            r.calls.iter().map(|c| c.func.clone()).collect::<Vec<_>>(),
                                            r.skipped.clone(),
                                        ),
                                        b.map(|b| (b, None, Some(r))),
                                    )
                                }),
                            };
                            let (what, built) = match made {
                                Ok(x) => x,
                                Err(e) => {
                                    if fi == 0 {
                                        local.refused.push((tl.clone(), e));
                                    }
                                    break;
                                }
                            };
                            let (built, prog, wb) = match built {
                                Ok(x) => x,
                                Err(e) => {
                                    local.bad.push(e);
                                    continue;
                                }
                            };
                            if fi == 0 {
                                local.exported.push(tl.clone());
                                local.notes.push(format!(
                                    "{tl}: drives {}; not driven: {:?}",
                                    what.0.join(", "),
                                    what.1
                                ));
                                local.undriven.extend(what.1.iter().map(|u| (tl.clone(), u.clone())));
                            }
                            let built_in = t0.elapsed();
                            let (bad, st) = if logs == 0 {
                                (Vec::new(), Stats::default())
                            } else if let (Some(r), None) = (&prog, &wb) {
                                play(&mut s.fix, r, &built.bin, logs, len, fl.skip_traps())
                            } else {
                                let (r, c) = (wb.as_ref().expect("a workbench rig"), composed.expect("a composed"));
                                wplay(&mut s.fix, r, c, &built.bin, logs, len)
                            };
                            local.notes.push(format!(
                                "{tl} [{}]: exported and built in {built_in:?}, played {logs} logs in {:?}: {st:?}",
                                fl.name,
                                t0.elapsed() - built_in
                            ));
                            local.bad.extend(bad.into_iter().map(|b| format!("[{}] {b}", fl.name)));
                            if fi == 0 {
                                local.stats.add(&st);
                                local.per.push((tl.clone(), st));
                            }
                        }
                        let mut o = out.lock().expect("out");
                        o.per.extend(local.per);
                        o.undriven.extend(local.undriven);
                        o.exported.extend(local.exported);
                        o.refused.extend(local.refused);
                        o.bad.extend(local.bad);
                        o.stats.add(&local.stats);
                        o.notes.extend(local.notes);
                    }
                }
            });
        }
    });
    out.into_inner().expect("out")
}

/// The refusals are the explicit list: nothing refused is missing from `REFUSED` or has another reason, and (`whole`:
/// the whole corpus ran) nothing in `REFUSED` exports.
fn assert_refusals(o: &Outcome, whole: bool) {
    for (label, why) in &o.refused {
        match REFUSED.iter().find(|(l, _)| l == label) {
            None => panic!("`{label}` is refused and is not in REFUSED: {why}"),
            Some((_, frag)) => assert!(why.contains(frag), "`{label}`: the reason changed: {why}"),
        }
    }
    if whole {
        for (label, _) in REFUSED {
            assert!(
                o.refused.iter().any(|(l, _)| l == label),
                "`{label}` is in REFUSED and exports (or was not met)"
            );
        }
    }
}

fn clang_default() -> Vec<Flavor> {
    vec![flavor("clang-O0", &["clang"], &["-O0"], Budgets::Keep)]
}

fn clang_o1() -> Vec<Flavor> {
    vec![flavor("clang-O1", &["clang"], &["-O1"], Budgets::Keep)]
}

fn report(o: &Outcome) {
    let mut notes = o.notes.clone();
    notes.sort();
    for n in &notes {
        eprintln!("{n}");
    }
    for b in &o.bad {
        eprintln!("BAD {b}");
    }
    eprintln!("{:?}", o.stats);
}

fn has_clang() -> bool {
    compilers().iter().any(|c| c.0 == "clang")
}

/// The ports no log gives, by target: a file pick, a list or a record holding one has no plain C parameters (the host
/// tests and the picture tests give those). Explicit, so a port that stops being driven (or starts) is seen.
const NOT_DRIVEN: &[(&str, &str)] = &[
    ("chip8:machine", "machine_give_rom"),
    ("csv-explorer:csv", "csv_give_source"),
    ("data-haiku:sales", "sales_give_pick"),
    ("data-sonnet:sales", "sales_give_pick"),
    ("designed-camera:designedCamera", "designedCamera_give_stage_tap"),
    ("designed-camera:stage", "stage_give_tap"),
    ("langplay-sonnet:lisp", "lisp_give_input_pick"),
    ("lens-bench:lensBench", "lensBench_give_stage_tap"),
    ("lens-bench:stage", "stage_give_tap"),
    ("photo-filter:photo", "photo_give_source"),
    ("reaction-diffusion:dish", "dish_give_paints"),
    ("sequencer-studio:bells", "bells_give_fling"),
    ("sequencer-studio:drums", "drums_give_fling"),
    ("survey:log", "log_give_mark"),
    ("virtual-camera:stage", "stage_give_tap"),
    ("workbench-page/survey:log", "log_give_mark"),
];

/// The targets a step never runs in, so what the logs compare is the state `init` made and its `text`: they have no
/// `step`, or their one input is a file pick.
const INIT_ONLY: &[&str] = &["data-haiku:sales", "data-sonnet:sales", "fields-live:swirl"];

/// The targets that must be in the run: the non-game members the leaf names, the founding photo filter, the
/// compositions.
const MUST_EXPORT: &[&str] = &[
    "habit-tracker:habits",
    "epidemic:town",
    "csv-explorer:csv",
    "lens-bench:lensBench",
    "lens-bench:stage",
    "lens-bench:design",
    "designed-camera:designedCamera",
    "workbench-page/camera:camera",
    "photo-filter:photo",
    "pipeline:line",
    "playground:playground",
    "playground:lp",
    "chip8:machine",
    "reaction-diffusion:dish",
    "grotesk:regular",
];

/// Checks what a whole-corpus run must show beyond agreeing: the refusals are the list, every target the leaf names
/// exported, the ports not driven are the list, and what steps is more than init.
fn assert_whole(o: &Outcome) {
    assert!(o.bad.is_empty(), "disagreements:\n{}", o.bad.join("\n"));
    assert_refusals(o, true);
    for m in MUST_EXPORT {
        assert!(
            o.exported.iter().any(|e| e == m),
            "`{m}` is not exported: {:?}",
            o.exported
        );
    }
    let mut undriven: Vec<(String, String)> = o
        .undriven
        .iter()
        .filter(|(_, why)| why.contains("has no plain C form"))
        .map(|(l, why)| (l.clone(), why.split(':').next().unwrap_or("").to_string()))
        .collect();
    undriven.sort();
    let want: Vec<(String, String)> = NOT_DRIVEN.iter().map(|(l, f)| (l.to_string(), f.to_string())).collect();
    assert_eq!(undriven, want, "the ports no log gives");
    let mut init_only: Vec<&str> = o
        .per
        .iter()
        .filter(|(_, s)| s.steps == 0)
        .map(|(l, _)| l.as_str())
        .collect();
    init_only.sort();
    assert_eq!(init_only, INIT_ONLY, "the targets no step runs in");
}

/// Kiw, the default suite: every target of the corpus exports, builds under `-Wall -Wextra -Werror -std=c11` with
/// the folder's own `cc` line (clang, arm64) and agrees with `wb-run` on every instant of twenty seeded logs (the
/// two whose oracle is slow play fewer here and all twenty in the prerelease run); the targets the export refuses are
/// the explicit list.
#[test]
fn the_corpus_exports_builds_and_agrees_on_clang() {
    if !has_clang() {
        eprintln!("skipping: no clang");
        return;
    }
    let o = drive(&clang_default(), &quick, &|_| true);
    report(&o);
    assert_whole(&o);
    assert!(o.stats.steps > 1500 && o.stats.calls > 2500, "{:?}", o.stats);
}

/// A flavor's run over the whole corpus, every log of every target.
fn whole(fl: Flavor) {
    if !has_clang() {
        eprintln!("skipping: no clang");
        return;
    }
    let o = drive(&[fl], &everything, &|_| true);
    report(&o);
    assert_whole(&o);
}

/// Whether a clang `-arch x86_64` binary builds and runs here (Rosetta on an Apple silicon Mac).
fn rosetta() -> bool {
    let dir = scratch("rosetta");
    std::fs::write(dir.join("t.c"), "int main(void) { return 0; }\n").expect("write");
    let built = Command::new("clang")
        .args(["-arch", "x86_64", "-o", "t", "t.c"])
        .current_dir(&dir)
        .output()
        .is_ok_and(|o| o.status.success());
    built && Command::new(dir.join("t")).status().is_ok_and(|s| s.success())
}

fn x86() -> Flavor {
    flavor(
        "clang-x86_64-O1",
        &["clang", "-arch", "x86_64"],
        &["-O1"],
        Budgets::Keep,
    )
}

/// A sample of the corpus on x86-64 in the default suite: two non-game Programs, a Program with the wall clock, a
/// composition and the founding photo filter; the whole corpus is the prerelease test below.
#[test]
fn a_sample_of_the_corpus_agrees_on_x86_64_under_rosetta() {
    if !has_clang() || !rosetta() {
        eprintln!("skipping: no clang or no Rosetta to run an x86-64 binary");
        return;
    }
    let sample = [
        "habit-tracker:habits",
        "csv-explorer:csv",
        "lens-bench:stage",
        "workbench-page/camera:camera",
        "photo-filter:photo",
    ];
    let o = drive(&[x86()], &quick, &|l| sample.contains(&l));
    report(&o);
    assert!(o.bad.is_empty(), "disagreements:\n{}", o.bad.join("\n"));
    assert_eq!(o.exported.len(), sample.len(), "{:?}", o.exported);
}

#[test]
#[ignore = "prerelease"]
fn the_whole_corpus_agrees_on_clang_at_o1_in_every_log() {
    whole(flavor("clang-O1", &["clang"], &["-O1"], Budgets::Keep));
}

#[test]
#[ignore = "prerelease"]
fn the_whole_corpus_agrees_on_clang_at_o0() {
    whole(flavor("clang-O0", &["clang"], &["-O0"], Budgets::Keep));
}

#[test]
#[ignore = "prerelease"]
fn the_whole_corpus_agrees_under_bounds_checks() {
    whole(flavor(
        "clang-O1-bounds",
        &["clang"],
        &["-O1", "-DBOUNDS"],
        Budgets::Keep,
    ));
}

#[test]
#[ignore = "prerelease"]
fn the_whole_corpus_agrees_under_the_sanitizers() {
    whole(flavor("clang-asan-ubsan", &["clang"], &SANITIZE, Budgets::Keep));
}

/// A build that strips the budgets agrees wherever the oracle stays in its budget (a log the oracle traps in is left
/// out, and counted).
#[test]
#[ignore = "prerelease"]
fn the_whole_corpus_agrees_with_the_budgets_stripped() {
    whole(flavor("clang-O1-strip", &["clang"], &["-O1"], Budgets::Strip));
}

#[test]
#[ignore = "prerelease"]
fn the_whole_corpus_agrees_on_x86_64_under_rosetta() {
    if !rosetta() {
        eprintln!("skipping: no Rosetta to run an x86-64 binary");
        return;
    }
    whole(x86());
}

/// A real gcc, where one is installed (macOS's `gcc` is clang: `cc::compilers` tells them apart). This machine has
/// none, so the gate here is the release's Actions run.
#[test]
#[ignore = "prerelease"]
fn the_whole_corpus_agrees_on_gcc_where_it_is_installed() {
    if !compilers().iter().any(|c| c.0 == "gcc") {
        eprintln!("skipping: no real gcc on PATH (`gcc` here is {:?})", compilers());
        return;
    }
    let o = drive(
        &[flavor("gcc-O1", &["gcc"], &["-O1"], Budgets::Keep)],
        &everything,
        &|_| true,
    );
    report(&o);
    assert_refusals(&o, true);
    assert!(o.bad.is_empty(), "disagreements:\n{}", o.bad.join("\n"));
}

/// The compiler `WB_CC` names (a command with flags, as `wb run --engine c` reads it), if one is set.
#[test]
#[ignore = "prerelease"]
fn the_whole_corpus_agrees_on_the_compiler_wb_cc_names() {
    let Some(cc) = std::env::var("WB_CC").ok().filter(|s| !s.trim().is_empty()) else {
        eprintln!("skipping: WB_CC is not set");
        return;
    };
    let words: Vec<&str> = cc.split_whitespace().collect();
    let o = drive(
        &[flavor("WB_CC", &words, &["-O1"], Budgets::Keep)],
        &everything,
        &|_| true,
    );
    report(&o);
    assert_refusals(&o, true);
    assert!(o.bad.is_empty(), "disagreements:\n{}", o.bad.join("\n"));
}

// ---- the shared passes: a key that misses an input would compare a build with another program's answers ----

#[test]
fn a_pass_key_changes_with_everything_the_oracle_reads() {
    let scope = |src: &str, program: &str, calls: &[CallSpec], clock| {
        pass_scope(&Fixture::source("k", src), program, calls, clock)
    };
    let one = crate::fixtures::KINDS;
    let two = one.replace("st.n += 1", "st.n += 2");
    assert_ne!(one, two);
    let call = CallSpec {
        func: "a_give_x".into(),
        input: "x".into(),
        kind: Kind::Event,
        fields: vec!["value"],
        slots: vec![Gen::Bool],
    };
    let mut other = call.clone();
    other.input = "y".into();
    let calls = [call];
    let base = scope(one, "a", &calls, (true, false));
    assert_eq!(
        base,
        scope(one, "a", &calls, (true, false)),
        "the same program, built twice"
    );
    for (what, changed) in [
        ("the source", scope(&two, "a", &calls, (true, false))),
        ("the Program", scope(one, "b", &calls, (true, false))),
        ("a call", scope(one, "a", &[other], (true, false))),
        ("the wall clock", scope(one, "a", &calls, (true, true))),
    ] {
        assert_ne!(base, changed, "{what}");
    }
    let script = [Sc::Call(0, vec![Arg::F(0.1)]), Sc::Step];
    let key = pass_key(&base, &script, 1);
    assert_ne!(key, pass_key(&base, &script, 2), "the seed");
    assert_ne!(key, pass_key(&base, &script[..1], 1), "the length");
    let near = [Sc::Call(0, vec![Arg::F(0.1_f64.next_up())]), Sc::Step];
    assert_ne!(key, pass_key(&base, &near, 1), "the last bit of an argument");
}

// ---- the mutation: the harness fails when the emitted C is wrong ----

/// The Program whose step counts (`st.n += 1`) is mutated: `kinds`, which has no inputs, so every step is compared.
fn kinds_folder() -> (Source, Rig) {
    let mut s = from_fixture(Fixture::kinds());
    let r = rig(&mut s.fix, "kinds:b", "b", Budgets::Keep).expect("kinds exports");
    (s, r)
}

/// PYm: a changed constant in the emitted C (the `1` that `st.n += 1` adds) is a disagreement the harness reports at
/// the first step, and the unchanged text agrees (the control).
#[test]
fn a_changed_constant_in_the_emitted_c_makes_the_harness_fail() {
    if !has_clang() {
        eprintln!("skipping: no clang");
        return;
    }
    let (mut s, mut r) = kinds_folder();
    let fl = &clang_o1()[0];
    let good = build("kinds:b", &r.folder, &r.main, &r.wrappers, fl).expect("builds");
    let (bad, st) = play(&mut s.fix, &r, &good.bin, 6, 8, false);
    assert!(bad.is_empty() && st.steps > 20, "the control agrees: {bad:?} {st:?}");

    // the constant: `(i64)(i32)1u` after the step function's header is the 1 of `st.n += 1`
    let unit = r.folder.files.iter().position(|(n, _)| n == "b.c").expect("b.c");
    let text = String::from_utf8(r.folder.files[unit].1.clone()).expect("utf-8");
    let at = text.find("/* f4 step#2 */").expect("the step function");
    let site = at + text[at..].find("(i64)(i32)1u;").expect("the constant 1 of st.n += 1");
    let mut patched = text.clone();
    patched.replace_range(site..site + "(i64)(i32)1u;".len(), "(i64)(i32)2u;");
    assert_ne!(patched, text);
    r.folder.files[unit].1 = patched.into_bytes();
    let mutated = build("kinds:b-mutated", &r.folder, &r.main, &r.wrappers, fl).expect("the mutant builds");
    let (bad, st) = play(&mut s.fix, &r, &mutated.bin, 6, 8, false);
    assert!(!bad.is_empty(), "the mutant agrees: {st:?}");
    assert!(
        bad.iter().any(|b| b.contains("hash C") || b.contains("text C")),
        "the disagreement is a hash or a text: {bad:?}"
    );
    assert_eq!(st.logs, 6);
}

/// The same for a composition: a changed constant in a part's step (a `1` of the pipeline's counters) disagrees.
#[test]
fn a_changed_constant_in_a_composed_part_makes_the_harness_fail() {
    if !has_clang() {
        eprintln!("skipping: no clang");
        return;
    }
    let mut s = from_fixture(crate::compose::workbench(
        crate::compose::PIPELINE,
        &[("pipe", crate::compose::PIPE)],
    ));
    let Some(Tgt::Workbench(name, c)) = targets(&mut s).into_iter().find(|t| matches!(t, Tgt::Workbench(..))) else {
        panic!("no workbench");
    };
    let mut r = wrig(&mut s.fix, "pipeline:line", &name, &c, Budgets::Keep).expect("exports");
    let fl = &clang_o1()[0];
    let good = build("pipeline:line", &r.folder, &r.main, &r.wrappers, fl).expect("builds");
    let (bad, st) = wplay(&mut s.fix, &r, &c, &good.bin, 6, 14);
    assert!(bad.is_empty() && st.steps > 10, "the control agrees: {bad:?} {st:?}");
    // the part `a`'s file: its first integer constant of the entry function's body
    let unit = r.folder.files.iter().position(|(n, _)| n == "a.c").expect("a.c");
    let text = String::from_utf8(r.folder.files[unit].1.clone()).expect("utf-8");
    let patched = mutate_first_step_constant(&text);
    assert_ne!(patched, text, "a constant to change");
    r.folder.files[unit].1 = patched.into_bytes();
    let mutated = build("pipeline:line-mutated", &r.folder, &r.main, &r.wrappers, fl).expect("the mutant builds");
    let (bad, st) = wplay(&mut s.fix, &r, &c, &mutated.bin, 6, 14);
    assert!(!bad.is_empty(), "the mutant agrees: {st:?}");
}

/// Changes the first `+ 1` of an integer the Program's step adds (`= (l1 + l2)` where `l2 = (u64)(i64)(i32)1u`).
fn mutate_first_step_constant(text: &str) -> String {
    let needle = "(i64)(i32)1u;";
    let at = text.find(" step#").unwrap_or(0);
    match text[at..].find(needle) {
        Some(k) => {
            let site = at + k;
            let mut out = text.to_string();
            out.replace_range(site..site + needle.len(), "(i64)(i32)3u;");
            out
        }
        None => text.to_string(),
    }
}

// ---- dyh: no file-scope mutable object ----

/// Whether an assembly line opens or names a section a writable global lives in (`session.rs`'s rule: a `const` table
/// of pointers sits in the const data the loader fixes up, which nothing writes).
fn writable_section(l: &str) -> bool {
    if l.starts_with(".comm") || l.starts_with(".lcomm") || l.starts_with(".zerofill") || l.starts_with(".bss") {
        return true;
    }
    let Some(rest) = l.strip_prefix(".section") else {
        return l == ".data" || l.starts_with(".data ");
    };
    let sect = rest.split_whitespace().collect::<String>().to_ascii_lowercase();
    if sect.starts_with("__data,__const") || sect.starts_with(".data.rel.ro") {
        return false;
    }
    sect.starts_with("__data,")
        || sect.starts_with(".data")
        || sect.starts_with(".bss")
        || sect.starts_with(".tdata")
        || sect.starts_with(".tbss")
}

/// The file-scope objects of a C source that are not `const`: a line at the margin that declares an object (a type
/// then a name, an `=` or a `;`, no parenthesis: a function has one) and does not say `const`. `typedef`, `extern`,
/// preprocessor and aggregate-definition lines are not objects.
fn mutable_objects(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for l in text.lines() {
        let Some(first) = l.chars().next() else { continue };
        if !(first.is_ascii_alphabetic() || first == '_') || l.contains('(') {
            continue;
        }
        let word = l.split_whitespace().next().unwrap_or("");
        // an `enum { A = 1 }` has an `=` and holds no object; a `struct t {` has none and no `=` either
        if matches!(
            word,
            "typedef" | "extern" | "enum" | "return" | "else" | "case" | "goto"
        ) || (matches!(word, "struct" | "union") && !l.contains('='))
        {
            continue;
        }
        let declares = l.contains('=') || l.trim_end().ends_with(';');
        let aggregate = l.trim_end().ends_with('{') && !l.contains('=');
        if declares && !aggregate && !l.contains("const") {
            found.push(l.to_string());
        }
    }
    found
}

/// Exports every target of the corpus (no build): the folders, by label.
fn folders() -> Vec<(String, Folder)> {
    let srcs = corpus_sources();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let out = Mutex::new(Vec::new());
    std::thread::scope(|sc| {
        for _ in 0..workers() {
            sc.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::SeqCst);
                    let Some((label, mk)) = srcs.get(i) else { break };
                    let mut s = mk();
                    for t in targets(&mut s) {
                        let (name, r) = match &t {
                            Tgt::Program(n) => (
                                n.clone(),
                                export_c(s.fix.ck, &mut s.fix.eval, Target::Program(n), Budgets::Keep),
                            ),
                            Tgt::Workbench(n, c) => (
                                n.clone(),
                                export_c(s.fix.ck, &mut s.fix.eval, Target::Workbench(c), Budgets::Keep),
                            ),
                        };
                        if let Ok(f) = r {
                            out.lock().expect("out").push((format!("{label}:{name}"), f));
                        }
                    }
                }
            });
        }
    });
    let mut v = out.into_inner().expect("out");
    v.sort_by(|a, b| a.0.cmp(&b.0));
    v
}

/// The `.c` files of a folder that are the export's own (not the vendored codecs, whose license says what they are).
fn own_units(f: &Folder) -> Vec<(&str, &str)> {
    f.files
        .iter()
        .filter(|(n, _)| n.ends_with(".c") && !n.contains('/') && n != "platform_pictures_wuffs.c")
        .map(|(n, b)| (n.as_str(), std::str::from_utf8(b).expect("utf-8")))
        .collect()
}

/// dyh, by grep: in every unit of every folder the export writes (the generated unit of each Program and part, the
/// schedule of a workbench, the codec, the hash, the platform), every object at file scope is `const`.
#[test]
fn no_unit_of_any_export_folder_has_a_mutable_file_scope_object() {
    let all = folders();
    assert!(all.len() >= 25, "{} folders", all.len());
    let mut seen = std::collections::BTreeSet::new();
    let mut units = 0;
    for (label, f) in &all {
        for (name, text) in own_units(f) {
            if !seen.insert(digest(&[name.as_bytes(), text.as_bytes()])) {
                continue;
            }
            units += 1;
            let objects = mutable_objects(text);
            assert!(
                objects.is_empty(),
                "{label}: {name} has mutable file-scope objects: {objects:?}"
            );
        }
    }
    eprintln!("{} folders, {units} distinct units grepped", all.len());
    // the grep finds what it looks for
    assert_eq!(
        mutable_objects("static int counter = 0;\nstatic const int k = 1;\n"),
        ["static int counter = 0;"]
    );
    assert_eq!(
        mutable_objects("uint8_t buf[16];\nconst uint8_t t[2] = {1, 2};\nstatic void f(void);\n"),
        ["uint8_t buf[16];"]
    );
}

/// The one unit of an export folder with a writable section: `platform_pictures_stb.c` includes the vendored
/// `stb_image_write.h`, which has four `static int` settings (`stbi_write_png_compression_level`,
/// `stbi_write_tga_with_rle`, `stbi_write_force_png_filter`, `stbi__flip_vertically_on_write`) that nothing here
/// writes. The vendored file is never edited (README), and no macro reaches the settings: they are plain
/// `static int` under `STB_IMAGE_WRITE_STATIC`, not behind `STBIWDEF`, and a `#define` rename only renames the
/// writable static (leaf nwXHM3's probe). This is a finding, not a fix: reported with the harness.
const VENDORED_WRITABLE: &[&str] = &["platform_pictures_stb.c"];

/// dyh, in the assembly: no unit of any folder puts anything in a writable section (`.data`, `.bss`, a common
/// symbol, `__DATA,__data`): the compiler's own account of what the unit holds. A `-O0` compile of each distinct
/// unit; the vendored codecs are compiled without warnings and scanned too.
#[test]
fn no_unit_of_any_export_folder_has_a_writable_section() {
    if !has_clang() {
        eprintln!("skipping: no clang");
        return;
    }
    // the control: a unit with a mutable global shows one
    let dir = scratch("globals-control");
    std::fs::write(
        dir.join("g.c"),
        "static int counter = 1;\nint bump(void) { return ++counter; }\n",
    )
    .expect("write");
    let s = Command::new("clang")
        .args(["-O0", "-S", "g.c", "-o", "g.s"])
        .current_dir(&dir)
        .status()
        .expect("clang");
    assert!(s.success());
    let asm = std::fs::read_to_string(dir.join("g.s")).expect("asm");
    assert!(
        asm.lines().any(|l| writable_section(l.trim())),
        "the scan sees a mutable global"
    );
    let all = folders();
    let work: Mutex<Vec<(String, PathBuf, String)>> = Mutex::new(Vec::new());
    let mut seen = std::collections::BTreeSet::new();
    for (label, f) in &all {
        let dir = scratch(&format!("globals-{}", label.replace(['/', ':'], "-")));
        for (name, bytes) in &f.files {
            let to = dir.join(name);
            std::fs::create_dir_all(to.parent().expect("a folder")).expect("mkdir");
            std::fs::write(&to, bytes).expect("write");
        }
        for (name, bytes) in &f.files {
            if name.ends_with(".c") && !name.contains('/') && seen.insert(digest(&[name.as_bytes(), bytes])) {
                work.lock().expect("w").push((label.clone(), dir.clone(), name.clone()));
            }
        }
    }
    let work = work.into_inner().expect("w");
    let next = std::sync::atomic::AtomicUsize::new(0);
    let failures = Mutex::new(Vec::new());
    std::thread::scope(|sc| {
        for _ in 0..workers() {
            sc.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::SeqCst);
                    let Some((label, dir, name)) = work.get(i) else { break };
                    let asm = dir.join(format!("{name}.s"));
                    let mut args: Vec<std::ffi::OsString> = ["-std=c11", "-O0", "-S", "-w", "-ffp-contract=off", "-I"]
                        .map(Into::into)
                        .to_vec();
                    args.extend([dir.into(), dir.join(name).into()]);
                    let cache = crate::cc_cache::dir();
                    let out = crate::cc_cache::compile(&["clang".to_string()], &args, &[], None, &asm, &cache)
                        .expect("clang");
                    if !out.status.success() {
                        failures.lock().expect("f").push(format!(
                            "{label}: {name} does not compile: {}",
                            String::from_utf8_lossy(&out.stderr)
                        ));
                        continue;
                    }
                    for line in std::fs::read_to_string(&asm).expect("asm").lines() {
                        if writable_section(line.trim()) && !VENDORED_WRITABLE.contains(&name.as_str()) {
                            failures
                                .lock()
                                .expect("f")
                                .push(format!("{label}: {name}: {}", line.trim()));
                        }
                    }
                }
            });
        }
    });
    let failures = failures.into_inner().expect("f");
    assert!(failures.is_empty(), "{failures:#?}");
    assert!(work.len() >= 20, "{} units scanned", work.len());
}

// ---- the probes of the defects the harness found (all fixed; the names hold) ----

/// A workbench with no wires builds warning-free under `-Wall -Wextra -Werror` as printed: the schedule leaves
/// the delivery machinery out when there is nothing to deliver (fixed by leaf nwXHM3; the red probe it replaces
/// held the defect, and `playground` is the corpus's wire-less workbench).
#[test]
fn a_workbench_with_no_wire_builds_warning_free() {
    let mut fl = flavor("clang-O1-strict", &["clang"], &["-O1"], Budgets::Keep);
    fl.known = false;
    let o = drive(&[fl], &|_| (0, 0), &|l| l == "playground:playground");
    assert!(o.bad.is_empty(), "{}", o.bad.join("\n"));
}

/// The folder of a Program that encodes pictures builds warning-free under `-Wall -Wextra -Werror` as printed:
/// the stb glue scopes the vendored header's unused-function warning to the include (fixed by leaf nwXHM3; the
/// red probe it replaces held the defect).
#[test]
fn a_picture_folder_builds_warning_free_as_printed() {
    let mut fl = flavor("clang-O1-strict", &["clang"], &["-O1"], Budgets::Keep);
    fl.known = false;
    let o = drive(&[fl], &|_| (0, 0), &|l| l == "photo-filter:photo");
    assert!(o.bad.is_empty(), "{}", o.bad.join("\n"));
}
