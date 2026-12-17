//! The Lens Bench fixture (leaf dzJcwU): `examples/lens-bench/`'s package files, the workbench, and a Program played
//! by its hooks with its state as JSON. `lens_bench.rs` holds the page's tests, `lens_bench_optics.rs` the optics'.

use bench_check::{MemorySources, check};
use bench_eval::{Budget, BuildError, Outcome, Program, json::val_to_json};
use wb_abi::RunFile;
use wb_base::Value;

macro_rules! pkg {
    ($($path:literal),* $(,)?) => {
        &[$(($path, include_str!(concat!("../../../../examples/lens-bench/packages/lensbench/", $path)))),*]
    };
}

/// The package's modules, as its manifest lists them.
pub(crate) const MODULES: &[(&str, &str)] = pkg![
    "design.bench",
    "glass.bench",
    "optics.bench",
    "setup.bench",
    "problems.bench",
    "optimize.bench",
    "aberr.bench",
    "solve.bench",
    "focus.bench",
    "lens.bench",
    "section.bench",
    "readouts.bench",
    "prescription.bench",
    "export.bench",
    "plot.bench",
    "fanplot.bench",
    "spotplot.bench",
    "mtfplot.bench",
    "aberrplot.bench",
    "ui.bench",
];

/// Every other file of the package: the manifest, the five starting designs and the five refusals.
pub(crate) const CASES: &[(&str, &str)] = pkg![
    "wb-package.json",
    "examples/singlet.bench",
    "examples/achromat.bench",
    "examples/triplet.bench",
    "examples/sonnar.bench",
    "examples/double-gauss.bench",
    "refusals/nostop.bench",
    "refusals/curvedstop.bench",
    "refusals/nothickness.bench",
    "refusals/noparam.bench",
    "refusals/toomany.bench",
];

pub(crate) const WORKBENCH: &str = include_str!("../../../../examples/lens-bench/lens-bench.bench");

/// The `scene` package beside the lensbench one — examples/virtual-camera's, which examples/lens-bench's
/// `packages/scene` symlinks to — as its manifest lists its modules.
pub(crate) const SCENE_MODULES: &[(&str, &str)] = &[
    (
        "model.bench",
        include_str!("../../../../examples/lens-bench/packages/scene/model.bench"),
    ),
    (
        "render.bench",
        include_str!("../../../../examples/lens-bench/packages/scene/render.bench"),
    ),
    (
        "scene.bench",
        include_str!("../../../../examples/lens-bench/packages/scene/scene.bench"),
    ),
];

pub(crate) fn case(path: &str) -> &'static str {
    CASES
        .iter()
        .find(|(p, _)| *p == path)
        .map(|(_, t)| *t)
        .expect("a package file")
}

pub(crate) fn sources() -> MemorySources {
    MemorySources::new().with_package_files("lensbench", MODULES)
}

pub(crate) fn run_files() -> Vec<RunFile> {
    let mut files: Vec<RunFile> = MODULES
        .iter()
        .map(|(p, t)| RunFile {
            pkg: 0,
            path: format!("lensbench/{p}"),
            bytes: (*t).into(),
        })
        .collect();
    for (p, t) in SCENE_MODULES {
        files.push(RunFile {
            pkg: 1,
            path: format!("scene/{p}"),
            bytes: (*t).into(),
        });
    }
    files
}

/// A Program over the package: its `init` state, and the state after one `step` with `format` and `waves` picked
/// (JSON lists of the pick records, `[]` for none), each as JSON.
pub(crate) struct Played {
    pub(crate) init: Value,
    pub(crate) stepped: Value,
}

pub(crate) fn play(text: &str, program: &str, format: &str, waves: &str) -> Played {
    play_with(text, program, &[("format", format), ("waves", waves)])
}

