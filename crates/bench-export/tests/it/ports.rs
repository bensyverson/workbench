//! The typed ports of the C run (`src/session/ports.rs`, the port half of `c/session.c`): gives, sets and
//! event outputs of generated C held to `wb-run`'s own run as the oracle. A script is a list of gives, sets
//! and steps; the C run takes it as text on stdin, the oracle as `Input`s stamped at the instant the next
//! step makes (a give has no stamp in C: it is stamped by the step that takes it), and after every step
//! both give the same state hash, text and event-output records.

use crate::cc::{compilers, scratch};
use crate::fixtures::Fixture;
use crate::oracle_memo::split;
use bench_c::Budgets;
use bench_check::{Checked, TyId, TyKind};
use bench_export::header::WB_H;
use bench_export::session::{Session, session};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use wb_run::{Input, PortKind, Run, RunOptions, Seconds};

/// A demand-clock Program with every kind of port the slice has: an event input of a record with a range,
/// an enum, an integer and text; a value input with a range and a default; a union event input with a
/// case's own limit; a `last` input; and an event output.
pub const SLICE: &str = r#"
enum Kind { a, b, c }
record Tap {
  x: f64 in 0.0...1.0,
  kind: Kind = Kind.a,
  n: int = 0,
  note: String = "",
}
record Ping { at: f64, total: int, seen: int, ok: bool }
union Cmd { go(x: f64, label: String), stop, bump(by: int) }
record State {
  taps: int = 0,
  last: f64 = 0.0,
  lens: f64 = 1.0,
  log: String = "",
  sum: int = 0,
  stops: int = 0,
  hist: [f64] = [],
  kinds: int = 0,
}
pub builder Slice { gain: f64 = 2.0 }
pub language Slice {
  fn clock(p: Slice) -> Clock { return .demand }
  fn init(p: Slice) -> State { return State() }
  fn step(st: inout State, p: Slice, t: Time, tap: [Tap max 2], lens: f64 in 0.5...4.0 = 1.0, cmd: [Cmd max 3, go max 1], look: [Tap last 2], pings: inout [Ping max 8]) {
    st.lens = lens
    for e in tap {
      st.taps += 1
      st.last = e.x
      st.log = "{st.log}{e.note}"
      st.sum += e.n
      if e.kind == Kind.c { st.kinds += 1 }
      pings.push(Ping(at: e.x * p.gain, total: st.taps, seen: 1, ok: e.kind != Kind.b))
    }
    for c in cmd {
      match c {
        .go(x, label) => {
          st.last = x
          st.log = label
        }
        .stop => {
          st.stops += 1
        }
        .bump(by) => {
          st.sum += by
        }
      }
    }
    for l in look {
      st.hist.push(l.x + t.dt)
    }
  }
  fn text(st: State, p: Slice) -> String {
    return "taps {st.taps} sum {st.sum} stops {st.stops} lens {st.lens:.3} last {st.last:.4} log {st.log} hist {st.hist.count}"
  }
}
pub let slice = Slice()
"#;

