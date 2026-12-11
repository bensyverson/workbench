//! The three trial ports' tests (`tests/ports/*.bench`), written once for any engine: each test
//! takes an `Exec`, the engine that runs a call. `tests/it/ports.rs` runs them on bench-eval; bench-ir's
//! `tests/parity_ports.rs` on both engines at once, which must agree exactly (values, traps and
//! counts) before the answer is compared with the JavaScript original's.
//!
//! The three trial ports (`tests/ports/*.bench`: Lens Bench's optics, the playground's PEG runner and calculator
//! evaluator) run by the interpreter and compared with their JavaScript originals' answers
//! (`tests/golden/ports-*.json`, written by the retired JS parity job).
//!
//! Discrete results are compared exactly. Floats are compared exactly where the original calls no `Math` function that
//! V8 and Bench compute differently (`sqrt` and `sign` are exact in both), and within `TOL` where it does (`sin`, `cos`,
//! `hypot` and `pow`): V8's platform math is not one set of bits, Bench's is canonical fdlibm.
#![allow(dead_code)]

use bench_check::{Checked, DeclInfo, Fails, FieldSig, TyId, TyKind, check_source};
use bench_eval::json::{json_to_val, val_to_json};
use bench_eval::{Budget, Engine, Execution, Outcome, Program, RunError, Val};
use std::collections::HashMap;
use std::rc::Rc;
use wb_base::{OrderedMap, Value, canonical, parse, sha256_hex};

/// Relative to `max(1, |a|, |b|)`. The only inputs that differ are one launch direction's `sin`, `cos` or `hypot`
/// (a few ulps, 1e-15) which the 12-step secant search carries to its answer; 1e-12 leaves two orders of margin over
/// what the corpus shows and still catches a wrong formula, sign or missed case (those are off by 1e-6 or more).
const TOL: f64 = 1e-12;

/// bench-eval's folder, from bench-eval's tests or from another crate's that include this module.
fn eval_dir() -> String {
    format!("{}/../bench-eval", env!("CARGO_MANIFEST_DIR"))
}

/// A golden file, a port's text, and a call's arguments in the goldens' shapes as values: what
/// `examples/walker_speed.rs` times the ports with.
pub fn golden_json(name: &str) -> Value {
    golden(name)
}

pub fn port_text(name: &str) -> String {
    port_source(name)
}

pub fn port_args(ck: &Checked, params: &[(String, TyId)], args: &[Value]) -> Vec<Val> {
    args.iter()
        .zip(params)
        .map(|(a, (pname, ty))| {
            json_to_val(ck, *ty, &reshape(ck, *ty, a, Dir::In)).unwrap_or_else(|e| panic!("{pname}: {e}"))
        })
        .collect()
}

fn golden(name: &str) -> Value {
    let path = format!("{}/tests/golden/{name}", eval_dir());
    parse(&std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))).unwrap()
}

