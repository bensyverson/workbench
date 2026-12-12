//! Resolving the element a gesture is aimed at (the wb run design, section 3): `el=`, `grip=`, `label=` or `view=` with
//! `at=`, over the trees `addressing` indexes.

use super::Status;
use super::addressing::{Entry, HIT_RADIUS, Takes, Target, View, to_px, views};
use super::codes::UNRESOLVED;
use super::hit;
use super::host::Host;
use super::print::quote_always;

pub(super) fn unresolved(message: String, tip: String) -> Status {
    Status::error(UNRESOLVED, message, tip)
}

/// The point `x,y` an argument writes.
pub(super) fn point_arg(name: &str, text: &str) -> Result<[f64; 2], Status> {
    let bad = || {
        unresolved(
            format!("`{name}={text}` is not a point"),
            format!("write two numbers, `{name}=<x>,<y>`, in the view's frame units"),
        )
    };
    let (x, y) = text.split_once(',').ok_or_else(bad)?;
    match (x.trim().parse::<f64>(), y.trim().parse::<f64>()) {
        (Ok(x), Ok(y)) if x.is_finite() && y.is_finite() => Ok([x, y]),
        _ => Err(bad()),
    }
}

/// A short list of what could be meant, for a tip.
pub(super) fn some(items: impl IntoIterator<Item = String>) -> String {
    let all: Vec<String> = items.into_iter().collect();
    let shown: Vec<&str> = all.iter().take(8).map(String::as_str).collect();
    let more = all.len().saturating_sub(shown.len());
    if more > 0 {
        format!("{}, and {more} more", shown.join(", "))
    } else {
        shown.join(", ")
    }
}

/// A target a pointer can reach: one a transform the hit test cannot honor sits on, or one another element covers all of,
/// is refused with the reason, not pressed where it is not.
fn aimed(t: Target) -> Result<Target, Status> {
    let e = &t.entry;
    if e.takes == Takes::Nothing {
        return Ok(t);
    }
    if let Some(step) = &e.refusal {
        return Err(unresolved(
            format!(
                "`{}` is under `transform` `{step}`, which a headless pointer cannot be aimed through",
                e.path
            ),
            "use a transform of translate, scale or a quarter-turn rotate, or draw the element in the view's own units"
                .to_owned(),
        ));
    }
    if let Some(over) = &e.covered_by {
        return Err(unresolved(
            format!("`{}` is covered by `{over}`: a pointer cannot reach it", e.path),
            format!("`el={over}` is what a person's pointer finds there"),
        ));
    }
    Ok(t)
}

/// `t`, unless a layer drawn over its view takes every point of it that its own view shows: a stacked pane's layers cover
/// each other as a pane's pointer finds them, and the check inside one view (`aimed`) cannot see across.
fn aimed_in(views: &[View], v: &View, t: Target) -> Result<Target, Status> {
    let t = aimed(t)?;
    let e = &t.entry;
    if e.takes == Takes::Nothing || e.regions.is_empty() {
        return Ok(t);
    }
    let Some(me) = views.iter().position(|w| std::ptr::eq(w, v)) else {
        return Ok(t);
    };
    let above: Vec<&View> = views[me + 1..].iter().filter(|w| w.pane == v.pane).collect();
    if above.is_empty() {
        return Ok(t);
    }
    // what a person's pointer finds there: the topmost layer over it that holds the point, by the element it hits, or
    // `None` for a layer that takes every hit and has no element there
    let over = |p: [f64; 2]| {
        let px = v.to_pane(p);
        above.iter().rev().find_map(|w| {
            w.under(px)
                .map(|j| Some(w.entries[j].path.clone()))
                .or_else(|| w.walls(px).then_some(None))
        })
    };
    // the points of it to try: the edges of what is drawn over it, in its own layer and above, cut it into cells
    let mut rivals = v
        .entries
        .iter()
        .position(|o| o.path == e.path)
        .map(|i| hit::rivals(&v.entries, None, i))
        .unwrap_or_default();
    rivals.extend(above.iter().flat_map(|w| w.boxes_in(v)));
    let tries = hit::candidates(e, &rivals);
    // a point of it the layers above leave bare, and that its own layer gives it
    let shows = tries.iter().any(|p| {
        hit::under(&v.entries, v.solid, None, *p).is_some_and(|i| v.entries[i].path == e.path) && over(*p).is_none()
    });
    if shows {
        return Ok(t);
    }
    let top = tries.first().and_then(|p| over(*p));
    match top {
        Some(Some(path)) => Err(unresolved(
            format!("`{}` is covered by `{path}`: a pointer cannot reach it", e.path),
            format!("`el={path}` is what a person's pointer finds there"),
        )),
        Some(None) => Err(unresolved(
            format!(
                "`{}` is covered by a layer drawn over it that takes every hit in its box: a pointer cannot reach it",
                e.path
            ),
            "set that layer's `hits` to `.marked` or `.none`".to_owned(),
        )),
        None => Ok(t),
    }
}

