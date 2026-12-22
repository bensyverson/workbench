//! The port wires (`[wb.wire]`): one wire to an input, no part wired to itself, a loop broken by a
//! delay, and what each wire's rename and set do to the two sides before they are compared.

use crate::cx::Cx;
use crate::ends::{End, resolve_in, resolve_out, started_refusal};
use crate::fit::{fit, shape_of};
use crate::rings::rings;
use crate::value::{Handle, HandleKind, Sink};
use std::collections::BTreeMap;
use wb_run::SetRec;

/// A port wire that resolved, with the renames and sets that belong to it.
#[derive(Clone, Debug)]
pub struct Planned {
    /// Its index among the workbench's wires.
    pub wire: usize,
    pub from: End,
    pub to: End,
    /// Producer field to consumer field.
    pub renames: Vec<(String, String)>,
    /// A consumer field and its constant, printed and as JSON.
    pub sets: Vec<SetRec>,
    /// The wire fits: its types match, so its frames can be planned.
    pub fits: bool,
}

/// The same input or output, whatever field a handle names.
fn same_port(a: &Handle, b: &Handle) -> bool {
    a.part == b.part && a.port == b.port && a.name == b.name
}

pub fn check(cx: &mut Cx) -> Vec<Planned> {
    let wb = cx.wb;
    // Directions first: a rename is output field then input field, a set is on an input's field. The
    // field handle's type carries no direction, so the composition judges it.
    let mut renames_ok = vec![true; wb.renames.len()];
    for (i, r) in wb.renames.iter().enumerate() {
        if r.from.kind != HandleKind::OutField || r.to.kind != HandleKind::InField {
            renames_ok[i] = false;
            cx.error(
                r.site,
                "S205",
                format!(
                    "`.rename({}, {})`: a rename takes a field of the producer's output, then a field of the consumer's input; `{}` is {} and `{}` is {}",
                    r.from.text(),
                    r.to.text(),
                    r.from.text(),
                    if r.from.kind == HandleKind::OutField { "an output's field" } else { "an input's field" },
                    r.to.text(),
                    if r.to.kind == HandleKind::InField { "an input's field" } else { "an output's field" },
                ),
                "write the output's field first (`<part>.out.<port>.<field>`), then the input's (`<part>.in.<port>.<field>`)",
            );
        }
    }
    let mut sets_ok = vec![true; wb.sets.len()];
    for (i, s) in wb.sets.iter().enumerate() {
        if s.at.kind != HandleKind::InField {
            sets_ok[i] = false;
            cx.error(
                s.site,
                "S207",
                format!(
                    "`.set({}, ...)`: a set gives a field of a consumer's input a constant; `{}` is a field of an output",
                    s.at.text(),
                    s.at.text()
                ),
                "set a field of an input: `<part>.in.<port>.<field>`",
            );
        }
    }
    let mut renames_used = vec![false; wb.renames.len()];
    let mut sets_used = vec![false; wb.sets.len()];

    let mut planned: Vec<Planned> = Vec::new();
    let mut fed: BTreeMap<String, usize> = BTreeMap::new();
    for (i, w) in wb.wires.iter().enumerate() {
        let Sink::Port(to_h) = &w.to else { continue };
        let (Some(from), Some(to)) = (resolve_out(&cx.parts, &w.from), resolve_in(&cx.parts, to_h)) else {
            continue;
        };
        let text = format!("{} -> {}", from.text, key_text(to_h));
        if let Some((why, tip)) = started_refusal(cx.ck, &to) {
            cx.error(w.site, "S112", format!("`{text}`: {why}"), tip);
            continue;
        }
        if from.part == to.part {
            cx.error(
                w.site,
                "S114",
                format!("`{text}` wires part `{}` to itself", cx.parts[from.part].name),
                "wire it to another part, or take what it makes from its own state",
            );
            continue;
        }
        let key = key_text(&to_h.port_only());
        if let Some(first) = fed.get(&key) {
            cx.error(
                w.site,
                "S112",
                format!(
                    "`{text}`: the input `{key}` is wired twice (the first wire is the {} one)",
                    ordinal(*first + 1)
                ),
                "an input takes one wire; to feed one input from several sources, the consumer's package declares a port per declared name",
            );
            continue;
        }
        fed.insert(key, i);
        // The renames and sets of this wire.
        let mine_r: Vec<usize> = (0..wb.renames.len())
            .filter(|&k| renames_ok[k] && same_port(&wb.renames[k].from, &w.from) && same_port(&wb.renames[k].to, to_h))
            .collect();
        let mine_s: Vec<usize> = (0..wb.sets.len())
            .filter(|&k| sets_ok[k] && same_port(&wb.sets[k].at, to_h))
            .collect();
        mine_r.iter().for_each(|&k| renames_used[k] = true);
        mine_s.iter().for_each(|&k| sets_used[k] = true);

        let mut problems = false;
        let shapes = (shape_of(cx.ck, &from, true), shape_of(cx.ck, &to, true));
        let mut renames: Vec<(String, String)> = Vec::new();
        if !mine_r.is_empty() {
            match &shapes {
                (Some((fa, _)), Some((fb, _))) => {
                    let have: Vec<String> = fa.iter().map(|f| f.name.clone()).collect();
                    let want: Vec<String> = fb.iter().map(|f| f.name.clone()).collect();
                    for &k in &mine_r {
                        let r = &wb.renames[k];
                        let (src, dst) = (
                            r.from.field.clone().unwrap_or_default(),
                            r.to.field.clone().unwrap_or_default(),
                        );
                        if !have.contains(&src) {
                            problems = true;
                            cx.error(
                                r.site,
                                "S205",
                                format!(
                                    "`{text}`: the output's record has no field `{src}`; its fields: {}",
                                    Cx::list(&have)
                                ),
                                "rename one of the output's fields",
                            );
                        }
                        if !want.contains(&dst) {
                            problems = true;
                            cx.error(
                                r.site,
                                "S205",
                                format!(
                                    "`{text}`: the input's record takes no field `{dst}`; it takes: {}",
                                    Cx::list(&want)
                                ),
                                "rename into one of the input's fields",
                            );
                        }
                        if let Some((first, _)) = renames.iter().find(|(_, d)| d == &dst) {
                            problems = true;
                            cx.error(
                                r.site,
                                "S205",
                                format!("`{text}`: the rename maps both `{first}` and `{src}` to `{dst}`"),
                                "rename each field to its own name",
                            );
                        }
                        renames.push((src, dst));
                    }
                    for (src, dst) in renames.clone() {
                        let renamed_away = renames.iter().any(|(s, _)| s == &dst);
                        if have.contains(&dst) && !renamed_away && dst != src {
                            problems = true;
                            cx.error(
                                wb.renames[mine_r[renames.iter().position(|r| r.0 == src).unwrap_or(0)]].site,
                                "S205",
                                format!("`{text}`: the rename maps `{src}` to `{dst}`, and the output's record already sends a field `{dst}`"),
                                format!("rename `{dst}` too, or rename `{src}` to another field"),
                            );
                        }
                    }
                }
                _ => {
                    problems = true;
                    for &k in &mine_r {
                        cx.error(
                            wb.renames[k].site,
                            "S205",
                            format!("`{text}`: a rename renames record fields, and this wire carries no record"),
                            "remove the rename",
                        );
                    }
                }
            }
        }
        let mut sets: Vec<SetRec> = Vec::new();
        if !mine_s.is_empty() {
            match &shapes {
                (Some((fa, _)), Some((fb, to_list))) => {
                    let want: Vec<String> = fb.iter().map(|f| f.name.clone()).collect();
                    for &k in &mine_s {
                        let s = &wb.sets[k];
                        let field = s.at.field.clone().unwrap_or_default();
                        let sent = fa.iter().any(|f| {
                            let name = renames
                                .iter()
                                .find(|(a, _)| a == &f.name)
                                .map_or(f.name.as_str(), |(_, b)| b.as_str());
                            name == field
                        });
                        if *to_list {
                            problems = true;
                            cx.error(
                                s.site,
                                "S207",
                                format!("`{text}`: a set gives fields of an Event's record or of a record value, and `{}` is a list's items", to.text),
                                "remove the set",
                            );
                        } else if sent {
                            problems = true;
                            cx.error(
                                s.site,
                                "S208",
                                format!("`{text}`: the output's record sends `{field}`, and a set never overrides a field the producer sends"),
                                format!("remove the set of `{field}`; to replace the producer's field, rename it to another field"),
                            );
                        } else if !want.contains(&field) {
                            problems = true;
                            cx.error(
                                s.site,
                                "S207",
                                format!(
                                    "`{text}`: the input's record takes no field `{field}`; it takes: {}",
                                    Cx::list(&want)
                                ),
                                "set one of the input's fields",
                            );
                        }
                        // The constant's JSON form in its field's type: what the run gives the field.
                        // A field the input does not take was refused above; one whose constant has no
                        // JSON form (only past JSON's depth) is refused here, so no record carries null.
                        let value = match fb.iter().find(|f| f.name == field) {
                            Some(f) => match bench_eval::json::val_to_json(cx.ck, f.ty, &s.value) {
                                Ok(v) => v,
                                Err(why) => {
                                    problems = true;
                                    cx.error(
                                        s.site,
                                        "S211",
                                        format!("`{text}`: the constant for `{field}` has no JSON form, so a seam cannot carry it: {why}"),
                                        "set a smaller value",
                                    );
                                    wb_base::Value::Null
                                }
                            },
                            None => wb_base::Value::Null,
                        };
                        sets.push(SetRec {
                            field,
                            text: s.value.show(),
                            value,
                        });
                    }
                }
                _ => {
                    problems = true;
                    for &k in &mine_s {
                        cx.error(
                            wb.sets[k].site,
                            "S207",
                            format!("`{text}`: a set gives a field of a record, and this wire carries no record into its input"),
                            "remove the set",
                        );
                    }
                }
            }
        }
        let mut fits = !problems;
        if !problems {
            let set_fields: Vec<String> = sets.iter().map(|x| x.field.clone()).collect();
            for m in fit(cx.ck, &from, &to, &renames, &set_fields) {
                fits = false;
                cx.error(w.site, m.code, format!("`{text}`: {}", m.message), fix_for(m.code));
            }
        } else {
            fits = false;
        }
        planned.push(Planned {
            wire: i,
            from,
            to,
            renames,
            sets,
            fits,
        });
    }
    // A rename or a set no wire takes.
    for (k, r) in wb.renames.iter().enumerate() {
        if renames_ok[k] && !renames_used[k] {
            cx.error(
                r.site,
                "S205",
                format!(
                    "`.rename({}, {})`: no wire from `{}` to `{}`; a rename names fields of one wire's record, so an input no wire feeds has nothing to rename",
                    r.from.text(),
                    r.to.text(),
                    r.from.port_only().text(),
                    r.to.port_only().text()
                ),
                "wire the output to the input, or remove the rename",
            );
        }
    }
    for (k, s) in wb.sets.iter().enumerate() {
        if sets_ok[k] && !sets_used[k] {
            cx.error(
                s.site,
                "S207",
                format!(
                    "`.set({}, ...)`: no wire feeds `{}`; a set gives a field of a wire's record a constant",
                    s.at.text(),
                    s.at.port_only().text()
                ),
                "wire an output to the input, or remove the set",
            );
        }
    }
    planned
}