fn port_source(name: &str) -> String {
    let path = format!("{}/tests/ports/{name}", eval_dir());
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// The goldens are the JavaScript originals' shapes: a string-keyed map is an object, a union case
/// is `{"case": <name>, <fields>}`, and `NaN` and `Infinity` are numbers. bench-rt's JSON form
/// writes maps as pairs, a case as `{<name>: {<fields>}}` and those floats as strings, so the
/// tests convert at the edge, by type (`Dir::In` toward bench-rt, `Dir::Out` back).
#[derive(Clone, Copy, PartialEq)]
enum Dir {
    In,
    Out,
}

fn reshape(ck: &Checked, ty: TyId, v: &Value, dir: Dir) -> Value {
    let rs = |t: TyId, v: &Value| reshape(ck, t, v, dir);
    let fields_of = |fields: &[FieldSig], o: &OrderedMap<String, Value>, skip: Option<&str>| {
        let mut out = OrderedMap::new();
        for (k, x) in o.iter() {
            if Some(k.as_str()) == skip {
                continue;
            }
            let t = fields.iter().find(|f| &f.name == k).map_or(ty, |f| f.ty);
            out.insert(k.clone(), rs(t, x));
        }
        out
    };
    match (ck.types.kind(ty), v) {
        (TyKind::Optional(inner), _) => rs(*inner, v),
        (TyKind::Float(_), Value::Number(x)) if dir == Dir::In && !x.is_finite() => Value::string(if x.is_nan() {
            "nan"
        } else if *x > 0.0 {
            "inf"
        } else {
            "-inf"
        }),
        (TyKind::Float(_), Value::String(s)) if dir == Dir::Out => Value::Number(match s.as_str() {
            "nan" => f64::NAN,
            "inf" => f64::INFINITY,
            _ => f64::NEG_INFINITY,
        }),
        (TyKind::List { elem, .. } | TyKind::Set(elem), Value::Array(xs)) => {
            Value::Array(xs.iter().map(|x| rs(*elem, x)).collect())
        }
        (TyKind::Tuple(ts), Value::Array(xs)) => Value::Array(xs.iter().zip(ts).map(|(x, t)| rs(*t, x)).collect()),
        (TyKind::Map(k, vt, _), Value::Object(o)) if dir == Dir::In => Value::Array(
            o.iter()
                .map(|(key, x)| Value::Array(vec![Value::string(key.clone()), rs(*vt, x)]))
                .collect(),
        ),
        (TyKind::Map(k, vt, _), Value::Array(pairs)) => {
            let string_keys = matches!(ck.types.kind(*k), TyKind::String);
            if dir == Dir::Out && string_keys {
                let mut o = OrderedMap::new();
                for p in pairs {
                    let [key, x] = p.as_array().expect("a pair") else {
                        panic!("a pair")
                    };
                    o.insert(key.as_str().expect("a string key").to_string(), rs(*vt, x));
                }
                Value::Object(o)
            } else {
                Value::Array(
                    pairs
                        .iter()
                        .map(|p| match p.as_array() {
                            Some([key, x]) => Value::Array(vec![rs(*k, key), rs(*vt, x)]),
                            _ => p.clone(),
                        })
                        .collect(),
                )
            }
        }
        (TyKind::Record(d), Value::Object(o)) => match ck.decl(*d) {
            Some(DeclInfo::Record { fields }) => Value::Object(fields_of(fields, o, None)),
            _ => v.clone(),
        },
        (TyKind::Union(d), _) => {
            let Some(DeclInfo::Union { cases }) = ck.decl(*d) else {
                return v.clone();
            };
            match (dir, v) {
                (Dir::In, Value::Object(o)) => {
                    let name = o.get("case").and_then(Value::as_str).expect("a case").to_string();
                    let c = cases.iter().find(|c| c.name == name).expect("a case of the union");
                    if c.fields.is_empty() {
                        return Value::string(name);
                    }
                    let mut out = OrderedMap::new();
                    out.insert(name, Value::Object(fields_of(&c.fields, o, Some("case"))));
                    Value::Object(out)
                }
                (Dir::Out, Value::String(name)) => Value::object([("case", Value::string(name.clone()))]),
                (Dir::Out, Value::Object(o)) => {
                    let (name, body) = o.iter().next().expect("one case");
                    let c = cases.iter().find(|c| &c.name == name).expect("a case of the union");
                    let Value::Object(b) = body else { return v.clone() };
                    let mut out = OrderedMap::new();
                    out.insert("case".to_string(), Value::string(name.clone()));
                    for (k, x) in fields_of(&c.fields, b, None).iter() {
                        out.insert(k.clone(), x.clone());
                    }
                    Value::Object(out)
                }
                _ => v.clone(),
            }
        }
        _ => v.clone(),
    }
}

/// The engine a port test runs on: a call of `entry` with `args` under `budget`, on a checked
/// program.
pub type Exec = Rc<dyn Fn(&Checked, Budget, &str, Vec<Val>) -> Execution>;

/// bench-eval, the reference interpreter.
pub fn tree_exec() -> Exec {
    Rc::new(|ck, budget, entry, args| match Program::new(ck, budget) {
        Ok(mut p) => p.execute(entry, args, budget),
        Err(e) => Execution {
            result: Err(e),
            counts: Default::default(),
        },
    })
}

struct Port {
    ck: Checked,
    exec: Exec,
}

impl Port {
    fn new(exec: &Exec, src: &str) -> Port {
        let ck = check_source(src);
        assert!(ck.ok(), "the port does not check: {:?}", ck.diagnostics);
        Port { ck, exec: exec.clone() }
    }

    /// Calls `name` with JSON arguments; the value, or the failure, as JSON.
    fn call(&self, name: &str, args: &[Value]) -> Result<Value, Value> {
        self.call_with(Budget::default(), name, args)
    }

    fn call_with(&self, budget: Budget, name: &str, args: &[Value]) -> Result<Value, Value> {
        self.run(budget, name, args)
            .unwrap_or_else(|trap| panic!("{name} trapped: {trap}"))
    }

    /// Like `call_with`, but a trap is `Err(<code>)`.
    fn run(&self, budget: Budget, name: &str, args: &[Value]) -> Result<Result<Value, Value>, String> {
        let p = Program::new(&self.ck, budget).unwrap();
        let sig = p.signature(name).unwrap_or_else(|| panic!("no function {name}"));
        let vals = args
            .iter()
            .zip(&sig.params)
            .map(|(a, (pname, ty))| {
                json_to_val(&self.ck, *ty, &reshape(&self.ck, *ty, a, Dir::In))
                    .unwrap_or_else(|e| panic!("{name}({pname}): {e}"))
            })
            .collect();
        match (self.exec)(&self.ck, budget, name, vals).result {
            Ok(Outcome::Value(v)) => Ok(Ok(reshape(
                &self.ck,
                sig.ret,
                &val_to_json(&self.ck, sig.ret, &v).unwrap(),
                Dir::Out,
            ))),
            Ok(Outcome::Failed(v)) => Ok(Err(match sig.fails {
                Fails::Of(t) => reshape(&self.ck, t, &val_to_json(&self.ck, t, &v).unwrap(), Dir::Out),
                _ => Value::string(v.show()),
            })),
            Err(RunError::Trap(t)) => Err(t.kind.code().to_string()),
            Err(e) => panic!("{name}: {e:?}"),
        }
    }
}

fn get<'a>(v: &'a Value, key: &str) -> &'a Value {
    v.get(key).unwrap_or_else(|| panic!("no `{key}` in {}", canonical(v)))
}

