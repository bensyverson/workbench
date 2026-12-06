//! The cases `crates/bench-wasm-check/tests/parity.test.mjs` runs inside wasm: the optics port's
//! own tests (small functions, the driver at small sizes, raw and aimed rays, sampled) and the
//! three timing workloads (optics `spotWork` and `rawWork`, the FM voice) at small sizes, recorded
//! as source, entry, JSON arguments and budget. This test fails when the file is stale;
//! `BLESS_GOLDEN=1 cargo test -p bench-wasm --test parity_cases` rewrites it.

#[path = "../../bench-eval/tests/ports_common/mod.rs"]
mod ports_common;

use bench_check::Checked;
use bench_eval::json::val_to_json;
use bench_rt::{Budget, Execution};
use ports_common::Exec;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use wb_base::{Value, canonical};

const PER_ENTRY: usize = 24;

fn root() -> String {
    format!("{}/../..", env!("CARGO_MANIFEST_DIR"))
}

fn read(p: &str) -> String {
    std::fs::read_to_string(format!("{}/{p}", root())).unwrap_or_else(|e| panic!("{p}: {e}"))
}

type Seen = Rc<RefCell<(Vec<Value>, HashMap<String, usize>)>>;

/// An engine that runs bench-eval and records the call (sampled per entry).
fn recorder(seen: &Seen) -> Exec {
    let seen = seen.clone();
    Rc::new(move |ck: &Checked, budget: Budget, entry: &str, args| {
        let run = || match bench_eval::Program::new(ck, budget) {
            Ok(mut p) => bench_rt::Engine::execute(&mut p, entry, args.clone(), budget),
            Err(e) => Execution {
                result: Err(e),
                counts: Default::default(),
            },
        };
        let mut s = seen.borrow_mut();
        let n = s.1.entry(entry.to_string()).or_insert(0);
        *n += 1;
        // The first few of each entry, then every 97th: small, and spread over the run.
        let sampled = *n <= PER_ENTRY / 2 || n.is_multiple_of(97) && s.0.len() < 400;
        if sampled
            && let Ok(p) = bench_eval::Program::new(ck, budget)
            && let Some(sig) = p.signature(entry)
        {
            {
                let js: Option<Vec<Value>> = args
                    .iter()
                    .zip(&sig.params)
                    .map(|(v, (_, ty))| val_to_json(ck, *ty, v).ok())
                    .collect();
                if let Some(js) = js {
                    s.0.push(Value::object([
                        ("entry", Value::string(entry)),
                        ("args", Value::Array(js)),
                        ("steps", Value::Number(budget.steps as f64)),
                        ("depth", Value::Number(f64::from(budget.depth))),
                        ("cells", Value::Number(budget.cells as f64)),
                    ]));
                }
            }
        }
        drop(s);
        run()
    })
}

fn fixture() -> String {
    let optics = format!(
        "{}\n{}",
        read("crates/bench-eval/tests/ports/optics.bench"),
        read("scripts/interp-speed/optics-driver.bench")
    );
    let seen: Seen = Rc::new(RefCell::new((Vec::new(), HashMap::new())));
    let exec = recorder(&seen);
    ports_common::optics_small_functions_are_exact(&exec);
    ports_common::optics_driver_runs_small(&exec);
    ports_common::optics_raw_rays_match_bit_for_bit(&exec);
    ports_common::optics_aimed_rays_match_within_tolerance(&exec);
    let mut cases: Vec<Value> = seen.borrow().0.clone();
    cases.dedup_by(|a, b| canonical(a) == canonical(b));
    let fm = read("scripts/interp-speed/fm.bench");
    let mut out = String::from("{\n  \"format\": 1,\n  \"sources\": {\n");
    out += &format!(
        "    \"optics\": {},\n    \"fm\": {}\n  }},\n  \"cases\": [\n",
        json_str(&optics),
        json_str(&fm)
    );
    let mut lines: Vec<String> = cases
        .iter()
        .map(|c| format!("    {{\"source\": \"optics\", \"case\": {}}}", canonical(c)))
        .collect();
    for (hz, secs) in [(220.0, 0.0005), (440.0, 0.001)] {
        let c = Value::object([
            ("entry", Value::string("voice")),
            (
                "args",
                Value::Array(vec![Value::Number(hz), Value::Number(secs), Value::Number(44100.0)]),
            ),
            ("steps", Value::Number(10_000_000.0)),
            ("depth", Value::Number(372.0)),
            ("cells", Value::Number(10_000_000.0)),
        ]);
        lines.push(format!("    {{\"source\": \"fm\", \"case\": {}}}", canonical(&c)));
    }
    out += &lines.join(",\n");
    out += "\n  ]\n}\n";
    out
}

fn json_str(s: &str) -> String {
    canonical(&Value::string(s))
}

#[test]
fn the_parity_cases_are_current() {
    let text = fixture();
    let path = format!(
        "{}/../bench-wasm-check/tests/golden/cases.json",
        env!("CARGO_MANIFEST_DIR")
    );
    if std::env::var("BLESS_GOLDEN").is_ok() {
        std::fs::create_dir_all(std::path::Path::new(&path).parent().expect("dir")).unwrap();
        std::fs::write(&path, &text).unwrap();
    }
    let want = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        text == want,
        "crates/bench-wasm-check/tests/golden/cases.json is stale or missing; run BLESS_GOLDEN=1 cargo test -p bench-wasm --test parity_cases"
    );
}