fn key_text(h: &Handle) -> String {
    h.text()
}

fn ordinal(n: usize) -> String {
    match n {
        1 => "first".to_string(),
        2 => "second".to_string(),
        3 => "third".to_string(),
        n => format!("{n}th"),
    }
}

fn fix_for(code: &str) -> String {
    match code {
        "S201" => "wire an output of the same kind as the input; a wire renames and sets fields but does not transform values".to_string(),
        "S202" => "make the two records the same fields: a wire drops nothing and fills nothing; `.rename` a field named differently, `.set` a field the producer lacks".to_string(),
        "S203" => "wire an output whose enum or union has the same members as the input's".to_string(),
        "S204" => "wire a list whose `max` is the input's".to_string(),
        "S209" => "wire a number of the same bounds".to_string(),
        "S210" => "a name kind connects only to itself".to_string(),
        _ => String::new(),
    }
}

/// The loops of undelayed port wires (S115).
pub fn loops(cx: &mut Cx, planned: &[Planned]) {
    let wires = &cx.wb.wires;
    let live: Vec<&Planned> = planned.iter().filter(|p| !wires[p.wire].delay).collect();
    let edges: Vec<(usize, usize)> = live.iter().map(|p| (p.from.part, p.to.part)).collect();
    for path in rings(cx.parts.len(), &edges) {
        let names: Vec<String> = path.iter().map(|&i| cx.parts[i].name.clone()).collect();
        let first = live
            .iter()
            .find(|p| p.from.part == path[0] && p.to.part == path[1])
            .map(|p| wires[p.wire].site);
        cx.error(
            first.flatten(),
            "S115",
            format!("the wires loop with no delayed wire in it: {}", names.join(" -> ")),
            "mark one wire of the loop `delay: true`: its consumer then reads what was sent before the instant",
        );
    }
}
