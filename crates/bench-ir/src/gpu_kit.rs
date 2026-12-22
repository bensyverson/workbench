//! A kit function that no shader can run is one finding at the call into it. Its causes are lines of the kit, which the
//! author cannot change, and there can be a hundred of them.

use crate::ir::{ExprKind, FuncId, Program};
use crate::needs::NeedAt;
use crate::profile::{ProfileFinding, describe};
use crate::span::SrcSpan;
use bench_check::Checked;

/// The words every such finding holds, for a caller that lists these alone.
pub const KIT_CALL: &str = " of the kit package `";

/// The kit package `f` is declared in, when it is.
fn kit_of(p: &Program, f: FuncId) -> Option<&str> {
    let file = p.funcs.get(f.index())?.exprs.first()?.span.file;
    p.kit_package.get(file.0 as usize)?.as_deref()
}

/// One call from the author's code into a kit function, and what the shader cannot take beneath it.
struct Call {
    into: FuncId,
    at: SrcSpan,
    /// The functions from the site to the caller.
    via: Vec<String>,
    found: Vec<ProfileFinding>,
}

fn line(c: &Checked, at: SrcSpan) -> Option<(u32, usize)> {
    let before = c.files.get(at.file.0 as usize)?.text.get(..at.range.start)?;
    Some((at.file.0, before.matches('\n').count()))
}

/// `found` (each need of `entry` with its finding) with the causes inside the kit gathered by the call that reaches
/// them. The author's findings on the line of such a call follow from it (its result has the kit's types), and join it.
pub(crate) fn collapse(
    c: &Checked,
    p: &Program,
    entry: FuncId,
    site: SrcSpan,
    subject: &str,
    found: Vec<(&NeedAt, ProfileFinding)>,
) -> Vec<ProfileFinding> {
    let mut own = Vec::new();
    let mut calls: Vec<Call> = Vec::new();
    for (need, finding) in found {
        let in_kit = p
            .kit_package
            .get(finding.span.file.0 as usize)
            .is_some_and(Option::is_some);
        let chain: Vec<FuncId> = std::iter::once(entry).chain(need.via.iter().copied()).collect();
        let first = chain.iter().position(|f| kit_of(p, *f).is_some());
        // a cause in the author's own code (a function the kit was handed) stays where it is
        let Some(i) = first.filter(|_| in_kit || finding.span == site) else {
            own.push(finding);
            continue;
        };
        let into = chain[i];
        let at = i
            .checked_sub(1)
            .and_then(|j| p.funcs.get(chain[j].index()))
            .and_then(|caller| {
                caller
                    .exprs
                    .iter()
                    .find(|e| matches!(&e.kind, ExprKind::Call { func, .. } if *func == into))
            })
            .map_or(site, |e| e.span);
        match calls.iter_mut().find(|k| k.into == into && k.at == at) {
            Some(k) => k.found.push(finding),
            None => calls.push(Call {
                into,
                at,
                via: finding.via[..i.saturating_sub(1)].to_vec(),
                found: vec![finding],
            }),
        }
    }
    // moved, not dropped: a need is reported once, so the call's `f64` may be the one found on the author's line
    own.retain(|f| match calls.iter_mut().find(|k| line(c, k.at) == line(c, f.span)) {
        Some(k) => {
            k.found.push(f.clone());
            false
        }
        None => true,
    });
    let collapsed = calls.into_iter().filter_map(|mut k| {
        k.found.sort_by_key(|f| f.code);
        let mut whys: Vec<&str> = Vec::new();
        for f in &k.found {
            if let Some(need) = f.need {
                let what = describe(need).1;
                if !whys.contains(&what) {
                    whys.push(what);
                }
            }
        }
        let name = p.funcs.get(k.into.index())?.name.clone();
        let package = kit_of(p, k.into)?;
        let through = if k.via.is_empty() {
            String::new()
        } else {
            format!(", through `{}`", k.via.join("` > `"))
        };
        let mut first = k.found.into_iter().next()?;
        first.message = format!(
            "{subject} cannot use `{name}`{KIT_CALL}{package}`{through}: its code needs {}.",
            whys.join(", ")
        );
        first.tip = format!(
            "Call it outside the shader and capture the result, or write what you need in `f32` in your own functions. `wb help package {package}` shows any `f32` form it has."
        );
        first.span = k.at;
        first.via = k.via;
        Some(first)
    });
    own.extend(collapsed);
    own.sort_by_key(|f| (f.span.file.0, f.span.range.start, f.code));
    own
}