/// `play`, with each of `step`'s event inputs named in `picks` given that JSON list and every other one given none.
pub(crate) fn play_with(text: &str, program: &str, picks: &[(&str, &str)]) -> Played {
    let sources = sources();
    let ck = check("t.bench", text, &sources);
    let errors: Vec<String> = ck
        .diagnostics
        .iter()
        .filter(|d| d.diagnostic.severity == wb_base::Severity::Error)
        .map(|d| format!("{} {}", d.diagnostic.code, d.diagnostic.message))
        .collect();
    assert!(errors.is_empty(), "checks: {errors:?}");
    let built = match Program::build(&ck, Budget::default()) {
        Ok(b) => b,
        Err(BuildError::Problems(p)) => panic!("refused: {:?}", p.iter().map(|x| &x.message).collect::<Vec<_>>()),
        Err(BuildError::Run(e)) => panic!("stopped: {e:?}"),
    };
    let mut prog = built.program;
    let p = prog.program_value(program).expect("the Program").clone();
    let hooks = &ck
        .languages
        .iter()
        .find(|l| !l.hooks.is_empty())
        .expect("the language")
        .hooks;
    let init_sig = &hooks.iter().find(|h| h.name == "init").expect("init").sig;
    let step_sig = hooks.iter().find(|h| h.name == "step").expect("step").sig.clone();
    let state_ty = init_sig.ret;
    let st = match prog.hook("init", vec![p.clone()]).expect("init runs").outcome {
        Outcome::Value(v) => v,
        other => panic!("init gave {other:?}"),
    };
    let init = val_to_json(&ck, state_ty, &st).expect("json");
    let mut args = vec![st, p];
    for param in step_sig.params.iter().skip(2) {
        let json = picks.iter().find(|(n, _)| *n == param.name).map_or("[]", |(_, j)| *j);
        let j = wb_base::json::parse(json).expect("json");
        args.push(prog.json_to_val(program, param.ty, &j).expect("a port value"));
    }
    let run = prog.hook("step", args).expect("step runs");
    let stepped = val_to_json(&ck, state_ty, &run.inouts[0]).expect("json");
    Played { init, stepped }
}

pub(crate) fn num(v: &Value, path: &[&str]) -> f64 {
    let mut at = v;
    for k in path {
        at = at.get(k).unwrap_or_else(|| panic!("no {k} in {path:?}"));
    }
    at.as_f64().unwrap_or_else(|| panic!("{path:?} is {at:?}"))
}

pub(crate) fn readout(v: &Value, name: &str) -> f64 {
    num(v, &["solved", "readouts", name])
}

pub(crate) fn notes(v: &Value) -> Vec<String> {
    v.get("solved")
        .and_then(|s| s.get("notes"))
        .and_then(Value::as_array)
        .expect("notes")
        .iter()
        .map(|n| n.get("message").and_then(Value::as_str).unwrap_or("").to_owned())
        .collect()
}

pub(crate) fn close(got: f64, want: f64, what: &str) {
    assert!(
        (got - want).abs() < 1e-6,
        "{what}: {got} against the JS reference's {want}"
    );
}

/// A starting design's text with its sensor diagonal (`none`: the format picked sets it), f-number and object distance replaced.
pub(crate) fn with_params(text: &str, sensor: Option<f64>, fnumber: f64, objdist: f64) -> String {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = if line.contains(".sensor(") {
            format!("  .sensor({})", sensor.map_or("none".to_owned(), |d| format!("{d:?}")))
        } else if line.contains(".fnumber(param(") {
            format!("  .fnumber(param({fnumber:?}, in: 0.7...22.0))")
        } else if line.contains(".objdist(param(") {
            format!("  .objdist(param({objdist:?}, in: 150.0...1000000.0))")
        } else {
            line.to_owned()
        };
        out.push(line);
    }
    out.join("\n") + "\n"
}

/// A Program of the given surfaces, at full frame, f/4, infinity.
pub(crate) fn design(name: &str, surfaces: &str) -> String {
    format!(
        "bench 1\nuse lensbench {{ LensBench }}\npub let {name} = LensBench()\n  .sensor(none)\n  \
         .fnumber(param(4.0, in: 0.7...22.0))\n  .objdist(param(1000000.0, in: 150.0...1000000.0))\n{surfaces}"
    )
}