fn num(v: &Value) -> f64 {
    v.as_f64().unwrap_or_else(|| panic!("not a number: {}", canonical(v)))
}

fn n(x: f64) -> Value {
    Value::Number(x)
}

/// A golden's flat number list.
fn words(s: &str) -> Vec<f64> {
    s.split_whitespace()
        .map(|w| match w {
            "nan" => f64::NAN,
            "inf" => f64::INFINITY,
            "-inf" => f64::NEG_INFINITY,
            w => w.parse().unwrap_or_else(|_| panic!("number {w}")),
        })
        .collect()
}

fn flat_of(v: &Value, out: &mut Vec<f64>) {
    match v {
        Value::Number(x) => out.push(*x),
        Value::Bool(b) => out.push(f64::from(u8::from(*b))),
        Value::Array(a) => a.iter().for_each(|x| flat_of(x, out)),
        Value::Object(_) => panic!("flat_of an object"),
        _ => {}
    }
}

/// How far apart two number lists are: `None` if they differ in length or in a way past `tol` (0 means every bit,
/// with all NaNs equal), else the largest relative difference.
fn compare(want: &[f64], got: &[f64], tol: f64) -> Option<f64> {
    if want.len() != got.len() {
        return None;
    }
    let mut worst = 0.0f64;
    for (a, b) in want.iter().zip(got) {
        if a.is_nan() && b.is_nan() || a.to_bits() == b.to_bits() {
            continue;
        }
        if tol == 0.0 || a.is_nan() || b.is_nan() || a.is_infinite() || b.is_infinite() {
            return None;
        }
        let rel = (a - b).abs() / a.abs().max(b.abs()).max(1.0);
        if rel > tol {
            return None;
        }
        worst = worst.max(rel);
    }
    Some(worst)
}

// ------------------------------------------------------------------ optics

