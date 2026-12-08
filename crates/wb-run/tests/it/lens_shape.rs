//! A Lens Bench slider's preview edits a param's literal (`sensor`), which changes its build-time
//! value and moves every later span of the workbench file. The design part's hooks, lowered from
//! either text, have one shape (`bench_ir::print_shape`), so the compiled engine's cache finds the
//! module the last text made, and the lowering of the first text carried over to the second
//! (`bench_lir::lower::rebase`) is the second's own lowering, byte for byte.

use bench_check::MemorySources;
use wb_run::{RunOptions, WorkbenchRun};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/lens-bench/");

fn sources() -> MemorySources {
    let mut m = MemorySources::new();
    for pkg in ["lensbench", "scene"] {
        let mut files: Vec<(String, String)> = std::fs::read_dir(format!("{ROOT}packages/{pkg}"))
            .expect("the package")
            .map(|e| e.expect("an entry").path())
            .filter(|p| p.extension().is_some_and(|x| x == "bench"))
            .map(|p| {
                let text = std::fs::read_to_string(&p).expect("a file");
                (p.file_name().expect("a name").to_string_lossy().into_owned(), text)
            })
            .collect();
        files.sort();
        let refs: Vec<(&str, &str)> = files.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
        m = m.with_package_files(pkg, &refs);
    }
    m
}

/// The design part's hooks lowered from `text`, and their names.
fn design_hooks(text: &str) -> (bench_ir::Program, Vec<&'static str>) {
    let m: &'static MemorySources = Box::leak(Box::new(sources()));
    let text: &'static str = Box::leak(text.to_string().into_boxed_str());
    let ck = bench_check::check("lens-bench.bench", text, m);
    assert!(ck.ok(), "{:?}", ck.diagnostics.first());
    let mut built = bench_eval::Program::build(&ck, bench_eval::Budget::default()).expect("builds");
    let composed = wb_workbench::compose(&ck, &mut built.program, "lensBench")
        .record
        .expect("composes");
    drop(built);
    let run = WorkbenchRun::start_source(
        &wb_run::Source::new(m, "lens-bench.bench", text),
        &composed,
        RunOptions::default(),
    )
    .unwrap_or_else(|e| panic!("{e:?}"));
    let part = run.part("design").expect("the design part");
    let names = part.hooks();
    let hooks: Vec<&'static str> = names.iter().map(|h| h.word()).collect();
    (part.hook_call(names[0]).expect("lowers").ir, hooks)
}

#[test]
fn a_sensor_preview_lowers_to_the_shape_and_code_of_the_text_before() {
    let a = std::fs::read_to_string(format!("{ROOT}lens-bench.bench")).expect("the workbench");
    let b = a.replace("param(43.27,", "param(43.2789,");
    assert_ne!(a, b);
    let ((ia, hooks), (ib, _)) = (design_hooks(&a), design_hooks(&b));
    let (sa, sb) = (bench_ir::print_shape(&ia, &hooks), bench_ir::print_shape(&ib, &hooks));
    assert_eq!(sa.text, sb.text, "one shape");
    // The hooks live in the package: the edit moves no span they hold, only the old full print's
    // (the param's initializer and every constant after it in the workbench file).
    assert_eq!(sa.spans, sb.spans);
    let base = 1 << 16;
    let la = bench_lir::lower::lower_at(&ia, &hooks, base).expect("the hooks compile");
    let lb = bench_lir::lower::lower_at(&ib, &hooks, base).expect("the hooks compile");
    assert!(!la.param_immediates, "no build-time value in the code");
    assert_ne!(la.params, lb.params, "the build-time value changed");
    let carried = bench_lir::lower::rebase(&la, &sa.spans, &sb.spans, &ib).expect("carried over");
    assert!(carried == lb, "the carried lowering is the fresh one");
}
