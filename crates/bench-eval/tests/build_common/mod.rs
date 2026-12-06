//! The build-time harness: checks an entry file and its files, builds it, and says what happened
//! as one line (see `tests/it/modules_build.rs`).
#![allow(dead_code)]

use bench_check::{MemorySources, check};
use bench_eval::{Budget, BuildError, Outcome, Problem, Program, RunError, Trap, Val};

fn line_of(text: &str, at: usize) -> usize {
    text[..at.min(text.len())].matches('\n').count() + 1
}

struct Texts(Vec<(String, String)>);

impl Texts {
    fn at(&self, path: &str, start: usize) -> String {
        let text = self.0.iter().find(|(p, _)| p == path).map_or("", |(_, t)| t.as_str());
        // Each text starts with the `bench 1` line the harness adds.
        format!("{path}:{}", line_of(text, start) - 1)
    }
}

fn trap(texts: &Texts, ck: &bench_check::Checked, t: &Trap) -> String {
    let path = &ck.file(t.file).path;
    format!("trap:{}@{}", t.kind.code(), texts.at(path, t.span.start))
}

fn problem(texts: &Texts, ck: &bench_check::Checked, p: &Problem) -> String {
    let path = &ck.file(p.file).path;
    format!("{}@{} {}", p.code, texts.at(path, p.span.start), p.message)
}

/// What building `entry` (with `files` beside it) does.
pub fn outcome(entry: &str, files: &[(&str, &str)]) -> String {
    let mut sources = MemorySources::new();
    let mut texts = vec![("main.bench".to_string(), format!("bench 1\n{entry}\n"))];
    for (path, text) in files {
        let full = format!("bench 1\n{text}\n");
        sources = sources.with_file(path, &full);
        texts.push((path.to_string(), full));
    }
    let texts = Texts(texts);
    let entry_text = texts.0[0].1.clone();
    let ck = check("main.bench", &entry_text, &sources);
    if !ck.ok() {
        if std::env::var("WB_SHOW_DIAG").is_ok() {
            eprintln!("{:#?}", ck.diagnostics);
        }
        let mut codes: Vec<&str> = ck.codes();
        codes.dedup();
        return format!("refused:{}", codes.join(","));
    }
    let ck = Box::leak(Box::new(ck));
    let built = match Program::build(ck, Budget::default()) {
        Ok(b) => b,
        Err(BuildError::Run(RunError::Trap(t))) => return trap(&texts, ck, &t),
        Err(BuildError::Run(e)) => return format!("error:{e:?}"),
        Err(BuildError::Problems(ps)) => {
            let shown: Vec<String> = ps.iter().map(|p| problem(&texts, ck, p)).collect();
            return format!("problems: {}", shown.join("; "));
        }
    };
    let mut out: Vec<String> = built
        .warnings
        .iter()
        .map(|p| format!("warning:{}", problem(&texts, ck, p)))
        .collect();
    let mut program = built.program;
    if program.functions().iter().any(|f| f == "main") {
        out.push(match program.call("main", Vec::new()) {
            Ok(Outcome::Value(v)) => v.show().trim_matches('"').to_string(),
            Ok(Outcome::Failed(v)) => format!("fail:{}", v.show()),
            Err(RunError::Trap(t)) => trap(&texts, ck, &t),
            Err(e) => format!("error:{e:?}"),
        });
        return out.join("; ");
    }
    out.push(run(&mut program, &texts, ck));
    out.join("; ")
}

/// `init`, three `step`s and `text` of the first Program.
fn run(program: &mut Program, texts: &Texts, ck: &bench_check::Checked) -> String {
    let Some(name) = program.programs().first().cloned() else {
        return "built".to_string();
    };
    let p = program.program_value(&name).cloned().unwrap_or(Val::Unit);
    let shown = |r: Result<Outcome, RunError>| -> Result<Val, String> {
        match r {
            Ok(Outcome::Value(v)) => Ok(v),
            Ok(Outcome::Failed(v)) => Err(format!("fail:{}", v.show())),
            Err(RunError::Trap(t)) => Err(format!("built; run {}", trap(texts, ck, &t))),
            Err(e) => Err(format!("error:{e:?}")),
        }
    };
    let mut st = match shown(program.hook("init", vec![p.clone()]).map(|h| h.outcome)) {
        Ok(v) => v,
        Err(e) => return e,
    };
    for _ in 0..3 {
        match program.hook("step", vec![st.clone(), p.clone()]) {
            Ok(h) => st = h.inouts.into_iter().next().unwrap_or(st),
            Err(e) => {
                return match shown(Err(e)) {
                    Err(s) => s,
                    Ok(_) => unreachable!(),
                };
            }
        }
    }
    match shown(program.hook("text", vec![st, p]).map(|h| h.outcome)) {
        Ok(v) => format!("text:{}", v.show().trim_matches('"')),
        Err(e) => e,
    }
}