struct Optics {
    port: Port,
    g: Value,
}

impl Optics {
    fn new(exec: &Exec) -> Optics {
        Optics {
            port: Port::new(exec, &port_source("optics.bench")),
            g: golden("ports-optics.json"),
        }
    }
    fn sys(&self, key: &str) -> &Value {
        get(get(&self.g, "systems"), key)
    }
    fn cases(&self, key: &str) -> &[Value] {
        get(&self.g, key).as_array().unwrap()
    }
    fn catalog_json(&self) -> Value {
        Value::object(self.cases("catalog").iter().map(|row| {
            let r = row.as_array().unwrap();
            let f = |i: usize| match &r[i] {
                Value::String(s) => n(words(s)[0]),
                other => other.clone(),
            };
            (
                r[0].as_str().unwrap().to_string(),
                Value::object([("name", r[1].clone()), ("nd", f(2)), ("vd", f(3))]),
            )
        }))
    }
}

/// A trace result as the golden's numbers: kind, `at`, the final ray and its plane crossing, the points.
fn flat_trace(o: &Optics, t: &Value, z_plane: f64) -> Vec<f64> {
    let mut xs = Vec::new();
    if matches!(t, Value::Null) {
        return vec![-1.0];
    }
    let kind = get(t, "case").as_str().unwrap();
    xs.push(match kind {
        "missed" => 0.0,
        "reflected" => 1.0,
        "blocked" => 2.0,
        _ => 3.0,
    });
    xs.push(t.get("at").map_or(-1.0, num));
    if kind == "through" {
        let ray = get(t, "ray");
        flat_of(get(ray, "p"), &mut xs);
        flat_of(get(ray, "d"), &mut xs);
        let at = o.port.call("atPlane", &[ray.clone(), n(z_plane)]).unwrap();
        flat_of(&at, &mut xs);
    }
    let pts = get(t, "pts").as_array().unwrap();
    xs.push(pts.len() as f64);
    flat_of(get(t, "pts"), &mut xs);
    xs
}

fn assert_exact(what: &str, i: usize, want: &[f64], got: &[f64]) {
    assert!(
        compare(want, got, 0.0).is_some(),
        "{what} #{i} differs from the JS original\n want {want:?}\n got  {got:?}"
    );
}

pub fn optics_small_functions_are_exact(exec: &Exec) {
    let o = Optics::new(exec);
    for c in o.cases("sag") {
        let got = o.port.call("sag", &[get(c, "r").clone(), get(c, "y").clone()]).unwrap();
        assert_exact("sag", 0, &words(get(c, "want").as_str().unwrap()), &[num(&got)]);
    }
    for c in o.cases("indices") {
        let got = o
            .port
            .call("indices", &[get(c, "nd").clone(), get(c, "vd").clone()])
            .unwrap();
        let mut xs = Vec::new();
        flat_of(&got, &mut xs);
        assert_exact("indices", 0, &words(get(c, "want").as_str().unwrap()), &xs);
    }
    for c in o.cases("codeIndex") {
        let got = o.port.call("codeIndex", &[get(c, "code").clone()]).unwrap();
        assert_exact(
            "codeIndex",
            0,
            &words(get(c, "want").as_str().unwrap()),
            &[num(get(&got, "nd")), num(get(&got, "vd"))],
        );
    }
}

pub fn optics_catalog_matches(exec: &Exec) {
    let o = Optics::new(exec);
    let text = get(&o.g, "catalogText").clone();
    let got = o.port.call("parseCatalog", &[text]).unwrap();
    let want = o.catalog_json();
    let (Value::Object(got), Value::Object(want)) = (&got, &want) else {
        panic!()
    };
    assert_eq!(got.len(), want.len());
    for (code, w) in want.iter() {
        let g = got.get(code).unwrap_or_else(|| panic!("no entry {code}"));
        assert_eq!(get(g, "name"), get(w, "name"), "{code}");
        for f in ["nd", "vd"] {
            assert_eq!(num(get(g, f)).to_bits(), num(get(w, f)).to_bits(), "{code} {f}");
        }
    }
}

