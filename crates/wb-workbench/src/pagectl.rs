//! The page's Controls (`[wb.page-controls]`): which inputs a person plays by a Control and which of them a page wire
//! shares. S111 (a Control no part declares), S119 (one shared Control declared two ways), S102 (`.hide` of an input no
//! Control plays, of one twice, of one a page wire feeds; a page wire into a slider) and S112 (an input a page wire and
//! another wire both feed).

use crate::cx::Cx;
use crate::ends::{resolve_in, started_refusal};
use crate::fit::fit;
use crate::value::{Handle, Sink};
use std::collections::BTreeSet;
use wb_run::composed::PageControlRec;

/// What the page plays: the shared Controls and the inputs taken away.
#[derive(Default)]
pub struct PageCtl {
    pub controls: Vec<PageControlRec>,
    pub hidden: Vec<String>,
}

/// One input a page wire plays: its `<part>.<input>`, its handle and the wire's site.
type Target = (String, Handle, crate::value::Site);

impl PageCtl {
    /// Whether some `.hide` names `key` (`<part>.<input>`).
    fn hidden_planned(&self, hides: &[(crate::value::Handle, crate::value::Site)], key: &str) -> bool {
        hides.iter().any(|(h, _)| format!("{}.{}", h.part, h.port) == key)
    }
}

