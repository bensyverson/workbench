//! What the open workbench hands the run worker (leaf lQh6js): the files the Run pane's Presets and Tests need (the
//! manifest, the examples, the refusals) travel with a role of their own, and none of them is a module `use` can load.

use std::path::Path;
use wb_core::session_run::SessionRun;
use wb_core::sources::sources_of;
use wb_core::texts::{Doc, Open, PackageDoc, Texts};

fn read_dir(root: &Path, dir: &Path, out: &mut Vec<Doc>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .expect("a dir")
        .map(|e| e.expect("entry").path())
        .collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            read_dir(root, &p, out);
        } else if p.file_name().is_some_and(|n| n != "README.md") {
            out.push(Doc {
                path: p.strip_prefix(root).expect("under root").to_string_lossy().into_owned(),
                bytes: std::fs::read(&p).expect("a file"),
            });
        }
    }
}

fn lens_bench() -> Texts {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/lens-bench");
    let package = |name: &str| {
        let dir = root.join("packages").join(name);
        let mut files = Vec::new();
        read_dir(&dir, &dir, &mut files);
        PackageDoc {
            label: name.into(),
            files,
        }
    };
    Texts::open(Open {
        book: Vec::new(),
        program: Some((
            "lens-bench.bench".into(),
            std::fs::read_to_string(root.join("lens-bench.bench")).expect("the workbench"),
        )),
        packages: vec![package("lensbench"), package("scene")],
    })
}

#[test]
fn the_run_files_carry_the_manifest_the_examples_and_the_refusals() {
    let paths: Vec<String> = lens_bench().run_files().into_iter().map(|f| f.path).collect();
    for p in [
        "wb-package.json",
        "examples/singlet.bench",
        "refusals/nostop.bench",
        "design.bench",
    ] {
        assert!(paths.contains(&format!("lensbench/{p}")), "{p} in {paths:?}");
    }
}

#[test]
fn use_still_loads_modules_alone() {
    let files = lens_bench().run_files();
    let sources = sources_of(&files);
    let listed = format!("{sources:?}");
    assert!(listed.contains("design.bench"), "the modules are sources");
    assert!(!listed.contains("singlet"), "an example is not a module: {listed}");
    assert!(!listed.contains("nostop"), "a refusal is not a module");
    assert!(!listed.contains("wb-package.json"), "the manifest is not data");
}

#[test]
fn the_run_pane_of_lens_bench_lists_its_five_presets_and_its_tests() {
    let t = lens_bench();
    let job = wb_abi::RunJob {
        job: 1,
        name: "lens-bench.bench".into(),
        text: t.entry().expect("a program").model.text.clone(),
        step: 1,
        kind: wb_abi::schema::job_kind::TEXT,
        files: t.run_files(),
        ..wb_abi::RunJob::default()
    };
    let mut s = SessionRun::new();
    s.take(&job, None);
    s.pane_patches();
    let m = s.package_markup();
    assert!(m.contains("Presets") && m.contains("Tests"), "{m}");
    for e in ["singlet", "achromat", "triplet", "sonnar", "double-gauss"] {
        let path = format!("examples/{e}.bench");
        assert!(s.package_preset_node("lensbench", 1, &path).is_some(), "{path} in {m}");
    }
    let mut n = 0;
    while s.has_more() {
        s.continue_work();
        s.pane_patches();
        n += 1;
        assert!(n < 40, "the tests end");
    }
    let m = s.package_markup();
    assert!(m.matches("pass").count() >= 10, "{m}");
}

#[test]
fn opening_a_preset_puts_its_example_in_force_as_the_program() {
    let t = lens_bench();
    let docs = |l: &str| PackageDoc {
        label: l.into(),
        files: (0..t.len())
            .filter_map(|i| t.get(i))
            .filter(|x| x.package.as_deref() == Some(l))
            .map(|x| Doc {
                path: x.path.clone(),
                bytes: x.bytes(),
            })
            .collect(),
    };
    let mut s = wb_core::session::Session::new().with_remote_runs();
    s.init();
    s.load_texts(
        Open {
            book: Vec::new(),
            program: t.entry().map(|e| (e.path.clone(), e.model.text.clone())),
            packages: vec![docs("lensbench"), docs("scene")],
        },
        0.0,
    );
    assert!(s.open_file("lensbench", 1, "examples/singlet.bench", 1.0).is_some());
    let entry = s.texts().entry().expect("a program");
    assert_eq!(entry.path, "examples/singlet.bench");
    let want = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/lens-bench/packages/lensbench/examples/singlet.bench");
    assert_eq!(entry.model.text, std::fs::read_to_string(want).expect("the example"));
}