pub fn optics_systems_and_problems_match(exec: &Exec) {
    let o = Optics::new(exec);
    for c in o.cases("lenses") {
        let name = get(c, "name").as_str().unwrap();
        let surfaces = get(c, "surfaces").clone();
        let sys = o
            .port
            .call("buildSystem", &[surfaces.clone(), o.catalog_json()])
            .unwrap();
        let rows = get(&sys, "surf").as_array().unwrap();
        let mut xs = Vec::new();
        for r in rows {
            for f in ["z", "r", "c", "semi"] {
                xs.push(num(get(r, f)));
            }
            flat_of(get(r, "n"), &mut xs);
            for f in ["nd", "vd", "t"] {
                xs.push(num(get(r, f)));
            }
        }
        // The golden's rows are z r c semi n0 n1 n2 nd vd stop t; drop `stop` (a bool) from the golden's list.
        let want: Vec<f64> = words(get(c, "surf").as_str().unwrap())
            .chunks(11)
            .flat_map(|ch| ch[..9].iter().chain(&ch[10..]).copied().collect::<Vec<_>>())
            .collect();
        assert_exact(name, 0, &want, &xs);
        let stops: Vec<f64> = rows
            .iter()
            .map(|r| f64::from(get(r, "stop") == &Value::Bool(true)))
            .collect();
        let want_stops: Vec<f64> = words(get(c, "surf").as_str().unwrap())
            .chunks(11)
            .map(|ch| ch[9])
            .collect();
        assert_eq!(stops, want_stops, "{name} stops");
        assert_eq!(num(get(&sys, "stopI")), num(get(c, "stopI")), "{name} stopI");
        assert_eq!(get(&sys, "errors"), get(c, "errors"), "{name} errors");
        let glass: Vec<Value> = rows.iter().map(|r| get(r, "glass").clone()).collect();
        assert_eq!(Value::Array(glass), *get(c, "glass"), "{name} glass");
        let problems = o.port.call("geometryProblems", &[surfaces]).unwrap();
        let got: Vec<Value> = problems
            .as_array()
            .unwrap()
            .iter()
            .map(|p| Value::Array(vec![get(p, "index").clone(), get(p, "message").clone()]))
            .collect();
        assert_eq!(Value::Array(got), *get(c, "problems"), "{name} problems");
    }
}

pub fn optics_first_order_is_exact(exec: &Exec) {
    let o = Optics::new(exec);
    let cases = o.cases("firstOrder");
    assert!(cases.len() >= 10);
    for (i, c) in cases.iter().enumerate() {
        let sys = o.sys(get(c, "sys").as_str().unwrap()).clone();
        let got = o.port.call("firstOrder", &[sys, get(c, "objDist").clone()]).unwrap();
        let mut xs = Vec::new();
        for f in ["ok", "efl", "imgZ", "infZ", "ys", "mag", "lastZ"] {
            flat_of(get(&got, f), &mut xs);
        }
        assert_exact("firstOrder", i, &words(get(c, "want").as_str().unwrap()), &xs);
    }
}

/// The timing driver's entries (`scripts/interp-speed/optics-driver.bench`, appended to the port) at
/// small sizes, on the first few systems of the corpus: what the speed leaf times, run on `exec` so
/// a second engine is held to bench-eval on it.
pub fn optics_driver_runs_small(exec: &Exec) {
    let path = format!("{}/../../scripts/interp-speed/optics-driver.bench", eval_dir());
    let driver = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let port = Port::new(exec, &format!("{}\n{driver}", port_source("optics.bench")));
    let g = golden("ports-optics.json");
    let aimed = get(&g, "aimed").as_array().unwrap();
    let mut seen: Vec<String> = Vec::new();
    for c in aimed {
        let name = get(c, "sys").as_str().unwrap().to_string();
        if seen.contains(&name) || seen.len() >= 4 {
            continue;
        }
        seen.push(name.clone());
        let sys = get(get(&g, "systems"), &name).clone();
        let z = get(c, "zImg").clone();
        for (n_rays, theta) in [(3.0, 0.0), (5.0, 0.1)] {
            port.call("spotWork", &[sys.clone(), n(n_rays), n(theta), z.clone()])
                .unwrap();
            port.call("rawWork", &[sys.clone(), n(n_rays + 2.0), n(theta / 2.0), z.clone()])
                .unwrap();
        }
    }
    assert!(!seen.is_empty());
}