pub fn check(cx: &mut Cx) -> PageCtl {
    let wb = cx.wb;
    let mut out = PageCtl::default();
    // inputs a wire from a part feeds, and those a page wire does
    let mut part_fed: BTreeSet<String> = BTreeSet::new();
    for w in &wb.wires {
        if let Sink::Port(h) = &w.to {
            part_fed.insert(format!("{}.{}", h.part, h.port));
        }
    }
    let mut page_fed: BTreeSet<String> = BTreeSet::new();
    // the shared Controls, in the order their first wire is written: name, then each target and the wire's site
    let mut groups: Vec<(String, Vec<Target>)> = Vec::new();
    // a part's own Control a wire names (`page.out["<part>.<control>"]`) plays its owner's input too: the wires of one
    let mut scoped: BTreeSet<String> = BTreeSet::new();
    for w in &wb.page_wires {
        let h = match &w.to {
            Sink::Port(h) => h,
            Sink::Param { name, .. } => {
                cx.error(
                    w.site,
                    "S102",
                    format!("`page.out.{}` cannot play the slider `{name}`: a page Control plays an input", w.control),
                    "feed a slider from a part's output with `.wire(from: <part>.out.<output>, to: <slider>)`, or move it by hand in the controls",
                );
                continue;
            }
        };
        for (set, what) in [(w.delay, "delay"), (w.overflow.is_some(), "overflow")] {
            if set {
                cx.error(
                    w.site,
                    "S102",
                    format!(
                        "`page.out.{}`: a page wire takes no `{what}:`; the page plays the input directly, with no producer to wait on or queue to overflow",
                        w.control
                    ),
                    format!("remove `{what}:`"),
                );
            }
        }
        if let Some(to) = resolve_in(&cx.parts, h)
            && let Some((why, tip)) = started_refusal(cx.ck, &to)
        {
            cx.error(w.site, "S112", format!("`page.out.{}`: {why}", w.control), tip);
            continue;
        }
        let key = format!("{}.{}", h.part, h.port);
        if part_fed.contains(&key) || page_fed.contains(&key) {
            cx.error(
                w.site,
                "S112",
                format!("`page.out.{}`: the input `{key}` is wired twice", w.control),
                "an input takes one wire",
            );
            continue;
        }
        page_fed.insert(key.clone());
        if w.control.contains('.') {
            scoped.insert(w.control.clone());
        }
        match groups.iter_mut().find(|(n, _)| *n == w.control) {
            Some((_, ts)) => ts.push((key, h.clone(), w.site)),
            None => groups.push((w.control.clone(), vec![(key, h.clone(), w.site)])),
        }
    }
    let declares = |cx: &Cx, part: &str, control: &str| -> Option<String> {
        cx.parts
            .iter()
            .find(|p| p.name == part)
            .and_then(|p| p.controls.iter().find(|(n, _)| n == control))
            .map(|(_, text)| text.clone())
    };
    for (control, targets) in groups {
        let site = targets[0].2;
        if scoped.contains(&control) {
            let wires = targets.clone();
            let mut targets: Vec<(String, crate::value::Site)> = targets.into_iter().map(|(t, _, s)| (t, s)).collect();
            // `<part>.<control>`: the part's own Control, played into its own input as well as into the wires' targets
            let named = control
                .split_once('.')
                .filter(|(part, c)| declares(cx, part, c).is_some());
            let Some((part, own)) = named else {
                let mut names: Vec<String> = Vec::new();
                for p in &cx.parts {
                    for (n, _) in &p.controls {
                        names.push(format!("page.out[\"{}.{n}\"]", p.name));
                    }
                }
                cx.error(
                    site,
                    "S111",
                    format!("no part declares the Control `{control}` for `page.out[\"{control}\"]`"),
                    format!("a part's own Controls are: {}", names.join(", ")),
                );
                continue;
            };
            let (part, own) = (part.to_owned(), own.to_owned());
            let key = format!("{part}.{own}");
            // the Control plays the records of the owner's input of its name: every input a wire sends it to takes what a
            // wire from that input would, as a shared Control's targets do
            let from = Handle {
                part: part.clone(),
                port: own.clone(),
                name: None,
                field: None,
                ..wires[0].1.clone()
            };
            let mut fits = true;
            if let Some(from) = resolve_in(&cx.parts, &from) {
                for (_, h, wsite) in &wires {
                    let Some(to) = resolve_in(&cx.parts, h) else { continue };
                    for m in fit(cx.ck, &from, &to, &[], &[]) {
                        fits = false;
                        cx.error(
                            *wsite,
                            m.code,
                            format!("`page.out[\"{control}\"]` into `{}`: {}", to.text, m.message),
                            "play an input of the record type the Control is declared for",
                        );
                    }
                }
            }
            if !fits {
                continue;
            }
            // an input another page wire feeds has that wire's Control, not this one
            if !page_fed.contains(&key) && !part_fed.contains(&key) && !out.hidden_planned(&cx.wb.hides, &key) {
                targets.insert(0, (key, site));
            }
            out.controls.push(PageControlRec {
                name: control.clone(),
                control: own,
                owner: part,
                targets: targets.into_iter().map(|(t, _)| t).collect(),
            });
            continue;
        }
        // the parts the Control plays that declare it, in `.part` order
        let playing: Vec<&str> = cx
            .parts
            .iter()
            .filter(|p| {
                targets
                    .iter()
                    .any(|(t, _, _)| t.split('.').next() == Some(p.name.as_str()))
            })
            .map(|p| p.name.as_str())
            .filter(|p| declares(cx, p, &control).is_some())
            .collect();
        let owner = playing.first().map(|p| (*p).to_owned()).or_else(|| {
            cx.parts
                .iter()
                .find(|p| declares(cx, &p.name, &control).is_some())
                .map(|p| p.name.clone())
        });
        let Some(owner) = owner else {
            let mut names: Vec<String> = Vec::new();
            for p in &cx.parts {
                for (n, _) in &p.controls {
                    if !names.contains(n) {
                        names.push(n.clone());
                    }
                }
            }
            cx.error(
                site,
                "S111",
                format!("no part declares a Control `{control}` for `page.out.{control}`"),
                format!("the Controls there are: {}", names.join(", ")),
            );
            continue;
        };
        let first = declares(cx, &owner, &control);
        if let Some(other) = playing.iter().find(|p| declares(cx, p, &control) != first) {
            cx.error(
                site,
                "S119",
                format!("the shared Control `{control}` is declared two ways, by `{owner}` and `{other}`"),
                "make the two `control` entries equal in their packages, or give each part its own Control",
            );
            continue;
        }
        // a Control plays the records of the input it is declared for (the owner's input of its name): every other input
        // it plays takes what a wire from that input would
        let mut fits = true;
        let own = Handle {
            part: owner.clone(),
            port: control.clone(),
            name: None,
            field: None,
            ..targets[0].1.clone()
        };
        if let Some(from) = resolve_in(&cx.parts, &own) {
            for (_, h, wsite) in &targets {
                let Some(to) = resolve_in(&cx.parts, h) else { continue };
                for m in fit(cx.ck, &from, &to, &[], &[]) {
                    fits = false;
                    cx.error(
                        *wsite,
                        m.code,
                        format!("`page.out.{control}` into `{}`: {}", to.text, m.message),
                        "play an input of the record type the Control is declared for",
                    );
                }
            }
        }
        if !fits {
            continue;
        }
        out.controls.push(PageControlRec {
            name: control.clone(),
            control,
            owner,
            targets: targets.into_iter().map(|(t, _, _)| t).collect(),
        });
    }
    for (h, site) in &wb.hides {
        let key = format!("{}.{}", h.part, h.port);
        if out.hidden.contains(&key) {
            cx.error(
                *site,
                "S102",
                format!("`.hide({key})` hides one input twice"),
                "hide it once",
            );
        } else if page_fed.contains(&key) {
            cx.error(
                *site,
                "S102",
                format!("`.hide({key})`: a page wire feeds this input, so it has no Control of its own to take away"),
                "delete the page wire, or the `.hide`",
            );
        } else if declares(cx, &h.part, &h.port).is_none() {
            cx.error(
                *site,
                "S102",
                format!(
                    "`.hide({key})`: no Control plays `{}`, so there is none to take away",
                    h.port
                ),
                "hide an input its package's `ui` block declares a Control for",
            );
        } else {
            out.hidden.push(key);
        }
    }
    out
}
