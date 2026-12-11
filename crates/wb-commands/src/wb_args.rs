//! The command lines of `wb check`, `wb play` and `wb show`: their flags, their values and the
//! refusals between them.

use crate::Output;
use crate::play_args::{INPUT_RETIRED, parse_hash_every, read_seconds};
use wb_run::{EngineKind, HashEvery, Seconds};

/// The three verbs over a workbench file.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Verb {
    Check,
    Play,
    Show,
}

impl Verb {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Verb::Check => "check",
            Verb::Play => "play",
            Verb::Show => "show",
        }
    }

    fn usage(self) -> &'static str {
        match self {
            Verb::Check => {
                "usage: wb check <file> [--workbench NAME] [--target PROFILE]... [--json]\nSee `wb check --help`.\n"
            }
            Verb::Show => "usage: wb show <file> [--workbench NAME] [--json]\nSee `wb show --help`.\n",
            Verb::Play => {
                "usage: wb play <file> [<log.json>] [--workbench NAME] [--seed N] [--until T] [--last] [--record FILE] [--engine tree|ir|lir|wasm|c] [--hash-every step|checkpoints|end] [--json]\n       wb play <file> --replay <record.json> [--engine tree|ir|lir|wasm|c] [--bisect] [--json]\nSee `wb play --help`.\n"
            }
        }
    }
}

#[derive(Default)]
pub(crate) struct Args<'a> {
    pub(crate) file: Option<&'a str>,
    pub(crate) log: Option<&'a str>,
    pub(crate) workbench: Option<&'a str>,
    /// The target profiles `wb check --target` names, each once.
    pub(crate) targets: Vec<&'static bench_ir::Profile>,
    pub(crate) seed: Option<u32>,
    pub(crate) until: Option<Seconds>,
    pub(crate) last: bool,
    pub(crate) record: Option<&'a str>,
    pub(crate) replay: Option<&'a str>,
    pub(crate) engine: Option<EngineKind>,
    pub(crate) hash_every: Option<HashEvery>,
    pub(crate) bisect: bool,
    pub(crate) json: bool,
    pub(crate) help: bool,
}

fn usage(verb: Verb, why: String) -> Output {
    Output::usage(format!("{why}\n{}", verb.usage()))
}

/// Which flags a verb takes (all but these are refused by name).
fn takes(verb: Verb, flag: &str) -> bool {
    match flag {
        "--help" | "-h" | "--json" | "--workbench" => true,
        "--target" => verb == Verb::Check,
        "--seed" | "--until" | "--last" | "--input" | "--record" | "--replay" | "--engine" | "--hash-every"
        | "--bisect" => verb == Verb::Play,
        _ => false,
    }
}