/// One argument of a give or set, as the C driver reads it and as the oracle's JSON writes it.
#[derive(Clone, Debug)]
pub enum Arg {
    F(f64),
    I(i64),
    B(bool),
    S(String),
    /// An enum member by index, and its name.
    E(u32, &'static str),
    /// Text that is not UTF-8, given to the C run only.
    Raw(Vec<u8>),
}

impl Arg {
    fn token(&self) -> String {
        match self {
            Arg::F(x) => format!("{x:?}"),
            Arg::I(i) => i.to_string(),
            Arg::B(b) => u8::from(*b).to_string(),
            Arg::S(s) => {
                if s.is_empty() {
                    "-".to_string()
                } else {
                    s.bytes().map(|b| format!("{b:02x}")).collect()
                }
            }
            Arg::E(i, _) => i.to_string(),
            Arg::Raw(b) => b.iter().map(|b| format!("{b:02x}")).collect(),
        }
    }
    fn json(&self) -> String {
        match self {
            Arg::F(x) => format!("{x:?}"),
            Arg::I(i) => i.to_string(),
            Arg::B(b) => b.to_string(),
            Arg::S(s) => format!("{s:?}"),
            Arg::E(_, n) => format!("{n:?}"),
            Arg::Raw(_) => panic!("no JSON for text that is not UTF-8"),
        }
    }
}

/// One scripted call.
#[derive(Clone, Debug)]
pub enum Op {
    /// An event input: the function (`give_tap`, `give_cmd_go`), the oracle's input name (the port, or a
    /// union port's case) and the record's field names beside the arguments.
    Give {
        func: String,
        name: String,
        fields: Vec<&'static str>,
        args: Vec<Arg>,
    },
    /// A value input.
    Set {
        func: String,
        name: String,
        fields: Vec<&'static str>,
        args: Vec<Arg>,
    },
    /// A call the oracle cannot be given (a value C can hold and JSON cannot: a NaN, a member past the
    /// enum, text that is not UTF-8): the C run alone answers with `status`, and nothing changes.
    Raw {
        func: String,
        args: Vec<Arg>,
        status: u32,
    },
    /// A person's adjust: the place's address and its value (`None`: an optional's auto).
    Adjust {
        address: String,
        value: Option<Arg>,
    },
    Step,
}

impl Op {
    pub fn give(func: &str, name: &str, fields: &[&'static str], args: Vec<Arg>) -> Op {
        Op::Give {
            func: func.into(),
            name: name.into(),
            fields: fields.to_vec(),
            args,
        }
    }
    /// An adjust of the place at `address`; an optional target's arguments are `has` and the value.
    pub fn adjust(address: &str, args: &[Arg]) -> Op {
        Op::Adjust {
            address: address.to_string(),
            value: match args {
                [Arg::B(false), _] => None,
                [.., x] => Some(x.clone()),
                [] => None,
            },
        }
    }

    pub fn set(func: &str, name: &str, fields: &[&'static str], args: Vec<Arg>) -> Op {
        Op::Set {
            func: func.into(),
            name: name.into(),
            fields: fields.to_vec(),
            args,
        }
    }
}

/// The JSON of a port's record from its fields and arguments (a one-argument `value` port with no field
/// names is the bare value).
fn json_of(fields: &[&str], args: &[Arg]) -> wb_base::Value {
    let text = if fields.is_empty() {
        match args {
            [] => "null".to_string(),
            [one] => one.json(),
            _ => panic!("fields missing"),
        }
    } else {
        let parts: Vec<String> = fields
            .iter()
            .zip(args)
            .map(|(f, a)| format!("{f:?}: {}", a.json()))
            .collect();
        format!("{{{}}}", parts.join(", "))
    };
    wb_base::json::parse(&text).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

/// What the program built, with its C files in a scratch folder.
pub struct Built {
    pub dir: PathBuf,
    pub prefix: String,
    pub s: Session,
}

pub fn build(fix: &mut Fixture) -> Built {
    let s = session(fix.ck, &mut fix.eval, &fix.program, Budgets::Keep).unwrap_or_else(|e| panic!("{}: {e}", fix.name));
    let dir = scratch(&format!("ports-{}", fix.name));
    let put = |name: &str, text: &str| std::fs::write(dir.join(name), text).expect("write");
    put("wb.h", WB_H);
    put(&format!("{}.h", s.header.prefix), &s.header.text);
    put(&format!("{}.c", s.header.prefix), &s.c);
    put("bench_math.h", bench_c::MATH_H);
    put("bench_math.c", bench_c::MATH_C);
    Built {
        dir,
        prefix: s.header.prefix.clone(),
        s,
    }
}

fn strip_range(ck: &Checked, mut ty: TyId) -> TyId {
    while let TyKind::Range { base, .. } = ck.types.kind(ty) {
        ty = *base;
    }
    ty
}

/// The `printf` of one field of an event output's record, by its checked type.
fn out_fmt(ck: &Checked, ty: TyId) -> (&'static str, &'static str) {
    let shown = ck.types.show(strip_range(ck, ty));
    if shown.contains("f64") || shown.contains("f32") || shown.contains("point") {
        ("%.17g", "(double)")
    } else {
        ("%lld", "(long long)")
    }
}

/// The C driver: reads `G <k> <tokens>`, `S` and `R` from stdin; a give or set prints its status, a step
/// its status; every step and `R` print the report (hash, live blocks, text, event outputs).
fn driver(b: &Built, fix: &Fixture, inputs: &[String]) -> String {
    let p = &b.prefix;
    let lang = wb_run::language_of(fix.ck, &fix.eval, &fix.program).expect("language");
    let protos = &b.s.header.protos;
    let has = |f: &str| protos.iter().any(|x| x.name == format!("{p}_{f}"));
    let mut cases = String::new();
    for (k, func) in inputs.iter().enumerate() {
        let name = format!("{p}_{func}");
        let proto = protos
            .iter()
            .find(|x| x.name == name)
            .unwrap_or_else(|| panic!("no {name} in {:?}", protos.iter().map(|x| &x.name).collect::<Vec<_>>()));
        let mut args = String::new();
        for a in &proto.params[1..] {
            let conv = match a.ty.as_str() {
                "double" | "float" => "(".to_string() + &a.ty + ")strtod(tok(), NULL)",
                "bool" => "(bool)atoi(tok())".to_string(),
                "const char *" => "text_arg()".to_string(),
                t if t.starts_with("int") || t.starts_with("uint") => format!("({t})strtoll(tok(), NULL, 10)"),
                // a point is its numbers in one argument: a `vec2` reads two of them, a `vec3` three
                t if t.ends_with("vec2") => {
                    format!("(({t}){{strtod(tok(), NULL), strtod(tok(), NULL)}})")
                }
                t if t.ends_with("vec3") => {
                    format!("(({t}){{strtod(tok(), NULL), strtod(tok(), NULL), strtod(tok(), NULL)}})")
                }
                t => format!("({t})atoi(tok())"),
            };
            args.push_str(&format!(", {conv}"));
        }
        cases.push_str(&format!("      case {k}: s = {name}(run{args}); break;\n"));
    }
    let mut outs = String::new();
    for port in &lang.ports {
        if !matches!(port.kind, PortKind::EventOut { .. }) {
            continue;
        }
        let item = port.item;
        let TyKind::Record(d) = fix.ck.types.kind(item) else {
            continue;
        };
        let bench_check::DeclInfo::Record { fields } = fix.ck.decl(*d).expect("record") else {
            continue;
        };
        let mut fmts = String::new();
        let mut vals = String::new();
        for f in fields {
            let (fm, cast) = out_fmt(fix.ck, f.ty);
            fmts.push_str(&format!(" {fm}"));
            vals.push_str(&format!(", {cast}r.{}", f.name));
        }
        outs.push_str(&format!(
            "  {{ uint32_t n = {p}_{port}_count(run), i; printf(\"O {port} %u\\n\", n); for (i = 0; i < n; i++) {{ {p}_{ty} r = {p}_{port}_at(run, i); printf(\"r{fmts}\\n\"{vals}); }} }}\n",
            port = port.name,
            ty = fix.ck.decl_name(*d).unwrap_or("")
        ));
    }
    let text = if has("text") {
        format!(
            "  {{ wb_text t; wb_status s = {p}_text(run, &t); if (s != WB_OK) printf(\"text %d\\n\", s); else {{ printf(\"T \"); hex((const uint8_t *)t.utf8, t.len); printf(\"\\n\"); }} }}\n"
        )
    } else {
        String::new()
    };
    // argv[3] is where in the buffer the run starts (3 by default: a review probe opens at another offset)
    format!(
        r#"
#define WB_TEST_HOOKS 1
#include "{p}.c"
#include <stdio.h>
#include <stdlib.h>
#include "hash.h"
{desc}
static void hex(const uint8_t *b, size_t n) {{ size_t i; for (i = 0; i < n; i++) printf("%02x", b[i]); }}
static char *cursor;
static const char *tok(void) {{ char *t = strtok(cursor, " \n"); cursor = NULL; return t ? t : "0"; }}
static char textbuf[16][4096];
static int textn;
static __attribute__((unused)) const char *text_arg(void) {{
  const char *t = tok();
  char *out = textbuf[textn++ % 16];
  size_t n = 0;
  if (t[0] == '-' && t[1] == 0) {{ out[0] = 0; return out; }}
  for (; t[0] && t[1]; t += 2) {{ char h[3] = {{t[0], t[1], 0}}; out[n++] = (char)strtol(h, NULL, 16); }}
  out[n] = 0;
  return out;
}}
static void report({p}_run *run) {{
  uint8_t out[32]; bh_frame frames[256];
  int r = bh_state_hash(&st_desc, run->bs.x.mem, run->bs.x.mem_len, bs_{p}_prog.state_home, frames, 256, out);
  printf("H "); if (r) printf("E%d", r); else hex(out, 32);
  printf(" L %u\n", {p}_test_live(run));
{text}{outs}}}
int main(int argc, char **argv) {{
  unsigned seed = argc > 1 ? (unsigned)atoi(argv[1]) : 0u;
  size_t size = argc > 2 ? (size_t)atol(argv[2]) : (size_t)1 << 22;
  size_t off = argc > 3 ? (size_t)atol(argv[3]) : 3u;
  unsigned char *buf = malloc(size + 16);
  wb_options o; {p}_run *run = NULL; wb_status s; char line[8192];
  memset(&o, 0, sizeof o); o.seed = seed;
  s = {p}_open(buf + off, size, NULL, &o, &run);
  printf("open %d\n", s);
  if (s != WB_OK) {{ if (run) {p}_close(run); free(buf); return 0; }}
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
    case 'S': s = {p}_step(run); printf("step %d\n", s); report(run); break;
    case 'R': report(run); break;
    default: break;
    }}
  }}
  {{ wb_trap t = {p}_trap(run); if (t.kind != WB_TRAP_NONE) printf("trap %s\n", t.name); }}
  printf("close %d\n", {p}_close(run));
  printf("L %u\n", {p}_test_live(run));
  free(buf);
  return 0;
}}
"#,
        desc = state_desc(b, fix),
    )
}

fn state_desc(_b: &Built, fix: &Fixture) -> String {
    let lang = wb_run::language_of(fix.ck, &fix.eval, &fix.program).expect("language");
    let (sess, ir) = fix.open();
    let (_, ty, _) = sess.memory();
    bench_export::desc::describe(fix.ck, lang.state_ty.expect("state"), &ir.types, ty)
        .expect("descriptor")
        .to_c("st")
}

pub fn compile_driver(b: &Built, main: &str, exe: &str, flags: &[&str]) -> PathBuf {
    let src = b.dir.join("main.c");
    std::fs::write(&src, main).expect("write main");
    let hash = crate::cc::c_dir().join("hash.c");
    let math = b.dir.join("bench_math.c");
    let dir = b.dir.to_str().expect("utf-8").to_string();
    let mut f: Vec<&str> = vec!["-I", &dir];
    f.extend(flags);
    f.push("-lm");
    let mut srcs: Vec<&Path> = vec![&src, &hash];
    if !b.s.math.is_empty() {
        srcs.push(&math);
    }
    // The build is shared: a key over everything the compile reads (the driver, the generated unit and
    // header, the math library and the hash, the flags, the compiler) answers a prior build's binary,
    // so a Program several tests rig at one flavor compiles once.
    let mut texts = vec![
        main.to_string(),
        b.s.c.clone(),
        b.s.header.text.clone(),
        WB_H.to_string(),
    ];
    texts.push(std::fs::read_to_string(&hash).expect("hash.c reads"));
    if !b.s.math.is_empty() {
        texts.push(bench_c::MATH_C.to_string());
        texts.push(bench_c::MATH_H.to_string());
    }
    let refs: Vec<&str> = texts.iter().map(|s| s.as_str()).collect();
    let key = crate::cc::build_key(exe, flags, &refs);
    crate::cc::compile_shared(&key, exe, &srcs, &f).unwrap_or_else(|e| panic!("{}: does not compile:\n{e}", b.prefix))
}

