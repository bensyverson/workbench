//! `rank`: how often each gallery Program crosses the primitive bridge per step. Each workbench of
//! `examples/gallery/gallery.json` is opened and run headless as `wb play` does; before every instant
//! each part's `step` is lowered as wb-run's `hook_call` gives it (its state, `p` and next ports) and
//! run once on `LirEngine`, whose `bridge_calls()` counts the primitives it handed to bench-rt.
//! The run itself goes on, untouched, on the tree walker.

#[path = "../../../crates/wb-cli/src/disk_packages.rs"]
#[allow(dead_code)] // wb-cli's file, whole: it has methods this rank does not call
mod disk_packages;

use bench_check::{PackageNote, SourceProvider};
use bench_eval::{Budget, Program};
use bench_lir::lower::LirEngine;
use bench_rt::Engine;
use disk_packages::DiskPackages;
use std::collections::BTreeMap;
use std::path::Path;
use wb_run::{HookName, RunOptions, Seconds, WorkbenchRun};
use wb_workbench::{compose, workbenches};

/// The disk behind a check: `wb`'s own provider, restated (wb-cli's `DiskHost` is in a binary).
#[derive(Default)]
struct Disk {
    packages: DiskPackages,
}

impl SourceProvider for Disk {
    fn file(&self, path: &str) -> Option<String> {
        std::fs::read_to_string(Path::new(path)).ok()
    }
    fn package(&self, _name: &str) -> Option<String> {
        None
    }
    fn package_paths(&self, name: &str) -> Option<Vec<String>> {
        self.packages.get(name).map(|p| p.modules.clone())
    }
    fn package_file(&self, name: &str, path: &str) -> Option<String> {
        self.packages.get(name)?.module(path)
    }
    fn package_notes(&self, name: &str) -> Vec<PackageNote> {
        self.packages.notes(name)
    }
    fn data_file(&self, package: Option<&str>, path: &str) -> Option<&[u8]> {
        match package {
            Some(name) => self.packages.get(name)?.file(path),
            None => {
                if !self.packages.holds(Path::new(path)) {
                    return None;
                }
                std::fs::read(path).ok().map(|b| &*Box::leak(b.into_boxed_slice()))
            }
        }
    }
    fn data_glob(&self, package: Option<&str>, pattern: &str) -> Option<Vec<String>> {
        if let Some(name) = package {
            let mut found: Vec<String> = self
                .packages
                .get(name)?
                .paths()
                .filter(|p| bench_check::glob_stem(pattern, p).is_some())
                .map(String::from)
                .collect();
            found.sort();
            return Some(found);
        }
        let dir = pattern.rfind('/').map_or("", |i| &pattern[..i]);
        let folder = Path::new(if dir.is_empty() { "." } else { dir });
        let mut found: Vec<String> = std::fs::read_dir(folder).ok().map(|rd| {
            rd.filter_map(|e| e.ok())
                .filter_map(|e| e.file_name().into_string().ok())
                .map(|n| if dir.is_empty() { n } else { format!("{dir}/{n}") })
                .collect()
        })?;
        found.retain(|p| bench_check::glob_stem(pattern, p).is_some());
        found.sort();
        Some(found)
    }
}

/// `"path": "<value>"` of each entry of the gallery manifest, with its `"name"`.
fn manifest(text: &str) -> Vec<(String, String)> {
    let field = |entry: &str, key: &str| -> Option<String> {
        let at = entry.find(&format!("\"{key}\": \""))? + key.len() + 5;
        let rest = &entry[at..];
        Some(rest[..rest.find('"')?].to_string())
    };
    text.split('{')
        .skip(1)
        .filter_map(|e| Some((field(e, "name")?, field(e, "path")?)))
        .collect()
}

#[derive(Default)]
struct Tally {
    /// Steps measured, parts that are not compiled (with why), steps with at least one bridged call.
    steps: usize,
    steps_bridging: usize,
    refused: BTreeMap<String, usize>,
    calls: BTreeMap<String, u64>,
    /// Every primitive the part's hooks could bridge (the lowered table), measured or not.
    table: BTreeMap<String, ()>,
}