/// The element a command names, or the refusal that says why none.
pub(super) fn resolve(host: &Host, cmd: &wb_verbs::Command) -> Result<Target, Status> {
    let views = views(host);
    let pane_known = || some(views.iter().map(|v| v.pane.clone()));
    let target = |v: &View, e: &Entry, point: Option<[f64; 2]>| Target {
        entry: e.clone(),
        extent: v.extent,
        size: v.size,
        point: point.or(e.point),
    };
    if let Some(path) = cmd.get("el").map(super::print::book_path) {
        let path = path.as_str();
        let pane = views
            .iter()
            .map(|v| v.pane.as_str())
            .filter(|p| path == *p || path.starts_with(&format!("{p}/")))
            .max_by_key(|p| p.len());
        let Some(pane) = pane else {
            return Err(unresolved(
                format!("`el={path}` names no view"),
                format!(
                    "an element starts with its view's pane: {}; `names` lists them",
                    pane_known()
                ),
            ));
        };
        let found: Vec<(&View, &Entry)> = views
            .iter()
            .filter(|v| v.pane == pane)
            .flat_map(|v| v.entries.iter().map(move |e| (v, e)))
            .filter(|(_, e)| e.path == path)
            .collect();
        return match found.as_slice() {
            [(v, e)] => aimed_in(&views, v, target(v, e, None)),
            [] => {
                // the nearest path that exists, and what is under it
                let mut up = path.to_owned();
                let kids = loop {
                    let Some((head, _)) = up.rsplit_once('/') else {
                        break Vec::new();
                    };
                    up = head.to_owned();
                    let under: Vec<String> = views
                        .iter()
                        .filter(|v| v.pane == pane)
                        .flat_map(|v| &v.entries)
                        .filter(|e| e.path.rsplit_once('/').is_some_and(|(h, _)| h == up))
                        .map(|e| e.path.clone())
                        .collect();
                    if !under.is_empty() {
                        break under;
                    }
                };
                Err(unresolved(
                    format!("no element `{path}`"),
                    format!("under `{up}` there are {}; `names` lists them", some(kids)),
                ))
            }
            // a path in several stacked layers: the layer drawn last is the one a pointer finds, so it is the one named
            many => {
                let (v, e) = many
                    .iter()
                    .rev()
                    .find(|(_, e)| e.takes != Takes::Nothing)
                    .unwrap_or(&many[many.len() - 1]);
                aimed_in(&views, v, target(v, e, None))
            }
        };
    }
    if let Some(address) = cmd.get("grip") {
        let found: Vec<(&View, &Entry)> = views
            .iter()
            .flat_map(|v| v.entries.iter().map(move |e| (v, e)))
            .filter(|(_, e)| e.writes.iter().any(|w| w == address))
            .collect();
        return match found.as_slice() {
            [(v, e)] => aimed_in(&views, v, target(v, e, None)),
            [] => {
                let all = views.iter().flat_map(|v| &v.entries).flat_map(|e| e.writes.clone());
                Err(unresolved(
                    format!("no Grip writes `{address}`"),
                    format!("the Grips write {}", some(all)),
                ))
            }
            many => Err(unresolved(
                format!("{} Grips write `{address}`", many.len()),
                format!(
                    "address one by its path: {}",
                    some(many.iter().map(|(_, e)| format!("el={}", e.path)))
                ),
            )),
        };
    }
    let wanted_view = cmd.get("view").map(super::print::book_spelling);
    let wanted_view = wanted_view.as_deref();
    let scoped: Vec<&View> = match wanted_view {
        Some(name) => {
            let v: Vec<&View> = views.iter().filter(|v| v.pane == name).collect();
            if v.is_empty() {
                return Err(unresolved(
                    format!("no view `{name}`"),
                    format!("the views are {}", pane_known()),
                ));
            }
            v
        }
        None => views.iter().collect(),
    };
    if let Some(text) = cmd.get("label") {
        let hits: Vec<(&View, &Entry)> = scoped
            .iter()
            .flat_map(|v| v.entries.iter().map(move |e| (*v, e)))
            .filter(|(_, e)| e.takes != Takes::Nothing && e.label.as_deref() == Some(text))
            .collect();
        // an element that holds another with the same label is the outer of the two: the inner one is what is pressed
        let hits: Vec<(&View, &Entry)> = hits
            .iter()
            .filter(|(v, e)| {
                !hits
                    .iter()
                    .any(|(w, o)| std::ptr::eq(*v, *w) && o.path.starts_with(&format!("{}/", e.path)))
            })
            .copied()
            .collect();
        return match hits.as_slice() {
            [(v, e)] => aimed_in(&views, v, target(v, e, None)),
            [] => {
                let labels = scoped
                    .iter()
                    .flat_map(|v| &v.entries)
                    .filter(|e| e.takes != Takes::Nothing)
                    .filter_map(|e| e.label.as_deref().map(quote_always));
                Err(unresolved(
                    format!("no element labeled \"{text}\""),
                    format!("the labels are {}; `names` lists them", some(labels)),
                ))
            }
            many => Err(unresolved(
                format!("{} elements are labeled \"{text}\"", many.len()),
                format!(
                    "address one by its path: {}",
                    some(many.iter().map(|(_, e)| format!("el={}", e.path)))
                ),
            )),
        };
    }
    // by place: the nearest element that takes a gesture, landed within `HIT_RADIUS`; else the view's own box
    let text = cmd.get("at").unwrap_or("");
    let at = point_arg("at", text)?;
    // the layers of one stacked pane: the topmost layer with an element at the point takes it, else the top layer
    let layers = scoped.len() > 1 && scoped.iter().all(|v| v.pane == scoped[0].pane);
    // `at` is a point of the bottom layer's frame; the layers cover the pane's pixels, each in its own frame and y direction
    let (v, at): (&View, [f64; 2]) = match scoped.as_slice() {
        [v] => (v, at),
        many if layers => {
            let px = many[0].to_pane(at);
            let v = many
                .iter()
                .rev()
                .find(|v| v.under(px).is_some() || v.walls(px))
                .unwrap_or(&many[many.len() - 1]);
            (v, v.local(px))
        }
        _ => {
            return Err(unresolved(
                format!("{} views are named `{}`", scoped.len(), wanted_view.unwrap_or("")),
                "name one view with `view=<pane>`".to_owned(),
            ));
        }
    };
    // under the point: the topmost element whose drawn shapes hold it; else the nearest landed within `HIT_RADIUS`
    let px = to_px(v.extent.as_ref(), v.size, at);
    let near = hit::under(&v.entries, v.solid, None, at)
        .map(|i| &v.entries[i])
        .or_else(|| {
            v.entries
                .iter()
                .filter(|e| e.takes != Takes::Nothing)
                .filter_map(|e| {
                    let p = to_px(v.extent.as_ref(), v.size, e.point?);
                    let d = ((p[0] - px[0]).powi(2) + (p[1] - px[1]).powi(2)).sqrt();
                    (d <= HIT_RADIUS).then_some((d, e))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, e)| e)
        })
        .unwrap_or(&v.entries[0]);
    Ok(target(v, near, Some(at)))
}

/// The nearest node at or above the element that listens to `kind`.
pub(super) fn listener(t: &Target, kind: u32) -> Option<u32> {
    t.entry.chain.iter().find(|(_, k)| k.contains(&kind)).map(|(id, _)| *id)
}