/// Runs the driver on a script's text; its whole output.
/// [`run_driver_res`] without the assertions: a review probe reads a failing driver as a finding.
fn run_driver_res(bin: &Path, seed: u32, size: usize, off: usize, script: &str) -> Result<String, String> {
    let mut child = Command::new(bin)
        .args([seed.to_string(), size.to_string(), off.to_string()])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("spawns: {e}"))?;
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(script.as_bytes())
        .map_err(|e| format!("writes: {e}"))?;
    let out = child.wait_with_output().map_err(|e| format!("runs: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "the driver ended {:?}: {}\n{}",
            out.status,
            String::from_utf8_lossy(&out.stderr),
            String::from_utf8_lossy(&out.stdout)
        ));
    }
    String::from_utf8(out.stdout).map_err(|e| format!("the output is not utf-8: {e}"))
}

/// What one step shows: the hash, live blocks (C only), the text and each event output's records as numbers.
#[derive(Debug, Clone, PartialEq)]
pub struct Seen {
    pub hash: String,
    pub text: Option<String>,
    pub outs: Vec<(String, Vec<Vec<f64>>)>,
}

/// The driver's lines: per op, `give <s>` / `step <s>` and the reports after steps.
#[derive(Debug)]
pub struct Played {
    /// The status of each give, set and step, in order.
    pub statuses: Vec<(char, u32)>,
    /// The report after the open, then after each step.
    pub seen: Vec<Seen>,
    pub live: Vec<u32>,
    pub close_live: u32,
    pub tail: String,
}

pub fn parse(out: &str) -> Played {
    let mut p = Played {
        statuses: Vec::new(),
        seen: Vec::new(),
        live: Vec::new(),
        close_live: 0,
        tail: String::new(),
    };
    let mut cur: Option<Seen> = None;
    let mut cur_out: Option<(String, Vec<Vec<f64>>)> = None;
    let flush = |p: &mut Played, cur: &mut Option<Seen>, co: &mut Option<(String, Vec<Vec<f64>>)>| {
        if let Some(mut s) = cur.take() {
            if let Some(o) = co.take() {
                s.outs.push(o);
            }
            p.seen.push(s);
        }
    };
    for l in out.lines() {
        if let Some(rest) = l.strip_prefix("give ") {
            p.statuses.push(('g', rest.parse().expect("status")));
        } else if let Some(rest) = l.strip_prefix("step ") {
            flush(&mut p, &mut cur, &mut cur_out);
            p.statuses.push(('s', rest.parse().expect("status")));
        } else if let Some(rest) = l.strip_prefix("H ") {
            flush(&mut p, &mut cur, &mut cur_out);
            let (h, live) = rest.split_once(" L ").expect("H line");
            p.live.push(live.parse().expect("live"));
            cur = Some(Seen {
                hash: h.to_string(),
                text: None,
                outs: Vec::new(),
            });
        } else if let Some(h) = l.strip_prefix("T ") {
            let bytes: Vec<u8> = (0..h.len() / 2)
                .map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).expect("hex"))
                .collect();
            cur.as_mut().expect("report").text = Some(String::from_utf8(bytes).expect("utf-8"));
        } else if let Some(rest) = l.strip_prefix("O ") {
            let s = cur.as_mut().expect("report");
            if let Some(o) = cur_out.take() {
                s.outs.push(o);
            }
            let (name, _n) = rest.split_once(' ').expect("O line");
            cur_out = Some((name.to_string(), Vec::new()));
        } else if let Some(rest) = l.strip_prefix("r ").or_else(|| (l == "r").then_some("")) {
            let v: Vec<f64> = rest.split_whitespace().map(|t| t.parse().expect("number")).collect();
            cur_out.as_mut().expect("O line").1.push(v);
        } else if let Some(rest) = l.strip_prefix("L ") {
            p.close_live = rest.parse().expect("live");
        } else {
            p.tail.push_str(l);
            p.tail.push('\n');
        }
    }
    flush(&mut p, &mut cur, &mut cur_out);
    p
}

fn num(v: &bench_rt::Val) -> Vec<f64> {
    use bench_rt::Val;
    match v {
        Val::F64(x) => vec![*x],
        Val::Int(i) => vec![*i as f64],
        Val::Bool(b) => vec![f64::from(u8::from(*b))],
        Val::Enum(_, i) => vec![*i as f64],
        Val::Record(r) => r.fields.iter().flat_map(num).collect(),
        other => panic!("not a number in an output: {other:?}"),
    }
}

/// The oracle: `wb-run`'s run of the same Program, driven with the C run's own timing.
pub struct Oracle {
    pub run: Run<'static>,
    /// Steps taken so far; the next instant is made from it.
    pub steps: i64,
    pub period: Option<Seconds>,
    pub ports: Vec<(String, bool)>,
    pub has_text: bool,
    /// What the C run's demand test must say: gives since the last step, the value inputs now and as the
    /// last step read them, and whether records waited past a limit (the oracle's carry).
    gives: u32,
    cur: std::collections::BTreeMap<String, String>,
    read: std::collections::BTreeMap<String, String>,
    carry: bool,
}

impl Oracle {
    pub fn new(fix: &Fixture, seed: u32) -> Oracle {
        let run = Run::start(
            fix.ck,
            &fix.program,
            RunOptions {
                seed,
                ..Default::default()
            },
        )
        .unwrap_or_else(|e| panic!("{}: the oracle does not start: {e:?}", fix.name));
        let period = run.clock().period();
        let ports = run
            .ports()
            .iter()
            .map(|p| (p.name.clone(), matches!(p.kind, PortKind::EventOut { .. })))
            .collect();
        Oracle {
            run,
            steps: 0,
            period,
            ports,
            has_text: wb_run::language_of(fix.ck, &fix.eval, &fix.program)
                .expect("language")
                .has_text,
            gives: 0,
            cur: Default::default(),
            read: Default::default(),
            carry: false,
        }
    }

    /// The instant the next step the C run makes lands at.
    pub fn next(&self) -> Seconds {
        match self.period {
            Some(p) => p.times(self.steps).expect("time"),
            None => Seconds::new(self.steps + 1, 1000).expect("time"),
        }
    }

    pub fn input(&mut self, op: &Op) -> Result<(), wb_run::RunError> {
        let t = self.next();
        match op {
            Op::Give { name, fields, args, .. } => {
                self.run.input(Input::event(t, name, json_of(fields, args)))?;
                self.gives += 1;
            }
            Op::Set { name, fields, args, .. } => {
                self.run.input(Input::value(t, name, json_of(fields, args)))?;
                self.cur.insert(name.clone(), format!("{:?}", args));
            }
            Op::Adjust { address, value } => {
                let json = value.as_ref().map_or("null".to_string(), Arg::json);
                let value = wb_base::json::parse(&json).unwrap_or_else(|e| panic!("{json}: {e:?}"));
                self.run.input(Input::target(t, address, value))?;
                self.gives += 1;
            }
            Op::Step | Op::Raw { .. } => unreachable!(),
        }
        Ok(())
    }

    /// Whether the C run's step must run: a give since the last step, records that waited, or a value input
    /// that is not what the last step read (a tick clock always runs).
    pub fn due(&self) -> bool {
        self.period.is_some() || self.gives > 0 || self.carry || self.cur != self.read
    }