/// `rank [<steps per part>]`
pub fn rank(max_instants: usize) -> Result<(), String> {
    let root = crate::programs::repo();
    let gallery = root.join("examples/gallery/gallery.json");
    let text = std::fs::read_to_string(&gallery).map_err(|e| format!("{}: {e}", gallery.display()))?;
    let mut all: BTreeMap<String, Tally> = BTreeMap::new();
    for (name, rel) in manifest(&text) {
        let path = root.join(&rel).display().to_string();
        let tally = all.entry(name.clone()).or_default();
        if let Err(e) = rank_one(&path, max_instants, tally) {
            println!("{name}: not measured: {e}");
        }
    }
    println!(
        "| Program | steps measured | steps that bridged | bridged calls | per step | primitives crossed (calls) | in the hooks' table, never crossed |"
    );
    println!("|---|---|---|---|---|---|---|");
    let mut grand: BTreeMap<String, u64> = BTreeMap::new();
    let mut grand_steps = 0usize;
    for (name, t) in &all {
        let total: u64 = t.calls.values().sum();
        let mut by: Vec<(&String, &u64)> = t.calls.iter().collect();
        by.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
        let crossed = by
            .iter()
            .map(|(k, v)| format!("{k} {v}"))
            .collect::<Vec<_>>()
            .join(", ");
        let never: Vec<&str> = t
            .table
            .keys()
            .filter(|k| !t.calls.contains_key(*k))
            .map(String::as_str)
            .collect();
        println!(
            "| {name} | {} | {} | {total} | {:.2} | {} | {} |",
            t.steps,
            t.steps_bridging,
            if t.steps == 0 {
                0.0
            } else {
                total as f64 / t.steps as f64
            },
            if crossed.is_empty() { "none".into() } else { crossed },
            if never.is_empty() {
                "none".into()
            } else {
                never.join(", ")
            },
        );
        for (k, v) in &t.calls {
            *grand.entry(k.clone()).or_default() += v;
        }
        grand_steps += t.steps;
        for (why, n) in &t.refused {
            println!("  {name}: {n} part-steps not run on the LIR: {why}");
        }
    }
    let mut by: Vec<(&String, &u64)> = grand.iter().collect();
    by.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    println!("\nRank, all gallery Programs together ({grand_steps} measured part-steps):");
    println!(
        "| rank | primitive | calls | most calls a step, in the Program that crosses it most | Programs that cross it |"
    );
    println!("|---|---|---|---|---|");
    for (i, (k, v)) in by.iter().enumerate() {
        let who: Vec<&str> = all
            .iter()
            .filter(|(_, t)| t.calls.contains_key(*k))
            .map(|(n, _)| n.as_str())
            .collect();
        let rate = all
            .values()
            .filter(|t| t.steps > 0)
            .filter_map(|t| t.calls.get(*k).map(|c| *c as f64 / t.steps as f64))
            .fold(0.0, f64::max);
        println!("| {} | `{k}` | {v} | {rate:.1} | {} |", i + 1, who.join(", "));
    }
    Ok(())
}

/// One `step` of `part` as the run would make it next, on `LirEngine`: what it bridged.
fn measure(part: &wb_run::Run, key: &str, tally: &mut Tally, tabled: &mut Vec<String>) {
    let Ok(call) = part.hook_call(HookName::Step) else {
        return;
    };
    match LirEngine::new(&call.ir, &[call.entry]) {
        Err(nc) => *tally.refused.entry(nc.form.clone()).or_default() += 1,
        Ok(mut eng) => {
            let _ = eng.execute(call.entry, call.args, call.budget);
            tally.steps += 1;
            let mut any = false;
            for (k, v) in eng.bridge_calls() {
                if v > 0 {
                    any = true;
                    *tally.calls.entry(k).or_default() += v;
                }
            }
            tally.steps_bridging += usize::from(any);
            if !tabled.iter().any(|n| n == key) {
                tabled.push(key.to_string());
                let words: Vec<&str> = part.hooks().iter().map(|h| h.word()).collect();
                if let Ok(l) = bench_lir::lower::lower(&call.ir, &words) {
                    for e in &l.prims {
                        tally.table.insert(e.name.clone(), ());
                    }
                }
            }
        }
    }
}

