//! `wb bench play`'s command line: its flags, their values and the refusals between them.

use crate::Output;
use wb_base::parse;
use wb_run::{EngineKind, Input, Seconds};

pub(super) const USAGE: &str = "usage: wb bench play <file> [<log.json>] [--program NAME] [--seed N] [--until T] [--last] [--input ROW]... [--record FILE] [--engine tree|ir|lir|wasm] [--json]\n       wb bench play <file> --replay <record.json> [--engine tree|ir|lir|wasm] [--json]\nSee `wb bench play --help`.\n";

#[derive(Default)]
pub(super) struct Args<'a> {
    pub(super) file: Option<&'a str>,
    pub(super) log: Option<&'a str>,
    pub(super) program: Option<&'a str>,
    pub(super) seed: Option<u32>,
    pub(super) until: Option<Seconds>,
    pub(super) last: bool,
    /// `--input` rows, read as the log's own inputs, in the order given.
    pub(super) inputs: Vec<Input>,
    pub(super) record: Option<&'a str>,
    pub(super) replay: Option<&'a str>,
    pub(super) engine: Option<EngineKind>,
    pub(super) json: bool,
    pub(super) help: bool,
}

pub(super) fn usage(why: String) -> Output {
    Output::usage(format!("{why}\n{USAGE}"))
}

/// `3/2`, `2` or `1.5` seconds.
pub(super) fn read_seconds(text: &str) -> Option<Seconds> {
    Seconds::parse(text).or_else(|| text.parse::<f64>().ok().and_then(Seconds::from_f64))
}

/// One `--input` row as the log's own input (`wb_run::Input`, the one row shape): a JSON object
/// `{"T", "kind", "name", "value"}`. `Err` is the refusal's text, for the caller's usage line.
pub(crate) fn read_input_row(row: &str, n: usize) -> Result<Input, String> {
    let shape = "A row is one log input: {\"T\": \"<n>/<d>\", \"kind\": \"event|value|param\", \"name\": \"<input>\", \"value\": <json>}.";
    let json = parse(row).map_err(|_| format!("`--input` {n} is not JSON: `{row}`. {shape}"))?;
    Input::from_json(&json, "row").map_err(|why| format!("`--input` {n}: {why}. {shape}"))
}

pub(super) fn parse_play_args<'a>(args: &[&'a str]) -> Result<Args<'a>, Output> {
    let mut a = Args::default();
    let mut words: Vec<&str> = Vec::new();
    let mut it = args.iter().copied().peekable();
    while let Some(w) = it.next() {
        // A flag's value is never another flag: `--record --json` is a missing path, not a file
        // named `--json`.
        let mut value = |name: &str| match it.peek() {
            Some(v) if !v.starts_with("--") => Ok(it.next().unwrap_or_default()),
            _ => Err(usage(format!("`{name}` needs a value."))),
        };
        match w {
            "--help" | "-h" => a.help = true,
            "--json" => a.json = true,
            "--last" => a.last = true,
            "--input" => {
                let row = read_input_row(value(w)?, a.inputs.len() + 1).map_err(usage)?;
                a.inputs.push(row);
            }
            "--program" => a.program = Some(value(w)?),
            "--record" => a.record = Some(value(w)?),
            "--replay" => a.replay = Some(value(w)?),
            "--engine" => {
                let v = value(w)?;
                a.engine = Some(EngineKind::parse(v).ok_or_else(|| {
                    usage(format!(
                        "`--engine {v}`: expected `tree` (bench-eval), `ir` (the IR interpreter) or `lir` (the hooks compiled, on the LIR interpreter) or `wasm` (compiled, where the host has a compiler)."
                    ))
                })?);
            }
            "--seed" => {
                let v = value(w)?;
                a.seed = Some(
                    v.parse()
                        .map_err(|_| usage(format!("`--seed {v}`: expected a whole number from 0 to 4294967295.")))?,
                );
            }
            "--until" => {
                let v = value(w)?;
                a.until = Some(read_seconds(v).ok_or_else(|| {
                    usage(format!(
                        "`--until {v}`: expected seconds as `3/2`, `2` or `1.5` (not negative)."
                    ))
                })?);
            }
            f if f.starts_with("--") && f.len() > 2 => {
                return Err(usage(format!("`{f}` is not a flag of `wb bench play`.")));
            }
            w => words.push(w),
        }
    }
    if a.help {
        return Ok(a);
    }
    match words.as_slice() {
        [file] => a.file = Some(file),
        [file, log] => {
            a.file = Some(file);
            a.log = Some(log);
        }
        _ => return Err(usage("expected a Bench file and, optionally, a log file.".to_string())),
    }
    if a.replay.is_some() {
        let stray = [
            (a.log.is_some(), "a log file"),
            (a.program.is_some(), "--program"),
            (a.seed.is_some(), "--seed"),
            (a.until.is_some(), "--until"),
            (a.last, "--last"),
            (!a.inputs.is_empty(), "--input"),
            (a.record.is_some(), "--record"),
        ];
        if let Some((_, what)) = stray.iter().find(|(set, _)| *set) {
            return Err(usage(format!(
                "`--replay` takes the record's own program, seed, log and end, so {what} does not apply."
            )));
        }
    } else if a.log.is_some() && a.seed.is_some() {
        return Err(usage(
            "the log holds the seed (`\"seed\"`): edit it there, or leave the log out and pass --seed with --program."
                .to_string(),
        ));
    } else if a.log.is_some() && a.program.is_some() {
        return Err(usage(
            "the log names the Program (`\"program\"`): edit it there, or leave the log out and pass --program."
                .to_string(),
        ));
    }
    Ok(a)
}