    /// Runs the instant the C run's step made; what it shows.
    pub fn step(&mut self) -> Seen {
        self.step_res().expect("the oracle steps")
    }

    /// [`Oracle::step`] without the panic: the step's view, or the error that stopped the run (a trap,
    /// N015). A review probe compares a C trap with the oracle's.
    pub fn step_res(&mut self) -> Result<Seen, wb_run::RunError> {
        let t = self.next();
        let before = self.run.hashes().len();
        self.run.run_until(t)?;
        assert_eq!(
            self.run.hashes().len(),
            before + 1,
            "the oracle made one step at {}",
            t.text()
        );
        self.steps += 1;
        self.gives = 0;
        self.read = self.cur.clone();
        self.carry = self.period.is_none() && self.run.next_instant().is_some();
        Ok(self.seen(Some(t)))
    }

    pub fn seen(&mut self, at: Option<Seconds>) -> Seen {
        let h = match self.run.hashes().last() {
            Some(s) => s.hash.expect("a hash"),
            None => self.run.init_hash(),
        };
        let text = self.has_text.then(|| self.run.text().expect("text"));
        let mut outs: Vec<(String, Vec<Vec<f64>>)> = Vec::new();
        for (name, is_out) in &self.ports {
            if !is_out {
                continue;
            }
            let recs = self
                .run
                .emitted()
                .iter()
                .filter(|e| e.port == *name && Some(e.t) == at)
                .map(|e| num(&e.record))
                .collect();
            outs.push((name.clone(), recs));
        }
        Seen {
            hash: wb_run::hex(&h),
            text,
            outs,
        }
    }
}

/// A Program built and compiled once for each set of flags.
pub struct Compiled {
    pub inputs: Vec<String>,
    pub bins: Vec<(String, PathBuf)>,
}

pub fn compiled(fix: &mut Fixture, inputs: &[&str], flag_sets: &[&[&str]]) -> Option<Compiled> {
    let Some((_, exe)) = compilers().into_iter().next() else {
        eprintln!("skipping: no C compiler");
        return None;
    };
    let b = build(fix);
    let names: Vec<String> = inputs.iter().map(|s| (*s).to_string()).collect();
    let main = driver(&b, fix, &names);
    let bins = flag_sets
        .iter()
        .map(|f| (f.join(" "), compile_driver(&b, &main, &exe, f)))
        .collect();
    Some(Compiled { inputs: names, bins })
}

/// Plays `script` through the generated C (each build) and the oracle; every give's and set's verdict and
/// every step's status, hash, text and event outputs must agree. Returns the C run's played record.
pub fn parity(
    fix: &mut Fixture,
    inputs: &[&str],
    script: &[Op],
    seed: u32,
    flags: &[&str],
    size: usize,
) -> Option<Played> {
    let c = compiled(fix, inputs, &[flags])?;
    play(fix, &c, script, seed, size).pop()
}

pub fn play(fix: &Fixture, c: &Compiled, script: &[Op], seed: u32, size: usize) -> Vec<Played> {
    c.bins
        .iter()
        .map(|(flags, bin)| play_one(fix, c, bin, flags, script, seed, size))
        .collect()
}

/// Plays `script` through one build and the oracle, collecting EVERY disagreement instead of stopping at
/// the first. Returns the C run's played record (none if it never opened) and the list of mismatches.
/// This is the one comparison the crate has: [`play_one`] asserts it is empty.
#[allow(clippy::too_many_arguments)]
fn compare_one(
    fix: &Fixture,
    c: &Compiled,
    bin: &Path,
    flags: &str,
    script: &[Op],
    seed: u32,
    off: usize,
    size: usize,
) -> (Option<Played>, Vec<String>) {
    let mut bad: Vec<String> = Vec::new();
    let inputs: Vec<&str> = c.inputs.iter().map(String::as_str).collect();
    let mut text = String::new();
    for (i, op) in script.iter().enumerate() {
        match op {
            Op::Give { func, args, .. } | Op::Set { func, args, .. } | Op::Raw { func, args, .. } => {
                let k = match inputs.iter().position(|f| f == func) {
                    Some(k) => k,
                    None => {
                        bad.push(format!("op {i}: `{func}` is not one of the inputs"));
                        return (None, bad);
                    }
                };
                text.push_str(&format!("G {k}"));
                for a in args {
                    text.push(' ');
                    text.push_str(&a.token());
                }
                text.push('\n');
            }
            Op::Adjust { .. } => unreachable!("no adjust in these scripts"),
            Op::Step => text.push_str("S\n"),
        }
    }
    let out = match run_driver_res(bin, seed, size, off, &text) {
        Ok(out) => out,
        Err(e) => {
            bad.push(format!("the driver: {e}"));
            return (None, bad);
        }
    };
    if !out.starts_with("open 0\n") {
        bad.push(format!("open: {}", &out[..out.len().min(300)]));
        return (None, bad);
    }
    let played = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| parse(&out))) {
        Ok(p) => p,
        Err(_) => {
            bad.push("the driver's output does not parse".to_string());
            return (None, bad);
        }
    };
    let mut oracle = Oracle::new(fix, seed);
    let init = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| oracle.seen(None))) {
        Ok(s) => s,
        Err(_) => {
            bad.push("the oracle's init failed".to_string());
            return (None, bad);
        }
    };
    match played.seen.first() {
        None => bad.push("no report after the open".to_string()),
        Some(got) => {
            if got.hash != init.hash {
                bad.push(format!("init hash: C {}, the oracle {}", got.hash, init.hash));
            }
            if got.text != init.text {
                bad.push(format!("init text: C {:?}, the oracle {:?}", got.text, init.text));
            }
        }
    }
    let mut report = 1usize; // the next report
    let mut trapped = false; // the C run trapped: it is discarded, and close leaves its blocks
    for (i, op) in script.iter().enumerate() {
        let (kind, status) = match played.statuses.get(i) {
            Some(k) => *k,
            None => {
                bad.push(format!("op {i}: the driver gave no status for it"));
                break;
            }
        };
        match op {
            Op::Give { .. } | Op::Set { .. } => {
                if kind != 'g' {
                    bad.push(format!("op {i}: the driver answered a step to a give"));
                }
                let verdict = oracle.input(op);
                match (status, &verdict) {
                    (0, Ok(())) => {}
                    (3, Err(e)) if e.code == "N012" || e.code == "N011" => {}
                    (s, v) => bad.push(format!("op {i} {op:?}: C answered {s}, the oracle {v:?}")),
                }
            }
            Op::Adjust { .. } => unreachable!("no adjust in these scripts"),
            Op::Raw { status: want, .. } => {
                if kind != 'g' {
                    bad.push(format!("op {i}: the driver answered a step to a give"));
                }
                if status != *want {
                    bad.push(format!("op {i} {op:?}: C answered {status}, wanted {want}"));
                }
            }
            Op::Step => {
                if kind != 's' {
                    bad.push(format!("op {i}: the driver answered a give to a step"));
                    continue;
                }
                let due = oracle.due();
                let got = match played.seen.get(report) {
                    Some(g) => g,
                    None => {
                        bad.push(format!("op {i}: no report after the step"));
                        break;
                    }
                };
                if status == 1 {
                    if due {
                        bad.push(format!("op {i}: C idle but a step is due"));
                    }
                    if played.seen.get(report - 1).is_some_and(|prev| got.hash != prev.hash) {
                        bad.push(format!("op {i}: the idle step changed the state"));
                    }
                    for (n, r) in &got.outs {
                        if !r.is_empty() {
                            bad.push(format!("op {i}: outputs after idle (`{n}`)"));
                        }
                    }
                    report += 1;
                    continue;
                }
                if status == 2 {
                    // the C run trapped: the oracle must trap on the same step, or this is a divergence
                    match oracle.step_res() {
                        Ok(_) => bad.push(format!("op {i}: C trapped but the oracle's step ran")),
                        Err(e) => {
                            eprintln!(
                                "note: op {i} ({flags:?}): both trapped (the oracle stopped with {})",
                                e.code
                            );
                            trapped = true;
                        }
                    }
                    break;
                }
                if status != 0 {
                    bad.push(format!("op {i}: the step answered {status}"));
                    report += 1;
                    continue;
                }
                if !due {
                    bad.push(format!("op {i}: C stepped but nothing is due"));
                    report += 1;
                    continue;
                }
                let want = match oracle.step_res() {
                    Ok(w) => w,
                    Err(e) => {
                        bad.push(format!("op {i}: C stepped but the oracle stopped with {}", e.code));
                        trapped = true;
                        break;
                    }
                };
                if got != &want {
                    bad.push(format!(
                        "op {i} ({flags:?}): after step {}: C {got:?}, the oracle {want:?}",
                        oracle.steps
                    ));
                }
                report += 1;
            }
        }
    }
    // a trapped run is discarded, not dropped from, so close leaves its blocks: that is not a leak
    if played.close_live != 0 && !trapped {
        bad.push(format!("close leaves {} live blocks", played.close_live));
    }
    (Some(played), bad)
}

