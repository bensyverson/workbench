//! Keys on the page's Controls (`[wb.page-controls]`): two Controls claiming one `KeyboardEvent.code` are S129, an error,
//! when the clash is the file's to answer and either is played automatically (the kit picks for nobody who has said
//! nothing), else S121, a warning, and the Control declared first takes the key; a written wire that only says what the
//! automatic one would is S130, a warning.

use crate::cx::Cx;
use crate::pagectl::PageCtl;
use crate::value::Sink;
use std::collections::BTreeSet;

/// One Control the page plays, as the keys judge it.
struct Entry {
    /// What the page calls it.
    name: String,
    /// The Control as its package declares it.
    control: String,
    /// The parts that play it, the one that declares it first.
    parts: Vec<String>,
    codes: Vec<String>,
    /// Played with no wire written for it.
    automatic: bool,
}

/// The Controls the page plays, in the order the page declares them: by part, each part's declarations, a part's own
/// Control first and then the shared ones it declares.
fn entries(cx: &Cx, ctl: &PageCtl) -> Vec<Entry> {
    let mut out = Vec::new();
    for part in &cx.parts {
        for (control, _) in &part.controls {
            let codes = part
                .keys
                .iter()
                .find(|(n, _)| n == control)
                .map(|(_, c)| c.clone())
                .unwrap_or_default();
            let own = format!("{}.{control}", part.name);
            let taken = ctl.controls.iter().any(|c| c.targets.contains(&own));
            // an input a part's output feeds has no Control, so it holds no key
            let fed = cx
                .wb
                .wires
                .iter()
                .any(|w| matches!(&w.to, Sink::Port(h) if h.part == part.name && h.port == *control));
            if !ctl.hidden.contains(&own) && !taken && !fed {
                out.push(Entry {
                    name: own,
                    control: control.clone(),
                    parts: vec![part.name.clone()],
                    codes: codes.clone(),
                    automatic: true,
                });
            }
            for pc in ctl
                .controls
                .iter()
                .filter(|c| c.owner == part.name && c.control == *control)
            {
                let mut parts = vec![part.name.clone()];
                for t in &pc.targets {
                    let p = t.split('.').next().unwrap_or_default().to_owned();
                    if !parts.contains(&p) {
                        parts.push(p);
                    }
                }
                out.push(Entry {
                    name: pc.name.clone(),
                    control: control.clone(),
                    parts,
                    codes: codes.clone(),
                    automatic: false,
                });
            }
        }
    }
    out
}

fn shared_codes(a: &Entry, b: &Entry) -> Vec<String> {
    a.codes.iter().filter(|c| b.codes.contains(c)).cloned().collect()
}

/// Whether two Controls' clash is the file's to answer: between parts, or a part's own Control and its share of one name.
fn asks_the_file(a: &Entry, b: &Entry) -> bool {
    let parts: BTreeSet<&String> = a.parts.iter().chain(&b.parts).collect();
    parts.len() > 1 || a.control == b.control
}