fn raw_trace(o: &Optics, c: &Value) -> Vec<f64> {
    let sys = o.sys(get(c, "sys").as_str().unwrap()).clone();
    let r = words(
        &get(c, "ray")
            .as_array()
            .unwrap()
            .iter()
            .map(|x| format!("{} ", num(x)))
            .collect::<String>(),
    );
    let ray = Value::object([
        ("p", Value::Array(r[..3].iter().map(|x| n(*x)).collect())),
        ("d", Value::Array(r[3..].iter().map(|x| n(*x)).collect())),
    ]);
    let t = o
        .port
        .call(
            "traceRay",
            &[
                sys,
                get(c, "w").clone(),
                ray,
                get(c, "upTo").clone(),
                get(c, "noClip").clone(),
            ],
        )
        .unwrap();
    flat_trace(o, &t, 0.0)
}

fn aimed_trace(o: &Optics, c: &Value) -> Vec<f64> {
    let sys = o.sys(get(c, "sys").as_str().unwrap()).clone();
    let cfg = get(c, "cfg");
    let field = if num(get(cfg, "dist")) == 0.0 {
        Value::object([
            ("case", Value::string("infinite")),
            ("theta", get(cfg, "theta").clone()),
        ])
    } else {
        Value::object([
            ("case", Value::string("finite")),
            ("dist", get(cfg, "dist").clone()),
            ("height", get(cfg, "height").clone()),
        ])
    };
    let args = [
        sys,
        get(c, "w").clone(),
        field,
        get(c, "px").clone(),
        get(c, "py").clone(),
    ];
    let t = o.port.call("aimedRay", &args).unwrap();
    flat_trace(o, &t, num(get(c, "zImg")))
}

pub fn optics_raw_rays_match_bit_for_bit(exec: &Exec) {
    let o = Optics::new(exec);
    let cases = o.cases("raw");
    assert!(cases.len() >= 1000, "{} rays", cases.len());
    let mut kinds = [0usize; 4];
    for (i, c) in cases.iter().enumerate() {
        let got = raw_trace(&o, c);
        let want = words(get(c, "want").as_str().unwrap());
        assert_exact("raw ray", i, &want, &got);
        kinds[got[0] as usize] += 1;
    }
    // The corpus reaches every kind of result.
    assert!(kinds.iter().all(|k| *k >= 10), "kinds {kinds:?}");
}

/// Every aimed ray and raw ray's Bench result, as bits: the hash a wasm run of the same program must reproduce.
fn native_hash(o: &Optics) -> (String, usize, f64, usize) {
    let mut text = String::new();
    let (mut worst, mut exact, mut total) = (0.0f64, 0usize, 0usize);
    let aimed = o.cases("aimed");
    for (i, c) in aimed.iter().enumerate() {
        let got = aimed_trace(o, c);
        let want = words(get(c, "want").as_str().unwrap());
        let rel = compare(&want, &got, TOL).unwrap_or_else(|| {
            panic!(
                "aimed ray #{i} ({}) differs from the JS original\n want {want:?}\n got  {got:?}",
                canonical(c)
            )
        });
        worst = worst.max(rel);
        total += 1;
        exact += usize::from(rel == 0.0);
        for x in &got {
            text.push_str(&format!("{:016x} ", x.to_bits()));
        }
        text.push('\n');
    }
    for c in o.cases("raw") {
        for x in raw_trace(o, c) {
            text.push_str(&format!("{:016x} ", x.to_bits()));
        }
        text.push('\n');
    }
    (sha256_hex(text.as_bytes()), total, worst, exact)
}