fn play_one(fix: &Fixture, c: &Compiled, bin: &Path, flags: &str, script: &[Op], seed: u32, size: usize) -> Played {
    let (played, bad) = compare_one(fix, c, bin, flags, script, seed, 3, size);
    assert!(bad.is_empty(), "{}: {}", fix.name, bad.join("\n"));
    played.expect("the run opened")
}

/// Like [`play`], but collects EVERY disagreement across the builds instead of stopping at the first and
/// panicking: a review probe reads them all. `off` is where in the buffer the run starts.
pub fn play_collect(fix: &Fixture, c: &Compiled, script: &[Op], seed: u32, off: usize, size: usize) -> Vec<String> {
    c.bins
        .iter()
        .flat_map(|(flags, bin)| {
            let (_, bad) = compare_one(fix, c, bin, flags, script, seed, off, size);
            bad.into_iter().map(move |m| format!("{} ({flags}): {m}", fix.name))
        })
        .collect()
}

// ---- the slice ------------------------------------------------------------------------------------------

pub fn slice() -> Fixture {
    Fixture::source("slice", SLICE)
}

const TAP: &[&str] = &["x", "kind", "n", "note"];
const KINDS: [&str; 3] = ["a", "b", "c"];

fn tap(x: f64, k: u32, n: i64, note: &str) -> Op {
    Op::give(
        "give_tap",
        "tap",
        TAP,
        vec![Arg::F(x), Arg::E(k, KINDS[k as usize]), Arg::I(n), Arg::S(note.into())],
    )
}

const INPUTS: &[&str] = &[
    "give_tap",
    "set_lens",
    "give_cmd_go",
    "give_cmd_stop",
    "give_cmd_bump",
    "give_look",
];

fn lens(v: f64) -> Op {
    Op::set("set_lens", "lens", &[], vec![Arg::F(v)])
}

fn go(x: f64, label: &str) -> Op {
    Op::give(
        "give_cmd_go",
        "go",
        &["x", "label"],
        vec![Arg::F(x), Arg::S(label.into())],
    )
}
fn stop() -> Op {
    Op::give("give_cmd_stop", "stop", &[], vec![])
}
fn bump(by: i64) -> Op {
    Op::give("give_cmd_bump", "bump", &["by"], vec![Arg::I(by)])
}
fn look(x: f64) -> Op {
    Op::give(
        "give_look",
        "look",
        TAP,
        vec![Arg::F(x), Arg::E(0, "a"), Arg::I(0), Arg::S(String::new())],
    )
}
fn raw(func: &str, args: Vec<Arg>, status: u32) -> Op {
    Op::Raw {
        func: func.into(),
        args,
        status,
    }
}

/// The statuses of the steps of a played script, as `0` (ran) and `1` (idle), in order.
fn steps(p: &Played) -> Vec<u32> {
    p.statuses.iter().filter(|(k, _)| *k == 's').map(|(_, s)| *s).collect()
}

fn texts(p: &Played) -> Vec<String> {
    p.seen.iter().map(|s| s.text.clone().unwrap_or_default()).collect()
}

fn outs(p: &Played, port: &str) -> Vec<usize> {
    p.seen
        .iter()
        .map(|s| s.outs.iter().find(|(n, _)| n == port).map_or(0, |(_, r)| r.len()))
        .collect()
}

#[test]
fn a_tap_a_lens_and_a_ping_run_as_the_oracle_does() {
    let script = vec![
        Op::Step, // nothing due: idle
        tap(0.25, 2, 3, "ab"),
        Op::Step,
        lens(2.5),
        Op::Step,
        lens(2.5), // the same value: nothing is due
        Op::Step,
        tap(0.5, 1, 1, "é"),
        tap(0.75, 0, 2, ""),
        tap(0.125, 2, 5, "zz"),
        Op::Step, // two of three: the third waits, so the next step is due
        Op::Step,
        Op::Step, // idle again
    ];
    for flags in [&["-O0"][..], &["-O1"]] {
        let p = parity(&mut slice(), INPUTS, &script, 0, flags, 1 << 22).expect("a compiler");
        assert_eq!(
            steps(&p),
            [1, 0, 0, 1, 0, 0, 1],
            "{flags:?}: idle, run, run, idle, run, the waiting one, idle"
        );
        assert_eq!(
            outs(&p, "pings"),
            [0, 0, 1, 0, 0, 2, 1, 0],
            "{flags:?}: what each step pushed"
        );
        assert!(texts(&p)[6].starts_with("taps 4 "), "{flags:?}: {:?}", texts(&p));
    }
}

/// A union port's cases share one queue and one `max`; `go` has a limit of one a step, so a second `go`
/// and everything after it waits (`[decide.event-overflow]`).
#[test]
fn a_case_limit_holds_back_its_record_and_every_one_after_it() {
    let script = vec![
        go(0.1, "a"),
        go(0.2, "b"),
        bump(5),
        stop(),
        Op::Step, // go a only: the second go would pass go's own limit
        Op::Step, // go b, bump, stop: three, the total max
        Op::Step,
        bump(1),
        bump(2),
        bump(3),
        bump(4),
        Op::Step, // three of four
        Op::Step, // the fourth
        Op::Step,
    ];
    for flags in [&["-O0"][..], &["-O1"]] {
        let p = parity(&mut slice(), INPUTS, &script, 0, flags, 1 << 22).expect("a compiler");
        assert_eq!(steps(&p), [0, 0, 1, 0, 0, 1], "{flags:?}");
        let t = texts(&p);
        assert!(
            t[1].contains("stops 0") && t[1].contains("sum 0"),
            "{flags:?}: step 1 took go a only: {}",
            t[1]
        );
        assert!(
            t[2].contains("stops 1") && t[2].contains("sum 5") && t[2].contains("last 0.2"),
            "{flags:?}: step 2: {}",
            t[2]
        );
        assert!(t[4].contains("sum 11"), "{flags:?}: 1+2+3 then 4: {}", t[4]);
        assert!(t[5].contains("sum 15"), "{flags:?}: {}", t[5]);
    }
}

