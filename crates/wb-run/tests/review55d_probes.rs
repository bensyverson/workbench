//! Review probes (rev55d): the engine seam's record on tree and IR through a param move, a rewind,
//! a rebuild and a trap, with emitted records, notes and Rng draws in play.

mod common;
use bench_check::MemorySources;
use common::{json, s};
use wb_run::{EngineKind, Input, Later, Run, RunOptions, Seconds, Source, Store, hex, replay};

fn text(extra: &str) -> String {
    format!(
        r#"bench 1
union Ev {{ boom, add(n: int) }}
record Note {{ pitch: int }}
let gain = param(1, in: 0...9)
let live = param(1, in: 0...9)
let base: int = gain.value * 3
pub builder B {{ x: int = 0 }}
record State {{ out n: int = 0, xs: [int] = [int](), r: f64 = 0.0 }}
pub language B {{
  fn clock(p: B) -> Clock {{ return .tick(seconds: 0.25) }}
  fn init(p: B) -> State {{ return State(n: base) }}
  fn step(st: inout State, p: B, evs: [Ev max 4], sent: inout [Note max 4], rng: inout Rng) {{
    st.n += gain.value + live.value * st.xs.count {extra}
    st.xs.push(st.n)
    st.r = rng.next() + rng.next()
    sent.push(Note(pitch: st.n))
    for e in evs {{
      match e {{
        .boom => {{
          let empty = [int]()
          st.n = empty[3]
        }}
        .add(n) => {{ st.n += n }}
      }}
    }}
  }}
  fn text(st: State, p: B) -> String {{ return "n {{st.n}} of {{st.xs.count}} r {{st.r}}" }}
}}
pub let b = B()
"#
    )
}

fn source(entry: &str) -> Source<'static> {
    let store = Box::leak(Box::new(Store::new()));
    let provider = Box::leak(Box::new(MemorySources::new()));
    Source::new(
        store,
        provider,
        "main.bench",
        Box::leak(entry.to_string().into_boxed_str()),
    )
}

fn lines(run: &mut Run) -> Vec<String> {
    let mut out = vec![format!("init {}", hex(&run.init_hash()))];
    for h in run.rebuild_inits() {
        out.push(format!("rebuild init {}", hex(h)));
    }
    for h in run.hashes() {
        out.push(format!("step {} {} {:?}", h.t.text(), hex(&h.hash), h.inputs));
    }
    for e in run.emitted() {
        out.push(format!("emitted {} {} {:?}", e.t.text(), e.port, e.record));
    }
    out.push(format!("stopped {:?}", run.stopped()));
    out.push(format!("notes {:?}", run.notes()));
    out.push(format!("state {}", wb_base::canonical(&run.state_json())));
    out.push(format!("text {:?}", run.text()));
    out
}

fn go(engine: EngineKind, script: &dyn Fn(&mut Run<'static>, &Source<'static>)) -> Vec<String> {
    let src = source(&text(""));
    let mut run = Run::start_source(
        &src,
        "b",
        RunOptions {
            engine,
            seed: 7,
            checkpoint_every: s(2, 1),
            ..RunOptions::default()
        },
    )
    .unwrap();
    assert_eq!(run.engine().used, engine, "{:?}", run.engine().reason);
    script(&mut run, &src);
    lines(&mut run)
}

fn both(script: &dyn Fn(&mut Run<'static>, &Source<'static>)) -> (Vec<String>, Vec<String>) {
    (go(EngineKind::Tree, script), go(EngineKind::Ir, script))
}

fn boom(t: Seconds) -> Input {
    Input::event(t, "boom", json("null"))
}

#[test]
fn param_move_then_trap_after_many_steps() {
    let (a, b) = both(&|run, _| {
        run.input(Input::param(s(5, 1), "live", json("4"))).unwrap();
        run.input(Input::param(s(34, 1), "live", json("2"))).unwrap();
        run.input(Input::param(s(39, 1), "live", json("7"))).unwrap();
        run.input(boom(s(40, 1))).unwrap();
        let _ = run.run_until(s(50, 1));
    });
    assert!(a.iter().any(|l| l.contains("N015")), "{a:?}");
    assert_eq!(a, b);
}

#[test]
fn rewind_then_trap() {
    let (a, b) = both(&|run, _| {
        run.input(Input::param(s(5, 1), "live", json("4"))).unwrap();
        run.run_until(s(10, 1)).unwrap();
        run.rewind(s(3, 1), Later::Drop).unwrap();
        run.input(Input::param(s(6, 1), "live", json("3"))).unwrap();
        run.input(boom(s(20, 1))).unwrap();
        let _ = run.run_until(s(30, 1));
    });
    assert!(a.iter().any(|l| l.contains("N015")), "{a:?}");
    assert_eq!(a, b);
}