pub fn optics_aimed_rays_match_within_tolerance(exec: &Exec) {
    let o = Optics::new(exec);
    let (hash, total, worst, exact) = native_hash(&o);
    assert!(total >= 1000, "{total} aimed rays");
    eprintln!("aimed rays: {total}, {exact} bit-identical to V8's, largest relative difference {worst:e}");
    // The hash of Bench's own bits: a wasm build of the program must give the same text. Regenerate with
    // WB_WRITE_GOLDEN=1 after a deliberate change to the port or to bench-math.
    let path = format!("{}/tests/golden/ports-optics-native.json", eval_dir());
    let text = format!(
        "{{\"rays\": {}, \"sha256\": \"{hash}\"}}\n",
        total + o.cases("raw").len()
    );
    if std::env::var("WB_WRITE_GOLDEN").is_ok() {
        std::fs::write(&path, &text).unwrap();
    }
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        text,
        "Bench's own results changed"
    );
}

// ------------------------------------------------------------------ PEG

struct Peg {
    port: Port,
    cases: Vec<Value>,
    grammars: HashMap<String, Value>,
}

const DRIVER: &str = "\npub fn analyzeParse(g: Grammar, text: String) -> Analysis {\n  var out = Analysis()\n  parseInto(g, text, &out)\n  return out\n}\n";

impl Peg {
    fn new(exec: &Exec) -> Peg {
        let g = golden("ports-peg.json");
        let cases = g.as_array().unwrap().to_vec();
        let mut grammars = HashMap::new();
        for c in &cases {
            if let Some(gr) = c.get("g") {
                grammars.insert(get(c, "grammar").as_str().unwrap().to_string(), gr.clone());
            }
        }
        Peg {
            port: Port::new(exec, &(port_source("peg.bench") + DRIVER)),
            cases,
            grammars,
        }
    }
}

fn stats_of(counts: &Value) -> Value {
    get(counts, "stats").clone()
}

pub fn peg_trees_and_failures_match(exec: &Exec) {
    let p = Peg::new(exec);
    let (mut parsed, mut syntax, mut gave_up) = (0, 0, 0);
    for (i, c) in p.cases.iter().enumerate() {
        let name = format!(
            "case #{i} ({} on {:?})",
            get(c, "grammar").as_str().unwrap(),
            get(c, "text").as_str().unwrap()
        );
        let g = &p.grammars[get(c, "grammar").as_str().unwrap()];
        let want = get(c, "want");
        let args = [g.clone(), get(c, "text").clone(), get(c, "budget").clone()];
        let got = p.port.call("runParse", &args);
        let counts = match (&got, want.get("tree"), want.get("gaveUp")) {
            (Ok(v), Some(tree), _) => {
                parsed += 1;
                assert_eq!(canonical(get(v, "tree")), canonical(tree), "{name}: tree");
                get(v, "counts")
            }
            (Err(f), _, Some(reason)) => {
                gave_up += 1;
                assert_eq!(get(f, "case").as_str(), Some("gaveUp"), "{name}");
                assert_eq!(get(f, "reason"), reason, "{name}");
                get(f, "counts")
            }
            (Err(f), _, None) => {
                syntax += 1;
                assert_eq!(get(f, "case").as_str(), Some("syntax"), "{name}");
                for (a, b) in [
                    ("index", "index"),
                    ("message", "message"),
                    ("expected", "expected"),
                    ("found", "found"),
                ] {
                    assert_eq!(get(f, a), get(want, b), "{name}: {a}");
                }
                get(f, "counts")
            }
            (got, ..) => panic!("{name}: {got:?}"),
        };
        assert_eq!(get(counts, "steps"), get(want, "steps"), "{name}: steps");
        assert_eq!(get(counts, "memoHits"), get(want, "memoHits"), "{name}: memoHits");
        assert_eq!(
            canonical(&stats_of(counts)),
            canonical(get(want, "stats")),
            "{name}: stats"
        );

        // parseInto, for the cases that ran under analyze's own budget.
        if num(get(c, "budget")) == 3_000_000.0 {
            let out = p
                .port
                .call("analyzeParse", &[g.clone(), get(c, "text").clone()])
                .unwrap();
            assert_eq!(get(&out, "grammarOk"), &Value::Bool(true), "{name}");
            assert_eq!(get(&out, "steps"), get(want, "steps"), "{name}: out.steps");
            if want.get("tree").is_some() {
                assert_eq!(get(&out, "parsed"), &Value::Bool(true), "{name}");
            } else {
                assert_eq!(get(&out, "parsed"), &Value::Bool(false), "{name}");
                let a = get(want, "analysis");
                for (field, key) in [
                    ("errorIndex", "index"),
                    ("errorMessage", "message"),
                    ("errorFound", "found"),
                    ("expected", "expected"),
                ] {
                    assert_eq!(get(&out, field), get(want, key), "{name}: {field}");
                }
                for field in ["errorLine", "errorColumn", "errorLineText", "errorCaret"] {
                    assert_eq!(get(&out, field), get(a, field), "{name}: {field}");
                }
            }
        }
    }
    assert!(
        parsed >= 20 && syntax >= 20 && gave_up >= 5,
        "{parsed} parsed, {syntax} syntax errors, {gave_up} gave up"
    );
}