/// A `last 2` input keeps the latest two, and the oldest are dropped as they are given.
#[test]
fn a_last_input_keeps_the_latest_and_drops_the_rest() {
    let script = vec![
        look(0.1),
        look(0.2),
        look(0.3),
        look(0.4),
        Op::Step,
        Op::Step,
        look(0.5),
        Op::Step,
    ];
    for flags in [&["-O0"][..], &["-O1"]] {
        let p = parity(&mut slice(), INPUTS, &script, 0, flags, 1 << 22).expect("a compiler");
        assert_eq!(steps(&p), [0, 1, 0], "{flags:?}");
        let t = texts(&p);
        assert!(t[1].ends_with("hist 2"), "{flags:?}: the latest two of four: {}", t[1]);
        assert!(t[3].ends_with("hist 3"), "{flags:?}: {}", t[3]);
    }
}

/// A give the Program's type does not hold is refused and nothing changes: a number outside its range (the
/// oracle's N012), a member past the enum, a NaN, text that is not UTF-8.
#[test]
fn a_bad_input_is_refused_with_the_oracles_code_and_changes_nothing() {
    let script = vec![
        tap(1.5, 0, 0, "x"), // past 0...1: N012
        lens(9.0),           // past 0.5...4: N012
        look(-0.5),          // look's x is 0...1 too
        raw(
            "give_tap",
            vec![Arg::F(0.5), Arg::E(7, "?"), Arg::I(0), Arg::S("m".into())],
            3,
        ), // no member 7
        raw(
            "give_tap",
            vec![Arg::F(f64::NAN), Arg::E(0, "a"), Arg::I(0), Arg::S("m".into())],
            3,
        ),
        raw(
            "give_tap",
            vec![Arg::F(0.5), Arg::E(0, "a"), Arg::I(0), Arg::Raw(vec![0xc3, 0x28])],
            3,
        ), // bad UTF-8
        raw(
            "give_tap",
            vec![Arg::F(0.5), Arg::E(0, "a"), Arg::I(0), Arg::Raw(vec![0xed, 0xa0, 0x80])],
            3,
        ), // a surrogate
        raw("set_lens", vec![Arg::F(f64::INFINITY)], 3),
        Op::Step, // nothing was given: idle
        tap(0.5, 0, 1, "ok"),
        Op::Step,
    ];
    for flags in [&["-O0"][..], &["-O1"]] {
        let p = parity(&mut slice(), INPUTS, &script, 0, flags, 1 << 22).expect("a compiler");
        assert_eq!(steps(&p), [1, 0], "{flags:?}: the refused gives left nothing to run");
        let g: Vec<u32> = p.statuses.iter().filter(|(k, _)| *k == 'g').map(|(_, s)| *s).collect();
        assert_eq!(g, [3, 3, 3, 3, 3, 3, 3, 3, 0], "{flags:?}");
    }
}

/// A stamp has no place in the C give: the step that takes it stamps it. The oracle's N021 (a stamp at or
/// before the last instant run) is therefore never a C answer, and the header's gives have no time argument.
#[test]
fn a_stale_stamp_is_the_oracles_n021_and_the_c_give_has_no_stamp() {
    let mut fix = slice();
    let mut o = Oracle::new(&fix, 0);
    o.input(&tap(0.5, 0, 1, "a")).expect("given");
    o.step();
    let stale = Input::event(
        Seconds::new(1, 1000).expect("t"),
        "tap",
        json_of(TAP, &[Arg::F(0.5), Arg::E(0, "a"), Arg::I(0), Arg::S(String::new())]),
    );
    let e = o.run.input(stale).expect_err("a stamp at the last instant is refused");
    assert_eq!(e.code, "N021");
    let e = o
        .run
        .input(Input::event(
            Seconds::new(9, 1000).expect("t"),
            "nosuch",
            wb_base::json::parse("{}").expect("json"),
        ))
        .expect_err("no such port");
    assert_eq!(e.code, "N011");
    let b = build(&mut fix);
    for p in &b.s.header.protos {
        if p.name.contains("_give_") || p.name.contains("_set_") {
            assert!(
                !p.params.iter().any(|a| a.name == "t" || a.name == "stamp"),
                "{}: {:?}",
                p.name,
                p.params
            );
        }
    }
}

/// The queue holds `BS_QUEUE_CAP` records: past it a give is refused and nothing is lost or changed; the
/// steps then take them out two at a time as the oracle does.
#[test]
fn a_full_queue_refuses_the_give_and_loses_nothing() {
    let cap = bench_export::header::EVENT_QUEUE_CAP as usize;
    let mut script: Vec<Op> = (0..cap)
        .map(|i| tap((i % 10) as f64 / 10.0, (i % 3) as u32, i as i64, ""))
        .collect();
    script.push(raw(
        "give_tap",
        vec![Arg::F(0.5), Arg::E(0, "a"), Arg::I(0), Arg::S(String::new())],
        3,
    ));
    script.extend(std::iter::repeat_n(Op::Step, cap / 2));
    script.push(tap(0.5, 0, 9, "after")); // room again
    script.extend([Op::Step, Op::Step]);
    let p = parity(&mut slice(), INPUTS, &script, 0, &["-O1"], 1 << 22).expect("a compiler");
    let t = texts(&p);
    assert!(
        t[cap / 2].contains(&format!("taps {cap} ")),
        "all {cap} taps were taken: {}",
        t[cap / 2]
    );
    assert!(
        p.statuses.iter().any(|(k, s)| *k == 'g' && *s == 3),
        "the give past the capacity was refused"
    );
}

// ---- seeded logs -----------------------------------------------------------------------------------------

/// A xorshift stream, so a log is its seed (`WB_SEED=<n>` replays one).
struct Rng(u64);

