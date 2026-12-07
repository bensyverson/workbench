//! The command line of `wb gpu`: `<file> --grid <n>` and its flags.

use crate::Output;
use bench_gpu::compare::Figure;

pub(crate) const USAGE: &str = "usage: wb gpu <file.bench> --grid <n>|<w>x<h> [--program <name>] [--view <name>] [--surface <n>] [--set <p>=<v>,...]... [--readback <file>] [--tolerance <x> --reason <text>] [--pixels] [--json]\nSee `wb gpu --help`.\n";

/// The most a side of the grid may be.
const MOST: u32 = 4096;

/// What a `wb gpu` line asks.
pub(crate) struct Args<'a> {
    pub(crate) target: &'a str,
    pub(crate) program: Option<&'a str>,
    pub(crate) view: Option<&'a str>,
    /// Which surface of the view (0 is the first, in document order).
    pub(crate) surface: usize,
    pub(crate) grid: (u32, u32),
    /// Each param set: `(name, value)` pairs written into the Program's text before it is built. No `--set` is one
    /// set, the text as written.
    pub(crate) sets: Vec<Vec<(&'a str, f64)>>,
    pub(crate) readback: Option<&'a str>,
    pub(crate) figure: Figure,
    pub(crate) pixels: bool,
    pub(crate) json: bool,
}

pub(crate) enum Parsed<'a> {
    Help,
    Run(Args<'a>),
}

fn bad(why: String) -> Output {
    Output::usage(format!("{why}\n{USAGE}"))
}

fn grid(text: &str) -> Option<(u32, u32)> {
    let side = |s: &str| {
        s.bytes()
            .all(|b| b.is_ascii_digit())
            .then(|| s.parse::<u32>().ok())
            .flatten()
            .filter(|n| (1..=MOST).contains(n))
    };
    match text.split_once('x') {
        Some((w, h)) => Some((side(w)?, side(h)?)),
        None => side(text).map(|n| (n, n)),
    }
}

fn set(text: &str) -> Result<Vec<(&str, f64)>, String> {
    text.split(',')
        .map(|pair| {
            let (name, value) = pair
                .split_once('=')
                .ok_or_else(|| format!("`--set {text}`: `{pair}` is not `<param>=<number>`"))?;
            let v: f64 = value
                .parse()
                .map_err(|_| format!("`--set {text}`: `{value}` is not a number"))?;
            Ok((name, v))
        })
        .collect()
}

pub(crate) fn parse<'a>(args: &[&'a str]) -> Result<Parsed<'a>, Output> {
    if args.is_empty() || args.iter().any(|a| matches!(*a, "--help" | "-h")) {
        return Ok(Parsed::Help);
    }
    let mut words = Vec::new();
    let (mut program, mut view, mut readback, mut reason) = (None, None, None, None);
    let (mut surface, mut grid_text, mut tolerance) = (0usize, None, None::<&str>);
    let (mut sets, mut pixels, mut json) = (Vec::new(), false, false);
    let mut it = args.iter().copied().peekable();
    while let Some(a) = it.next() {
        let mut value = |name: &str, what: &str| match it.peek() {
            Some(v) if !v.starts_with("--") => Ok(it.next().unwrap_or_default()),
            _ => Err(bad(format!("`{name}` needs {what}."))),
        };
        match a {
            "--json" => json = true,
            "--pixels" => pixels = true,
            "--program" => program = Some(value("--program", "a Program's name")?),
            "--view" => view = Some(value("--view", "a view's name")?),
            "--surface" => {
                let v = value("--surface", "a surface's number (0 is the first)")?;
                surface = v
                    .parse()
                    .map_err(|_| bad(format!("`--surface {v}` is not a whole number.")))?;
            }
            "--grid" => grid_text = Some(value("--grid", "a size, `<n>` or `<w>x<h>`")?),
            "--set" => {
                let v = value("--set", "`<param>=<number>` pairs, comma-separated")?;
                sets.push(set(v).map_err(bad)?);
            }
            "--readback" => readback = Some(value("--readback", "a file of RGBA32F floats")?),
            "--tolerance" => tolerance = Some(value("--tolerance", "a figure")?),
            "--reason" => reason = Some(value("--reason", "the reason this case needs its own figure")?),
            f if f.starts_with("--") && f.len() > 2 => {
                return Err(bad(format!("`{f}` is not a flag of `wb gpu`.")));
            }
            w => words.push(w),
        }
    }
    let [target] = words.as_slice() else {
        return Err(bad(format!(
            "gpu takes one Bench file; {} words were given.",
            words.len()
        )));
    };
    let Some(g) = grid_text else {
        return Err(bad("`--grid` is needed: the picture's size in pixels.".to_string()));
    };
    let grid = grid(g).ok_or_else(|| {
        bad(format!(
            "`--grid {g}` is not a size: write whole pixels from 1 to {MOST}, `<n>` or `<w>x<h>`."
        ))
    })?;
    let figure = match (tolerance, reason) {
        (None, None) => Figure::kit(),
        (None, Some(_)) => {
            return Err(bad(
                "`--reason` explains a `--tolerance`; give both or neither.".to_string()
            ));
        }
        (Some(t), why) => {
            let x: f32 = t
                .parse()
                .map_err(|_| bad(format!("`--tolerance {t}` is not a number.")))?;
            Figure::overridden(x, why.unwrap_or("")).map_err(|e| bad(format!("`--tolerance {t}`: {e}.")))?
        }
    };
    if sets.is_empty() {
        sets.push(Vec::new());
    }
    Ok(Parsed::Run(Args {
        target,
        program,
        view,
        surface,
        grid,
        sets,
        readback,
        figure,
        pixels,
        json,
    }))
}