// ------------------------------------------------------------------ calculator

pub fn calc_results_match(exec: &Exec) {
    let budget = Budget {
        depth: 2_400,
        cells: 4_000_000_000,
        ..Budget::default()
    };
    // Every case matches, the runaway recursion included: the program's own call limit ends it
    // with its message, well inside the depth budget, on the stack that budget needs (an engine
    // call owns its stack).
    let port = Port::new(exec, &port_source("calc.bench"));
    let cases = golden("ports-calc.json");
    let cases = cases.as_array().unwrap();
    let (mut ok, mut bad) = (0, 0);
    for (i, c) in cases.iter().enumerate() {
        let text = get(c, "text").clone();
        let name = format!("case #{i} {text:?}");
        let want = get(c, "want");
        let got = port
            .run(budget, "evaluateCalc", &[get(c, "tree").clone(), text])
            .unwrap_or_else(|trap| panic!("{name}: trapped {trap}"))
            .unwrap();
        assert_eq!(get(&got, "ok"), get(want, "ok"), "{name}: ok");
        if get(want, "ok") == &Value::Bool(true) {
            ok += 1;
            assert_eq!(get(&got, "value"), get(want, "value"), "{name}: value");
        } else {
            bad += 1;
            assert_eq!(get(&got, "message"), get(want, "message"), "{name}: message");
        }
        let lines: Vec<Value> = get(&got, "lines")
            .as_array()
            .unwrap()
            .iter()
            .filter(|l| get(l, "kind").as_str() == Some("value"))
            .map(|l| get(l, "text").clone())
            .collect();
        assert_eq!(Value::Array(lines), *get(want, "lines"), "{name}: lines");
    }
    assert_eq!(ok + bad, 57);
    assert_eq!(cases.len(), 57);
    assert!(ok >= 25 && bad >= 20, "{ok} ok, {bad} not");
}

/// The default 3,000,000-step budget running out on a 2,000,000-character text (the JS golden's counts, message and stats).
pub fn peg_default_budget_gives_up_like_the_original(exec: &Exec) {
    let big = golden("ports-peg-big.json");
    let g = parse(
        r#"{"start": "S", "rules": {
            "S": {"line": 1, "e": {"case": "seq", "a": [
                {"case": "rep", "e": {"case": "ref", "n": "Item"}, "min": 0, "max": null},
                {"case": "not", "e": {"case": "any"}}]}},
            "Item": {"line": 2, "e": {"case": "lit", "s": "x"}}}}"#,
    )
    .unwrap();
    let port = Port::new(exec, &port_source("peg.bench"));
    let text = Value::string("x".repeat(num(get(&big, "n")) as usize));
    let budget = Budget {
        steps: 1_000_000_000,
        cells: 4_000_000_000,
        ..Budget::default()
    };
    let got = port
        .run(budget, "runParse", &[g, text, n(3_000_000.0)])
        .unwrap()
        .unwrap_err();
    assert_eq!(get(&got, "reason"), get(&big, "gaveUp"));
    let counts = get(&got, "counts");
    assert_eq!(get(counts, "steps"), get(&big, "steps"));
    assert_eq!(get(counts, "memoHits"), get(&big, "memoHits"));
    assert_eq!(canonical(get(counts, "stats")), canonical(get(&big, "stats")));
}
