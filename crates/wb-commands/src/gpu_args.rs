//! The command line of `wb gpu`: `<file> --grid <n>` and its flags.

use crate::Output;
use bench_gpu::compare::Figure;

pub(crate) const USAGE: &str = "usage: wb gpu <file.bench> --grid <n>|<w>x<h> [--program <name>] [--view <name>] [--surface <n>] [--set <p>=<v>,...]... [--passes <n>] [--readback <file>] [--no-reference] [--tolerance <x> --reason <text>] [--pixels] [--pixel <i>,<j>] [--json]\nSee `wb gpu --help`.\n";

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
    /// How many passes the reference of an accumulating surface sums (`--passes`); none is the surface's own `passes:`.
    pub(crate) passes: Option<u32>,
    pub(crate) figure: Figure,
    pub(crate) pixels: bool,
    /// One pixel to trace (column, row from the bottom), instead of the whole report.
    pub(crate) pixel: Option<(u32, u32)>,
    pub(crate) json: bool,
    /// `--json` without the interpreter's pixels, for a driver that compares a readback afterward.
    pub(crate) no_reference: bool,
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
    let mut passes = None::<u32>;
    let (mut sets, mut pixels, mut json) = (Vec::new(), false, false);
    let mut no_reference = false;
    let mut pixel_text = None::<&str>;
    let mut it = args.iter().copied().peekable();
    while let Some(a) = it.next() {
        let mut value = |name: &str, what: &str| match it.peek() {
            Some(v) if !v.starts_with("--") => Ok(it.next().unwrap_or_default()),
            _ => Err(bad(format!("`{name}` needs {what}."))),
        };
        match a {
            "--json" => json = true,
            "--no-reference" => no_reference = true,
            "--pixels" => pixels = true,
            "--pixel" => pixel_text = Some(value("--pixel", "a pixel, `<i>,<j>` (column, row from the bottom)")?),
            "--program" => program = Some(value("--program", "a Program's name")?),
            "--view" => view = Some(value("--view", "a view's name")?),
            "--surface" => {
                let v = value("--surface", "a surface's number (0 is the first)")?;
                surface = v
                    .parse()
                    .map_err(|_| bad(format!("`--surface {v}` is not a whole number.")))?;
            }
            "--passes" => {
                let v = value("--passes", "a number of passes")?;
                passes = Some(
                    v.parse::<u32>()
                        .ok()
                        .filter(|n| (1..=wb_ui::findings::MAX_PASSES as u32).contains(n))
                        .ok_or_else(|| {
                            bad(format!(
                                "`--passes {v}` is not a number of passes: write a whole number from 1 to {}.",
                                wb_ui::findings::MAX_PASSES
                            ))
                        })?,
                );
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
    if no_reference && (!json || readback.is_some() || pixels || pixel_text.is_some()) {
        return Err(bad(
            "`--no-reference` only leaves the reference pixels out of `--json`; give it with `--json` and without `--readback`, `--pixels` or `--pixel`."
                .to_string(),
        ));
    }
    let pixel = match pixel_text {
        None => None,
        Some(t) => {
            let at = t
                .split_once(',')
                .and_then(|(i, j)| Some((i.parse::<u32>().ok()?, j.parse::<u32>().ok()?)))
                .ok_or_else(|| {
                    bad(format!(
                        "`--pixel {t}` is not `<i>,<j>`: a column and a row from the bottom, whole numbers."
                    ))
                })?;
            if at.0 >= grid.0 || at.1 >= grid.1 {
                return Err(bad(format!(
                    "`--pixel {t}` is outside the {}x{} grid: columns run 0 to {}, rows 0 to {}.",
                    grid.0,
                    grid.1,
                    grid.0 - 1,
                    grid.1 - 1
                )));
            }
            if json || pixels {
                return Err(bad(
                    "`--pixel` prints one pixel's trace as text; it does not combine with `--json` or `--pixels`."
                        .to_string(),
                ));
            }
            Some(at)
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
        passes,
        figure,
        pixels,
        pixel,
        json,
        no_reference,
    }))
}