pub(crate) fn parse<'a>(verb: Verb, args: &[&'a str]) -> Result<Args<'a>, Output> {
    let mut a = Args::default();
    // Help has no preconditions: it wins over any bad flag or value elsewhere on the line.
    if args.iter().any(|w| matches!(*w, "--help" | "-h")) {
        a.help = true;
        return Ok(a);
    }
    let mut words: Vec<&str> = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    let mut it = args.iter().copied().peekable();
    while let Some(w) = it.next() {
        // A flag's value is never another flag: `--record --json` is a missing path, not a file
        // named `--json`.
        let mut value = |name: &str| match it.peek() {
            Some(v) if !v.starts_with("--") => Ok(it.next().unwrap_or_default()),
            _ => Err(usage(verb, format!("`{name}` needs a value."))),
        };
        // A single dash starts a flag too (`-x`), never a file name; only a lone `-` is a word.
        let flaglike =
            (w.starts_with("--") && w.len() > 2) || (w.starts_with('-') && !w.starts_with("--") && w.len() > 1);
        if flaglike && !takes(verb, w) {
            return Err(usage(verb, format!("`{w}` is not a flag of `wb {}`.", verb.name())));
        }
        if flaglike {
            // `--target` is given once per profile.
            if w != "--target" && seen.contains(&w) {
                return Err(usage(verb, format!("`{w}` is given twice; give it once.")));
            }
            seen.push(w);
        }
        match w {
            "--json" => a.json = true,
            "--last" => a.last = true,
            "--input" => return Err(usage(verb, INPUT_RETIRED.to_owned())),
            "--workbench" => a.workbench = Some(value(w)?),
            "--target" => {
                let v = value(w)?;
                let known: Vec<&str> = bench_ir::profiles().iter().map(|p| p.name).collect();
                let p = bench_ir::profile(v).ok_or_else(|| {
                    usage(
                        verb,
                        format!(
                            "`--target {v}`: no such profile. The profiles are: {}.",
                            known.join(", ")
                        ),
                    )
                })?;
                if !a.targets.iter().any(|t| t.name == p.name) {
                    a.targets.push(p);
                }
            }
            "--record" => a.record = Some(value(w)?),
            "--replay" => a.replay = Some(value(w)?),
            "--bisect" => a.bisect = true,
            "--hash-every" => {
                let v = value(w)?;
                a.hash_every = Some(parse_hash_every(v).map_err(|why| usage(verb, why))?);
            }
            "--engine" => {
                let v = value(w)?;
                a.engine = Some(EngineKind::parse(v).ok_or_else(|| {
                    usage(
                        verb,
                        format!("`--engine {v}`: expected `tree` (bench-eval), `ir` (the IR interpreter) or `lir` (the hooks compiled, on the LIR interpreter), `wasm` (compiled, where the host has a compiler) or `c` (compiled by a C compiler, run as a child process)."),
                    )
                })?);
            }
            "--seed" => {
                let v = value(w)?;
                a.seed = Some(v.parse().map_err(|_| {
                    usage(
                        verb,
                        format!("`--seed {v}`: expected a whole number from 0 to 4294967295."),
                    )
                })?);
            }
            "--until" => {
                let v = value(w)?;
                a.until = Some(read_seconds(v).ok_or_else(|| {
                    usage(
                        verb,
                        format!("`--until {v}`: expected seconds as `3/2`, `2` or `1.5` (not negative)."),
                    )
                })?);
            }
            w => words.push(w),
        }
    }
    if a.help {
        return Ok(a);
    }
    match (verb, words.as_slice()) {
        (_, [file]) => a.file = Some(file),
        (Verb::Play, [file, log]) => {
            a.file = Some(file);
            a.log = Some(log);
        }
        (Verb::Play, _) => {
            return Err(usage(
                verb,
                "expected a Bench workbench file and, optionally, a log file.".to_string(),
            ));
        }
        _ => return Err(usage(verb, "expected one Bench workbench file.".to_string())),
    }
    if verb == Verb::Play {
        refuse_combinations(&a)?;
    }
    Ok(a)
}

/// What `play`'s flags cannot say together: a replay is the record's own run, and a log holds its
/// own workbench and seed (one place says each).
fn refuse_combinations(a: &Args) -> Result<(), Output> {
    if a.replay.is_some() {
        let stray = [
            (a.log.is_some(), "a log file"),
            (a.workbench.is_some(), "--workbench"),
            (a.seed.is_some(), "--seed"),
            (a.until.is_some(), "--until"),
            (a.last, "--last"),
            (a.record.is_some(), "--record"),
            (a.hash_every.is_some(), "--hash-every"),
        ];
        if let Some((_, what)) = stray.iter().find(|(set, _)| *set) {
            return Err(usage(
                Verb::Play,
                format!("`--replay` takes the record's own workbench, seed, log and end, so {what} does not apply."),
            ));
        }
    } else if a.bisect {
        return Err(usage(
            Verb::Play,
            "`--bisect` reruns a replay's differing interval: give it with --replay.".to_string(),
        ));
    } else if a.log.is_some() && a.seed.is_some() {
        return Err(usage(
            Verb::Play,
            "the log holds the seed (`\"seed\"`): edit it there, or leave the log out and pass --seed.".to_string(),
        ));
    } else if a.log.is_some() && a.workbench.is_some() {
        return Err(usage(
            Verb::Play,
            "the log names the workbench (`\"program\"`): edit it there, or leave the log out and pass --workbench."
                .to_string(),
        ));
    }
    Ok(())
}