fn rank_one(path: &str, max_instants: usize, tally: &mut Tally) -> Result<(), String> {
    let disk = Disk::default();
    disk.packages.set_entry(path);
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let checked = bench_check::check(path, &text, &disk);
    if !checked.ok() {
        return Err(format!("does not check: {:?}", checked.diagnostics));
    }
    let mut built = Program::build(&checked, Budget::default()).map_err(|e| format!("does not build: {e:?}"))?;
    let mut tabled: Vec<String> = Vec::new();
    let names = workbenches(&checked, &built.program);
    if let Some(wb) = names.first() {
        let composition = compose(&checked, &mut built.program, wb);
        let Some(record) = composition.record else {
            return Err(format!("does not compose: {:?}", composition.diagnostics));
        };
        let mut run = WorkbenchRun::start(&checked, &record, RunOptions::default()).map_err(|e| format!("{e:?}"))?;
        let parts: Vec<String> = run.part_names().to_vec();
        for pn in &parts {
            if let Some(p) = run.part(pn) {
                let ports: Vec<String> = p.ports().iter().map(|q| format!("{}:{:?}", q.name, q.kind)).collect();
                println!(
                    "  part {pn}: clock {:?}; ports {}; params {}",
                    p.clock(),
                    ports.join("; "),
                    p.params().len()
                );
            }
        }
        stimulate_workbench(&mut run, &parts)?;
        let mut n = 0;
        while n < max_instants && run.next_instant().is_some() {
            for pn in &parts {
                if let Some(part) = run.part(pn) {
                    measure(part, pn, tally, &mut tabled);
                }
            }
            run.step();
            n += 1;
        }
        return Ok(());
    }
    // a file of Programs: each run alone, idle
    for name in built.program.programs() {
        let mut run =
            wb_run::Run::start(&checked, &name, RunOptions::default()).map_err(|e| format!("{name}: {e:?}"))?;
        let ports: Vec<String> = run.ports().iter().map(|p| format!("{}:{:?}", p.name, p.kind)).collect();
        let params: Vec<String> = run
            .params()
            .iter()
            .map(|p| format!("{}{:?}", p.name, p.range))
            .collect();
        println!(
            "  {name}: clock {:?}; ports {}; params {}",
            run.clock(),
            ports.join("; "),
            params.join(", ")
        );
        stimulate_program(&mut run)?;
        let mut n = 0;
        while n < max_instants && run.next_instant().is_some() {
            measure(&run, &name, tally, &mut tabled);
            if !matches!(run.step(), Ok(Some(_))) {
                break;
            }
            n += 1;
        }
    }
    Ok(())
}

fn at(ms: i64) -> Seconds {
    Seconds::new(ms, 1000).unwrap_or(Seconds::ZERO)
}

fn json(text: &str) -> Result<wb_base::Value, String> {
    wb_base::parse(text).map_err(|e| format!("{text}: {e:?}"))
}

/// Each param of a part moved through three values of its range, at 50, 100 and 150 ms.
fn param_inputs(part: &wb_run::Run, prefix: &str) -> Vec<wb_run::Input> {
    let mut v = Vec::new();
    for p in part.params() {
        let Some((lo, hi)) = p.range else { continue };
        for (k, f) in [0.2, 0.5, 0.8].into_iter().enumerate() {
            let x = lo + (hi - lo) * f;
            let x = if p.int { x.round() } else { x };
            v.push(wb_run::Input::param(
                at(50 * (k as i64 + 1)),
                &format!("{prefix}{}", p.name),
                wb_base::Value::Number(x),
            ));
        }
    }
    v
}

/// What a person does: a chord on the keyboard, a language picked, sliders moved.
fn stimulate_program(run: &mut wb_run::Run) -> Result<(), String> {
    let mut inputs = param_inputs(run, "");
    if run.ports().iter().any(|p| p.name == "keys") {
        for (ms, index) in [(20, 60), (30, 64), (40, 67), (120, 72)] {
            let on = json(&format!(r#"{{"index": {index}, "on": true, "velocity": 0.8}}"#))?;
            inputs.push(wb_run::Input::event(at(ms), "keys", on));
        }
        for (ms, index) in [(300, 60), (310, 64), (320, 67), (330, 72)] {
            let off = json(&format!(r#"{{"index": {index}, "on": false, "velocity": 0}}"#))?;
            inputs.push(wb_run::Input::event(at(ms), "keys", off));
        }
    }
    for i in inputs {
        run.input(i).map_err(|e| format!("{e:?}"))?;
    }
    Ok(())
}

fn stimulate_workbench(run: &mut WorkbenchRun, parts: &[String]) -> Result<(), String> {
    let mut inputs = Vec::new();
    for pn in parts {
        if let Some(p) = run.part(pn) {
            // a slider is addressed by its name, and reaches every part that reads it
            for i in param_inputs(p, "") {
                if !inputs.iter().any(|j: &wb_run::Input| j.name == i.name && j.t == i.t) {
                    inputs.push(i);
                }
            }
        }
    }
    if parts.iter().any(|p| p == "lp") {
        for (ms, lang) in [(40, "json"), (140, "lisp"), (240, "calc"), (340, "logic")] {
            let v = json(&format!(r#"{{"language": "{lang}", "example": 0}}"#))?;
            inputs.push(wb_run::Input::event(at(ms), "lp.pick", v));
        }
    }
    for i in inputs {
        // a refused input (a name no part takes) is skipped: the rank is of what ran
        let _ = run.input(i);
    }
    Ok(())
}