pub fn check(cx: &mut Cx, ctl: &PageCtl) {
    let all = entries(cx, ctl);
    let mut clashing: BTreeSet<usize> = BTreeSet::new();
    for i in 0..all.len() {
        for j in i + 1..all.len() {
            let (a, b) = (&all[i], &all[j]);
            let codes = shared_codes(a, b);
            if codes.is_empty() {
                continue;
            }
            if asks_the_file(a, b) {
                clashing.insert(i);
                clashing.insert(j);
            }
            if asks_the_file(a, b) && (a.automatic || b.automatic) {
                let site = cx.wb.parts.iter().find(|(p, _)| *p == b.parts[0]).and_then(|(_, s)| *s);
                let how = if a.automatic && b.automatic {
                    "both played from the page automatically".to_owned()
                } else {
                    format!(
                        "`{}` played from the page automatically",
                        if a.automatic { &a.name } else { &b.name }
                    )
                };
                let hide = |e: &Entry| format!(".hide({}.in.{})", e.parts[0], e.control);
                let mut fixes = Vec::new();
                if a.control == b.control && !a.name.contains('.') && !b.name.contains('.') {
                    fixes.push(format!(
                        "share them: .wire(from: page.out.{c}, to: {}.in.{c}) into each part",
                        a.parts[0],
                        c = a.control
                    ));
                }
                fixes.push(format!(
                    "hide one: {}",
                    [a, b]
                        .iter()
                        .filter(|e| e.automatic)
                        .map(|e| hide(e))
                        .collect::<Vec<_>>()
                        .join(" or ")
                ));
                fixes.push(
                    "or write each one's own wire, `.wire(from: page.out[\"<part>.<control>\"], to: <part>.in.<control>)`, which accepts that the part handed to `.part` first takes the key (S121)"
                        .to_owned(),
                );
                cx.error(
                    site,
                    "S129",
                    format!(
                        "the key{} {} {} claimed by two Controls, `{}` and `{}` ({how}): one keyboard has one meaning per key, and the file does not say which",
                        if codes.len() > 1 { "s" } else { "" },
                        codes.join(", "),
                        if codes.len() > 1 { "are" } else { "is" },
                        a.name,
                        b.name
                    ),
                    fixes.join("; "),
                );
            } else {
                let tip = if a.parts == b.parts && a.parts.len() == 1 {
                    format!(
                        "give `{}` another code in its package, or override the key map in the host",
                        b.name
                    )
                } else {
                    "the Control of the part handed to `.part` first is declared first: reorder the `.part` calls to give the other the key, or override the key map in the host".to_owned()
                };
                for code in &codes {
                    cx.warn(
                        None,
                        "S121",
                        format!(
                            "the key {code} is bound by two Controls, `{}` and `{}`: one keyboard has one meaning per key, so `{}`, declared first, takes it",
                            a.name, b.name, a.name
                        ),
                        tip.clone(),
                    );
                }
            }
        }
    }
    redundant(cx, ctl, &all, &clashing);
}

/// S130: a written wire that only says what happens without it: a part's own Control into its own input, or a shared name
/// that reaches that one input and nothing else. One a key clash asked for is not, since without it the Control would be
/// played automatically and the clash would be S129.
fn redundant(cx: &mut Cx, ctl: &PageCtl, all: &[Entry], clashing: &BTreeSet<usize>) {
    let wb = cx.wb;
    for w in &wb.page_wires {
        let Sink::Port(h) = &w.to else { continue };
        // a wire with an option says more than the automatic one
        if w.delay || w.overflow.is_some() {
            continue;
        }
        let Some(rec) = ctl.controls.iter().find(|c| c.name == w.control) else {
            continue;
        };
        let own = format!("{}.{}", rec.owner, rec.control);
        let says_nothing = rec.targets.len() == 1
            && rec.targets[0] == own
            && format!("{}.{}", h.part, h.port) == own
            && (w.control.contains('.') || w.control == rec.control);
        let asked = all
            .iter()
            .enumerate()
            .any(|(i, e)| e.name == w.control && clashing.contains(&i));
        if says_nothing && !asked {
            let shown = if w.control.contains('.') {
                format!("page.out[\"{}\"]", w.control)
            } else {
                format!("page.out.{}", w.control)
            };
            let (part, input) = (&rec.owner, &rec.control);
            let renamed = if w.control == rec.control {
                format!(
                    "; the Control is then named page.out[\"{own}\"], not {shown}, so change what sends to it by name"
                )
            } else {
                String::new()
            };
            cx.warn(
                w.site,
                "S130",
                format!(
                    "`.wire(from: {shown}, to: {part}.in.{input})` says only what happens without it: an input that has a Control and that no wire feeds is played from the page by its part's own Control, `{own}`"
                ),
                format!("delete it{renamed}"),
            );
        }
    }
}