#[test]
fn rebuild_then_trap_then_rewind_and_go_on() {
    let edited = text("+ 1");
    let (a, b) = both(&|run, _| {
        run.input(Input::rebuild(s(4, 1), &edited)).unwrap();
        run.input(Input::param(s(6, 1), "gain", json("5"))).unwrap();
        run.input(boom(s(9, 1))).unwrap();
        let _ = run.run_until(s(12, 1));
        run.rewind(s(3, 1), Later::Keep).unwrap();
        let _ = run.run_until(s(12, 1));
    });
    assert!(a.iter().any(|l| l.contains("N015")), "{a:?}");
    assert_eq!(a, b);
}

#[test]
fn trap_right_at_a_span_edge_and_a_replay_on_the_other_engine() {
    // 0.25 s ticks: step 64 falls at 16 s.
    for at in [15, 16, 17] {
        let (a, b) = both(&|run, _| {
            run.input(boom(s(at, 1))).unwrap();
            let _ = run.run_until(s(30, 1));
        });
        assert_eq!(a, b, "boom at {at}");
    }
    let src = source(&text(""));
    let mut run = Run::start_source(
        &src,
        "b",
        RunOptions {
            seed: 7,
            ..RunOptions::default()
        },
    )
    .unwrap();
    run.input(Input::param(s(2, 1), "gain", json("6"))).unwrap();
    run.run_until(s(20, 1)).unwrap();
    let rec = run.record();
    let rp = replay(
        src.store
            .keep(bench_check::check("main.bench", &text(""), &MemorySources::new())),
        &rec,
        RunOptions {
            engine: EngineKind::Ir,
            ..RunOptions::default()
        },
    );
    // A param that build-time code reads rebuilds, so this checks the record replays through it.
    assert!(rp.is_ok_and(|r| r.diverged.is_none()));
}

const RNG: &str = r#"
pub builder B { }
record State { out a: f64 = 0.0, hits: int = 0, log: [f64] = [f64]() }
fn draw(r: inout Rng) -> f64 { return r.next() * 2.0 }
fn twice(r: inout Rng) -> f64 { return draw(&r) + draw(&r) }
pub language B {
  fn clock(p: B) -> Clock { return .tick(seconds: 0.5) }
  fn init(p: B) -> State { return State() }
  fn step(st: inout State, p: B, rng: inout Rng) {
    if rng.next() < 0.5 { st.hits += 1 }
    for i in 0..<3 { st.log.push(rng.next() + draw(&rng)) }
    st.a = twice(&rng)
  }
  fn text(st: State, p: B) -> String { return "{st.a} {st.hits} {st.log.count}" }
}
pub let b = B()
"#;

#[test]
fn rng_draws_in_helpers_and_branches_match_across_engines_and_a_rewind() {
    let mut out = Vec::new();
    for engine in [EngineKind::Tree, EngineKind::Ir] {
        let ck = common::checked(RNG);
        let mut run = Run::start(
            ck,
            "b",
            RunOptions {
                engine,
                seed: 99,
                checkpoint_every: s(1, 1),
                ..RunOptions::default()
            },
        )
        .unwrap();
        assert_eq!(run.engine().used, engine, "{:?}", run.engine().reason);
        run.run_until(s(6, 1)).unwrap();
        run.rewind(s(2, 1), Later::Drop).unwrap();
        run.run_until(s(8, 1)).unwrap();
        out.push(lines(&mut run));
    }
    assert_eq!(out[0], out[1]);
}

#[test]
#[ignore = "red probe for rCXvqW: an each-port Program does not verify on the IR (V302), so --engine ir falls back"]
fn red_probe_each_ports_run_on_the_ir_not_a_silent_fallback() {
    let src = r#"
name Probe
record Hit { at: int }
record S { total: f64 = 0.0, hits: int = 0, seen: [int] = [int]() }
pub builder B { probe: [new Probe] }
let boost = param(1, in: 0...9)
let base: int = boost.value
pub language B {
  fn init(p: B) -> S { return S() }
  fn step(st: inout S, p: B, level: [Probe: f64], hint: [Probe: f64?], hit: [Probe: [Hit max 1]]) {
    for n in p.probe {
      st.total += level[n] + (hint[n] ?? 0.0)
      for h in hit[n] { st.hits += 1
        st.seen.push(h.at) }
    }
  }
}
pub let b = B()
  .probe(a)
  .probe(b)
"#;
    let ck = common::checked(src);
    let run = Run::start(
        ck,
        "b",
        RunOptions {
            engine: EngineKind::Ir,
            ..RunOptions::default()
        },
    )
    .unwrap();
    assert_eq!(run.engine().used, EngineKind::Ir, "{:?}", run.engine().reason);
}