impl Rng {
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

const WORDS: [&str; 6] = ["", "a", "héllo", "日本", "x y", "𝄞"];

/// A log of the slice's calls from one seed: taps (some out of range), commands, looks, lens values
/// (some repeated, some out of range) and steps.
fn slice_log(seed: u64, len: usize) -> Vec<Op> {
    let mut r = Rng(seed.wrapping_mul(0x9e3779b97f4a7c15) | 1);
    let mut v = Vec::new();
    let mut last_lens = 1.0;
    for _ in 0..len {
        match r.below(100) {
            0..=29 => {
                let x = if r.below(12) == 0 { 1.3 } else { r.unit() };
                v.push(tap(
                    x,
                    r.below(3) as u32,
                    r.below(40) as i64 - 20,
                    WORDS[r.below(6) as usize],
                ));
            }
            30..=39 => v.push(go(r.unit(), WORDS[r.below(6) as usize])),
            40..=44 => v.push(stop()),
            45..=51 => v.push(bump(r.below(100) as i64 - 50)),
            52..=58 => {
                let x = if r.below(10) == 0 { -2.0 } else { r.unit() };
                v.push(look(x));
            }
            59..=66 => {
                let x = match r.below(6) {
                    0 => 9.0,
                    1 | 2 => last_lens,
                    _ => 0.5 + r.unit() * 3.5,
                };
                if (0.5..=4.0).contains(&x) {
                    last_lens = x;
                }
                v.push(lens(x));
            }
            _ => v.push(Op::Step),
        }
    }
    v.push(Op::Step);
    v
}

#[test]
fn a_hundred_seeded_logs_of_the_slice_agree_with_the_oracle() {
    let mut fix = slice();
    let Some(c) = compiled(&mut fix, INPUTS, &[&["-O0"], &["-O1"]]) else {
        return;
    };
    let base = seed_base();
    for k in 0..100u64 {
        let seed = base + k;
        let script = slice_log(seed, 60);
        let _ = play(&fix, &c, &script, (seed % 7) as u32, 1 << 22);
    }
}

// ---- the stage 2 legs and the lens-bench Programs ------------------------------------------------------------

const SNIPPETS: [&str; 7] = ["", "(a b)", "1+2", "{\"k\": [1, 2]}", "x", "a b c", "(((x)))"];
const LANGS: [&str; 6] = ["calc", "lisp", "json", "logic", "bf", "own"];

/// A log of a langplay leg: sources, grammars, picks, selects, depths and simplify flags (`prefix` is the
/// give functions' stem, `give_input_` or `give_play_`).
pub fn lang_log(seed: u64, prefix: &str, len: usize) -> Vec<Op> {
    let mut r = Rng(seed.wrapping_mul(0x9e3779b97f4a7c15) | 1);
    let mut v = Vec::new();
    for _ in 0..len {
        let f = |c: &str| format!("{prefix}{c}");
        match r.below(100) {
            0..=19 => v.push(Op::give(
                &f("source"),
                "source",
                &["text"],
                vec![Arg::S(SNIPPETS[r.below(7) as usize].into())],
            )),
            20..=29 => v.push(Op::give(
                &f("grammar"),
                "grammar",
                &["text"],
                vec![Arg::S(SNIPPETS[r.below(7) as usize].into())],
            )),
            30..=44 => v.push(Op::give(
                &f("pick"),
                "pick",
                &["language", "example"],
                vec![Arg::S(LANGS[r.below(6) as usize].into()), Arg::I(r.below(3) as i64)],
            )),
            45..=54 => v.push(Op::give(
                &f("select"),
                "select",
                &["node"],
                vec![Arg::I(r.below(12) as i64 - 1)],
            )),
            55..=62 => v.push(Op::give(
                &f("depth"),
                "depth",
                &["levels"],
                vec![Arg::F(1.0 + r.below(8) as f64)],
            )),
            63..=68 => v.push(Op::give(
                &f("simplify"),
                "simplify",
                &["on"],
                vec![Arg::B(r.below(2) == 1)],
            )),
            _ => v.push(Op::Step),
        }
    }
    v.push(Op::Step);
    v
}

pub fn inputs_of(c: &str) -> Vec<String> {
    ["source", "grammar", "pick", "select", "depth", "simplify"]
        .iter()
        .map(|n| format!("{c}{n}"))
        .collect()
}

fn lang_parity(leg: &str, prefix: &str, logs: u64, len: usize) {
    let mut fix = Fixture::leg(leg);
    let names = inputs_of(prefix);
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let Some(c) = compiled(&mut fix, &names, &[&["-O0"], &["-O1"]]) else {
        return;
    };
    let base = seed_base();
    for k in 0..logs {
        let script = lang_log(base + k, prefix, len);
        let _ = play(&fix, &c, &script, 0, 1 << 26);
    }
}

#[test]
fn a_langplay_leg_with_a_union_of_text_cases_agrees_over_seeded_logs_sonnet() {
    lang_parity("langplay-sonnet", "give_input_", 100, 24);
}

#[test]
fn a_langplay_leg_with_a_union_of_text_cases_agrees_over_seeded_logs_haiku() {
    lang_parity("langplay-haiku", "give_play_", 100, 24);
}

fn stage() -> Fixture {
    Fixture::example_program("lens-bench", "lens-bench.bench", Some("stage"))
}

/// Lens-bench's scene: a demand clock, a value input of a record with a default, and event inputs of a shape's
/// pick and of a focus request, an event output (not a game: a lens and its scene). Its `tap` input carries a
/// point, which the driver reads as two numbers; these logs drive the two integer inputs.
///
/// Prerelease, for the photograph: the scene renders a 128 by 96 picture in a hook, and these logs change the
/// lens three times in ten, so the oracle spends 0.6 s an op (545 s for the hundred logs, 2026-12-16: over the runner's 600 s kill under load, so a sweep of 30 and all 100 under `WB_SWEEP=full`).
/// `compose::six_seeded_logs_of_lens_bench` drives the same scene over the same wires in the default suite.
#[test]
#[ignore = "prerelease"]
fn lens_benchs_scene_agrees_over_seeded_logs() {
    // a sample of 30 logs, split over threads (each builds its own: a built program stays on its thread);
    // `WB_SWEEP=full` runs all 100
    let logs = wb_sweep::Sweep::new().count(30, 100) as u64;
    let done: Option<Vec<(usize, usize)>> = split(logs, 6, stage_run).into_iter().collect();
    let Some(done) = done else { return };
    let (ran, pushed) = done.iter().fold((0, 0), |(r, p), d| (r + d.0, p + d.1));
    assert!(ran > 5 * logs as usize, "the logs step: {ran}");
    assert!(
        pushed > logs as usize / 2,
        "the scene's focus requests were compared: {pushed}"
    );
}

/// These logs of the scene: the steps that ran and the focus requests pushed, or `None` with no compiler.
fn stage_run(ks: std::ops::Range<u64>) -> Option<(usize, usize)> {
    let inputs = ["set_lens", "give_pick", "give_ask"];
    let mut fix = stage();
    let c = compiled(&mut fix, &inputs, &[&["-O0"], &["-O1"]])?;
    let base = seed_base();
    let (mut ran, mut pushed) = (0, 0);
    for k in ks {
        let mut r = Rng((base + k).wrapping_mul(0x9e3779b97f4a7c15) | 1);
        let mut script = Vec::new();
        for _ in 0..30 {
            match r.below(10) {
                // past 0...11 now and then: a give a part refuses, and both sides must say so
                0..=2 => script.push(Op::give(
                    "give_pick",
                    "pick",
                    &["which"],
                    vec![Arg::I(r.below(14) as i64 - 1)],
                )),
                3 | 4 => script.push(Op::give(
                    "give_ask",
                    "ask",
                    &["which"],
                    vec![Arg::I(r.below(14) as i64 - 1)],
                )),
                5 | 6 => script.push(Op::set(
                    "set_lens",
                    "lens",
                    &["focal", "aperture", "focus", "sensor"],
                    vec![
                        Arg::F(18.0 + r.below(200) as f64),
                        Arg::F(1.4 + r.unit()),
                        Arg::F(0.5 + r.unit() * 4.0),
                        Arg::F(36.0),
                    ],
                )),
                _ => script.push(Op::Step),
            }
        }
        script.push(Op::Step);
        let p = play(&fix, &c, &script, 0, 1 << 22);
        assert!(p.iter().all(|p| p.close_live == 0));
        ran += steps(&p[0]).iter().filter(|s| **s == 0).count();
        pushed += outs(&p[0], "focusRequest").iter().sum::<usize>();
    }
    Some((ran, pushed))
}

/// The design Program: eight `last` inputs of enums, numbers and a flag, no step parameter but them.
#[test]
fn lens_benchs_design_agrees_over_seeded_logs() {
    let mut fix = Fixture::example_program("lens-bench", "lens-bench.bench", Some("design"));
    let b = build(&mut fix);
    let members = |ty: &str| -> Vec<String> {
        let t = &b.s.header.text;
        let i = t
            .find(&format!("typedef enum {ty} {{"))
            .unwrap_or_else(|| panic!("no enum {ty}"));
        let body = &t[i + format!("typedef enum {ty} {{").len()..];
        body[..body.find('}').expect("end")]
            .split(',')
            .map(|m| m.trim().strip_prefix(&format!("{ty}_")).expect("prefixed").to_string())
            .collect()
    };
    let (format, bands, priority, field) = (
        members("design_Format"),
        members("design_Bands"),
        members("design_Priority"),
        members("design_Field"),
    );
    let inputs = [
        "give_format",
        "give_waves",
        "give_priority",
        "give_focusAt",
        "give_focus",
        "give_bestFocus",
        "give_fanField",
        "give_mtfMax",
    ];
    let Some(c) = compiled(&mut fix, &inputs, &[&["-O1"]]) else {
        return;
    };
    let base = seed_base();
    let leak = |s: &str| -> &'static str { Box::leak(s.to_string().into_boxed_str()) };
    for k in 0..20u64 {
        let mut r = Rng((base + k).wrapping_mul(0x9e3779b97f4a7c15) | 1);
        let pick = |r: &mut Rng, m: &[String]| {
            let i = r.below(m.len() as u64) as u32;
            Arg::E(i, leak(&m[i as usize]))
        };
        let mut script = Vec::new();
        for _ in 0..10 {
            match r.below(10) {
                0 => script.push(Op::give(
                    "give_format",
                    "format",
                    &["value"],
                    vec![pick(&mut r, &format)],
                )),
                1 => script.push(Op::give("give_waves", "waves", &["value"], vec![pick(&mut r, &bands)])),
                2 => script.push(Op::give(
                    "give_priority",
                    "priority",
                    &["value"],
                    vec![pick(&mut r, &priority)],
                )),
                3 => script.push(Op::give(
                    "give_focusAt",
                    "focusAt",
                    &["to"],
                    vec![Arg::F(0.5 + r.unit() * 5.0)],
                )),
                4 => script.push(Op::give(
                    "give_focus",
                    "focus",
                    &["value"],
                    vec![Arg::F(0.5 + r.unit() * 5.0)],
                )),
                5 => script.push(Op::give(
                    "give_bestFocus",
                    "bestFocus",
                    &["best"],
                    vec![Arg::B(r.below(2) == 1)],
                )),
                6 => script.push(Op::give(
                    "give_fanField",
                    "fanField",
                    &["value"],
                    vec![pick(&mut r, &field)],
                )),
                7 => script.push(Op::give(
                    "give_mtfMax",
                    "mtfMax",
                    &["value"],
                    vec![Arg::F(10.0 + r.unit() * 90.0)],
                )),
                _ => script.push(Op::Step),
            }
        }
        script.push(Op::Step);
        let _ = play(&fix, &c, &script, 0, 1 << 26);
    }
}

/// A held `Param` field reads as its value (the export holds every param at its build-time value, and
/// there is no `set_param`: params are constants of the export, design decision 3).
#[test]
fn a_held_param_reads_as_its_build_time_value() {
    let Some((_, exe)) = compilers().into_iter().next() else {
        eprintln!("skipping: no C compiler");
        return;
    };
    let mut fix = Fixture::kinds();
    let b = build(&mut fix);
    let want = Oracle::new(&fix, 0).run.param_value("boost").expect("the param");
    let main = format!(
        "#include \"{p}.c\"\n#include <stdio.h>\n#include <stdlib.h>\nint main(void) {{\n  size_t size = (size_t)1 << 24;\n  unsigned char *buf = malloc(size);\n  {p}_run *run = NULL;\n  wb_status s = {p}_open(buf, size, NULL, NULL, &run);\n  printf(\"open %d held %d\\n\", s, (int){p}_state(run).held);\n  {p}_step(run);\n  printf(\"held %d\\n\", (int){p}_state(run).held);\n  {p}_close(run);\n  free(buf);\n  return 0;\n}}\n",
        p = b.prefix
    );
    let bin = compile_driver(&b, &main, &exe, &["-O1", "-DBOUNDS", "-fsanitize=address,undefined"]);
    let out = Command::new(&bin).output().expect("runs");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let bench_rt::Val::Record(rec) = &want else {
        panic!("a param is a record: {want:?}")
    };
    let n = rec.fields[0].as_int();
    assert_eq!(
        text,
        format!("open 0 held {n}\nheld {n}\n"),
        "the param's value is {want:?}"
    );
}

/// No leak after close and no wild access, with the bounds checks on and the sanitizers watching: the
/// slice's seeded logs, the full queue, and the scene.
#[test]
fn ports_under_bounds_and_the_sanitizers_leak_nothing() {
    let flags: &[&str] = &[
        "-O1",
        "-DBOUNDS",
        "-fsanitize=address,undefined",
        "-fno-sanitize-recover=undefined",
    ];
    let mut fix = slice();
    let Some(c) = compiled(&mut fix, INPUTS, &[flags]) else {
        return;
    };
    let base = seed_base();
    for k in 0..15u64 {
        let _ = play(&fix, &c, &slice_log(base + k, 50), 1, 1 << 22);
    }
    // a queue left full and a value left held at close: close lets every block go
    let mut script: Vec<Op> = (0..256).map(|i| tap(0.5, 1, i, "queued")).collect();
    script.extend([go(0.5, "held"), lens(2.0), look(0.5), look(0.6), look(0.7)]);
    let p = play(&fix, &c, &script, 1, 1 << 22);
    assert_eq!(p[0].close_live, 0, "{}", p[0].tail);
}

/// A Program with a name kind: its `let` declares the names alpha, beta and gamma, an event record
/// takes one as text and a value input holds one (not a game: a counter and what it last saw).
pub const NAMES: &str = r#"
name Slot
record Pick { slot: Slot, n: int }
record State {
  n: int = 0,
  cur: Slot,
  want: Slot,
  said: String = "",
}
pub builder B { slots: [Slot: int] }
pub language B {
  fn clock(p: B) -> Clock { return .demand }
  fn init(p: B) -> State { return State(n: 0, cur: p.slots.keys[0], want: p.slots.keys[0], said: "") }
  fn step(st: inout State, p: B, pick: [Pick max 4], want: Slot) {
    st.n += 1
    for e in pick {
      st.cur = e.slot
      st.n += e.n
    }
    st.want = want
    st.said = "{String(st.cur)}:{st.n}:{String(st.want)}"
  }
  fn text(st: State, p: B) -> String { return st.said }
}
pub let slots3 = B().slots(alpha, 1).slots(beta, 2).slots(gamma, 3)
"#;

fn names() -> Fixture {
    Fixture::source("names", NAMES)
}

/// A name-kind argument is checked against the Program's declared names in the C run as wb-run checks it:
/// the declared names (the first, a middle, the last) run and agree to the hash and the text, a name the
/// Program does not declare is refused (WB_REFUSED, as the oracle refuses it with N012) and changes
/// nothing, and every disagreement is printed, not just the first.
#[test]
fn a_name_kind_argument_is_checked_against_the_declarations() {
    let mut fix = names();
    let Some(c) = compiled(&mut fix, &["give_pick", "set_want"], &[&["-O0"]]) else {
        return;
    };
    let bin = &c.bins[0].1;
    let script = [
        Op::give(
            "give_pick",
            "pick",
            &["slot", "n"],
            vec![Arg::S("alpha".into()), Arg::I(1)],
        ),
        Op::give(
            "give_pick",
            "pick",
            &["slot", "n"],
            vec![Arg::S("gamma".into()), Arg::I(3)],
        ),
        Op::set("set_want", "want", &[], vec![Arg::S("beta".into())]),
        Op::set("set_want", "want", &[], vec![Arg::S("delta".into())]),
        Op::Step,
        Op::give(
            "give_pick",
            "pick",
            &["slot", "n"],
            vec![Arg::S("delta".into()), Arg::I(0)],
        ),
        Op::give(
            "give_pick",
            "pick",
            &["slot", "n"],
            vec![Arg::S("Alpha".into()), Arg::I(0)],
        ),
        Op::Step,
    ];
    let (_, bad) = compare_one(&fix, &c, bin, "", &script, 0, 3, 1 << 22);
    for b in &bad {
        eprintln!("disagreement: {b}");
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The check is additive: a Program that passes a name kind through a port emits that kind's membership
/// check, and a Program with no Name kind at all (slice) emits none.
#[test]
fn a_name_check_is_emitted_only_for_a_kind_a_port_takes() {
    let mut fix = names();
    let with = build(&mut fix);
    assert!(
        with.s.c.contains("bs_nm"),
        "the name kind's membership check is not emitted"
    );
    let mut plain = slice();
    let without = build(&mut plain);
    assert!(
        !without.s.c.contains("bs_nm"),
        "slice declares no name kind, yet a name check was emitted"
    );
}
