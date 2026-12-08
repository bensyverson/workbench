//! The command line of `wb preview`: `<target> [<view>]` and its flags.

use crate::Output;

pub(crate) const USAGE: &str = "usage: wb preview <target> [<view>] [--state <name>] [--size <w>x<h>] [--png <file>] [--markup] [--json]\nSee `wb preview --help`.\n";

/// What a `wb preview` line asks.
pub(crate) struct Args<'a> {
    pub(crate) target: &'a str,
    /// The one view or panel to lay out; none lays out every one.
    pub(crate) view: Option<&'a str>,
    pub(crate) state: Option<&'a str>,
    /// The cell, in whole pixels, from 1 to 4000 a side.
    pub(crate) size: Option<(f64, f64)>,
    pub(crate) png: Option<&'a str>,
    /// A view's markup is printed in full, not summarized.
    pub(crate) markup: bool,
    pub(crate) json: bool,
}

/// The largest side a `--size` may name.
const MOST: u32 = 4000;

pub(crate) enum Parsed<'a> {
    Help,
    Run(Args<'a>),
}

fn size(text: &str) -> Option<(f64, f64)> {
    let (w, h) = text.split_once('x')?;
    let side = |s: &str| {
        s.bytes()
            .all(|b| b.is_ascii_digit())
            .then(|| s.parse::<u32>().ok())
            .flatten()
            .filter(|n| (1..=MOST).contains(n))
    };
    Some((f64::from(side(w)?), f64::from(side(h)?)))
}

fn bad(why: String) -> Output {
    Output::usage(format!("{why}\n{USAGE}"))
}

pub(crate) fn parse<'a>(args: &[&'a str]) -> Result<Parsed<'a>, Output> {
    // Help has no preconditions: a bare `wb preview` and `--help` anywhere win over a bad flag or value.
    if args.is_empty() || args.iter().any(|a| matches!(*a, "--help" | "-h")) {
        return Ok(Parsed::Help);
    }
    let (mut words, mut state, mut size_text, mut png, mut json, mut markup) =
        (Vec::new(), None, None, None, false, false);
    let mut it = args.iter().copied().peekable();
    while let Some(a) = it.next() {
        let mut value = |name: &str, what: &str| match it.peek() {
            Some(v) if !v.starts_with("--") => Ok(it.next().unwrap_or_default()),
            _ => Err(bad(format!("`{name}` needs {what}."))),
        };
        match a {
            "--json" => json = true,
            "--markup" => markup = true,
            "--state" => state = Some(value("--state", "a preview state's name")?),
            "--size" => size_text = Some(value("--size", "a size, <width>x<height>")?),
            "--png" => png = Some(value("--png", "a file, <file>.png")?),
            f if f.starts_with("--") && f.len() > 2 => {
                return Err(bad(format!("`{f}` is not a flag of `wb preview`.")));
            }
            w => words.push(w),
        }
    }
    let (target, view) = match words.as_slice() {
        [target] => (target, None),
        [target, view] => (target, Some(*view)),
        _ => {
            return Err(bad(format!(
                "preview takes a target and, if you want one, a view; {} words were given.",
                words.len()
            )));
        }
    };
    let size = match size_text {
        None => None,
        Some(t) => Some(size(t).ok_or_else(|| {
            bad(format!(
                "`--size {t}` is not a size: write whole pixels from 1 to {MOST}, `<width>x<height>`, e.g. `--size 360x240`."
            ))
        })?),
    };
    Ok(Parsed::Run(Args {
        target,
        view,
        state,
        size,
        png,
        markup,
        json,
    }))
}
