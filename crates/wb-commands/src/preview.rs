//! `wb preview`: one panel or view of a Bench file's `ui` block laid out on each of its previews, with no browser. A
//! panel prints what does not fit, each with a fix, and with `--png` its picture; a view prints its nodes and gestures.

use crate::bench::{findings_text, internal_output, trap_output};
use crate::help;
use crate::preview_args::{Args, Parsed, parse};
use crate::preview_view::render;
use crate::{Exit, Host, Output};
use bench_check::{Checked, UiEntryKind};
use bench_eval::json::{json_to_val, val_to_json};
use bench_eval::{Budget, Outcome, Program, RunError, UiItem};
use bench_rt::Val;
use bench_syntax::ast::{Decl, ExprKind, UiEntry};
use std::collections::HashSet;
use wb_base::{Value, canonical};
use wb_panel::{Picture, inspect, picture, report};
use wb_ui::measure::{Measurer, PANEL_FACE};
use wb_ui::panel_read::{BoxReader, PanelOptions};

/// The sizes of a preview written as literals: `preview <name>(<width>, <height>)`.
fn sample_size(c: &Checked, item: &UiItem) -> Option<(f64, f64)> {
    let file = c.file(item.block.file);
    let Decl::Ui { entries, .. } = file.parsed.file.decls.get(item.block.index as usize)? else {
        return None;
    };
    let Some(UiEntry::Preview { width, height, .. }) = entries.get(item.entry.index as usize) else {
        return None;
    };
    let side = |e: bench_syntax::ast::ExprId| match file.parsed.ast[e].kind {
        ExprKind::Int { value, .. } => Some(value),
        _ => None,
    };
    Some((side(*width)?, side(*height)?))
}

/// One state laid out: its rows, whether it is clean, and its pictures.
struct Shown {
    name: String,
    header: String,
    lines: Vec<String>,
    clean: bool,
    pictures: Vec<Picture>,
}

fn names(items: &[UiItem], kinds: &[UiEntryKind]) -> String {
    let all: Vec<&str> = items
        .iter()
        .filter(|i| kinds.contains(&i.entry.kind))
        .map(|i| i.entry.name.as_str())
        .collect();
    if all.is_empty() {
        "none".to_string()
    } else {
        all.join(", ")
    }
}

fn run_failed(c: &Checked, host: &dyn Host, text: &str, e: RunError) -> Output {
    match e {
        RunError::Trap(t) => trap_output(c, host, text, &t),
        RunError::Internal(i) => internal_output(c, host, text, i.file, i.span),
        e => Output::fail(Exit::Env, format!("cannot run the preview: {e:?}\n")),
    }
}

/// A sample's state and Program, from calling its `preview`.
fn sample(program: &mut Program, name: &str) -> Result<(Val, Val), String> {
    match program.call_ui(UiEntryKind::Preview, name, Vec::new()) {
        Ok(Outcome::Value(Val::Tuple(ref t))) if t.len() == 2 => Ok((t[0].clone(), t[1].clone())),
        Ok(Outcome::Value(v)) => Err(format!("preview `{name}` gave {}, not (state, Program)", v.show())),
        Ok(Outcome::Failed(v)) => Err(format!("preview `{name}` failed: {}", v.show())),
        Err(e) => Err(format!("preview `{name}`: {e:?}")),
    }
}

/// The names of each picture of each state: `file` alone when there is one picture, else `file` with the state (where
/// several are previewed) and the tab (past the first) before `.png`, then `-2` and up where two would share a name.
fn pictures_named(states: &[Shown], file: &str) -> Vec<Vec<String>> {
    let total: usize = states.iter().map(|s| s.pictures.len()).sum();
    let stem = match file.len().checked_sub(4).filter(|&n| file.is_char_boundary(n)) {
        Some(n) if file[n..].eq_ignore_ascii_case(".png") => &file[..n],
        _ => file,
    };
    let mut taken: HashSet<String> = HashSet::new();
    states
        .iter()
        .map(|s| {
            s.pictures
                .iter()
                .map(|p| {
                    if total == 1 {
                        return file.to_string();
                    }
                    let mut parts = vec![stem.to_string()];
                    if states.len() > 1 {
                        parts.push(s.name.clone());
                    }
                    if !p.suffix.is_empty() {
                        parts.push(p.suffix.clone());
                    }
                    let mut n = 1;
                    loop {
                        let mut named = parts.clone();
                        if n > 1 {
                            named.push(n.to_string());
                        }
                        let path = format!("{}.png", named.join("-"));
                        if taken.insert(path.to_lowercase()) {
                            return path;
                        }
                        n += 1;
                    }
                })
                .collect()
        })
        .collect()
}

fn picture_row(path: &str, p: &Picture) -> String {
    let numbers = if p.problems.is_empty() {
        String::new()
    } else {
        let list: Vec<String> = p.problems.iter().map(usize::to_string).collect();
        format!(
            "  ({} {})",
            if p.problems.len() == 1 { "problem" } else { "problems" },
            list.join(", ")
        )
    };
    format!(
        "picture   {path}{numbers}{}",
        if p.cut { "  (cut: too long to draw)" } else { "" }
    )
}

fn undrawn_row(s: &Shown) -> Option<String> {
    let undrawn = &s.pictures.first()?.undrawn;
    if undrawn.is_empty() {
        return None;
    }
    let named = if undrawn.len() > 4 {
        format!("{} to {}", undrawn[0], undrawn[undrawn.len() - 1])
    } else {
        undrawn.join(", ")
    };
    Some(format!(
        "not drawn {} {}: {named} (a state gets at most {} pictures; the text above covers every tab)",
        undrawn.len(),
        if undrawn.len() == 1 { "tab" } else { "tabs" },
        s.pictures.len()
    ))
}

pub(crate) fn preview_verb(args: &[&str], host: &dyn Host) -> Output {
    let a = match parse(args) {
        Ok(Parsed::Help) => return Output::ok(help::PREVIEW_HELP),
        Ok(Parsed::Run(a)) => a,
        Err(o) => return o,
    };
    let text = match host.read_entry(a.target) {
        Ok(t) => t,
        Err(e) => {
            return Output::fail(
                Exit::Target,
                format!(
                    "cannot read `{}`: {e}. Check the path, then run `wb preview {} {}` again.\n",
                    a.target, a.target, a.view
                ),
            );
        }
    };
    let c = bench_check::check(a.target, &text, host);
    if !c.ok() {
        return Output {
            stdout: findings_text(&c, host, &text, a.target),
            stderr: format!(
                "`{}` does not check, so nothing was previewed. Fix the findings above; `wb bench check {}` shows them again.\n",
                a.target, a.target
            ),
            exit: Exit::Target,
        };
    }
    let mut program = match Program::new(&c, Budget::default()) {
        Ok(p) => p,
        Err(e) => return run_failed(&c, host, &text, e),
    };
    let items = program.ui_items();
    let shows = [UiEntryKind::View, UiEntryKind::Panel];
    let Some(item) = items
        .iter()
        .find(|i| shows.contains(&i.entry.kind) && i.entry.name == a.view)
    else {
        return Output::usage(format!(
            "`{}`'s `ui` block has no view or panel `{}`. Its views and panels: {}.\nGive one of them; `wb show` lists a workbench's.\n",
            a.target,
            a.view,
            names(&items, &shows)
        ));
    };
    let previews: Vec<&UiItem> = items.iter().filter(|i| i.entry.kind == UiEntryKind::Preview).collect();
    if previews.is_empty() {
        return Output::usage(format!(
            "`{}` has no previews, so `{}` has no sample state to be laid out on.\nAdd one to the `ui` block: `preview <sample>(<width>, <height>) -> (<State>, <B>) {{ return (<state>, <B>()) }}` (VIEWS.md `[ui.preview]`).\n",
            a.target, a.view
        ));
    }
    let chosen: Vec<&UiItem> = match a.state {
        None => previews,
        Some(want) => {
            let one: Vec<&UiItem> = previews.iter().copied().filter(|i| i.entry.name == want).collect();
            if one.is_empty() {
                return Output::usage(format!(
                    "`{}` has no preview state `{want}`. Its states: {}.\nGive one of them, or leave `--state` out to preview every one.\n",
                    a.target,
                    names(&items, &[UiEntryKind::Preview])
                ));
            }
            one
        }
    };
    let mut states = Vec::new();
    for preview in chosen {
        match lay(&c, &mut program, &items, item, preview, &a) {
            Ok(s) => states.push(s),
            Err(Stop::Said(why)) => return Output::fail(Exit::No, format!("{why}\n")),
            Err(Stop::Run(e)) => return run_failed(&c, host, &text, e),
        }
    }
    let names = match a.png {
        Some(file) => pictures_named(&states, file),
        None => states.iter().map(|_| Vec::new()).collect(),
    };
    for (s, paths) in states.iter().zip(&names) {
        for (p, path) in s.pictures.iter().zip(paths) {
            if let Err(e) = host.write_file(path, &p.png) {
                return Output::fail(
                    Exit::Target,
                    format!(
                        "cannot write `{path}`: {e}. Check that its folder exists, then run `wb preview {} {}` again.\n",
                        a.target, a.view
                    ),
                );
            }
        }
    }
    let clean = states.iter().all(|s| s.clean);
    let stdout = if a.json {
        json(&a, &states, &names, clean)
    } else {
        let blocks: Vec<String> = states
            .iter()
            .zip(&names)
            .map(|(s, paths)| {
                let mut rows = vec![s.header.clone()];
                rows.extend(s.lines.iter().cloned());
                rows.extend(s.pictures.iter().zip(paths).map(|(p, path)| picture_row(path, p)));
                rows.extend(undrawn_row(s));
                format!("{}\n", rows.join("\n"))
            })
            .collect();
        blocks.join("\n")
    };
    Output {
        stdout,
        stderr: String::new(),
        exit: if clean { Exit::Ok } else { Exit::No },
    }
}

fn json(a: &Args, states: &[Shown], names: &[Vec<String>], clean: bool) -> String {
    let rows = |lines: &[String]| Value::Array(lines.iter().cloned().map(Value::string).collect());
    let shown = states.iter().zip(names).map(|(s, paths)| {
        let pictures = s.pictures.iter().zip(paths).map(|(p, path)| {
            Value::object([
                ("path", Value::string(path.clone())),
                (
                    "problems",
                    Value::Array(p.problems.iter().map(|n| Value::Number(*n as f64)).collect()),
                ),
                ("cut", Value::Bool(p.cut)),
            ])
        });
        Value::object([
            ("name", Value::string(s.name.clone())),
            ("header", Value::string(s.header.clone())),
            ("clean", Value::Bool(s.clean)),
            ("lines", rows(&s.lines)),
            ("pictures", Value::Array(pictures.collect())),
        ])
    });
    canonical(&Value::object([
        ("ok", Value::Bool(clean)),
        ("target", Value::string(a.target)),
        ("view", Value::string(a.view)),
        ("states", Value::Array(shown.collect())),
    ])) + "\n"
}

/// Why a preview gave no state: a sentence, or the run's own failure.
enum Stop {
    Said(String),
    Run(RunError),
}

/// One preview: call it, call the view on what it gave, and lay the result out.
fn lay(
    c: &Checked,
    program: &mut Program,
    items: &[UiItem],
    item: &UiItem,
    preview: &UiItem,
    a: &Args,
) -> Result<Shown, Stop> {
    let (w, h) = a.size.or_else(|| sample_size(c, preview)).unwrap_or((360.0, 240.0));
    let name = preview.entry.name.clone();
    let failed = Stop::Said;
    let (st, p) = sample(program, &name).map_err(failed)?;
    // The View a host would hand it: no time, a live run, the extent of its frame.
    let sig = item
        .entry
        .sig
        .as_ref()
        .ok_or_else(|| failed("the view has no signature".into()))?;
    let view_ty = sig
        .params
        .get(2)
        .map(|q| q.ty)
        .ok_or_else(|| failed("the view takes no View".into()))?;
    let mut fields = vec![
        ("time", Value::Number(0.0)),
        ("paused", Value::Bool(false)),
        ("live", Value::Bool(true)),
    ];
    let mut extent = None;
    if let Some(frame) = &item.entry.frame {
        let f = items
            .iter()
            .find(|i| i.entry.kind == UiEntryKind::Frame && &i.entry.name == frame)
            .ok_or_else(|| {
                failed(format!(
                    "the view draws in frame `{frame}`, which the `ui` block does not declare"
                ))
            })?;
        let got = program.call_ui(UiEntryKind::Frame, frame, vec![st.clone(), p.clone()]);
        let Ok(Outcome::Value(v)) = got else {
            return Err(failed(format!("frame `{frame}` gave no extent: {got:?}")));
        };
        let ty = f
            .entry
            .sig
            .as_ref()
            .map(|s| s.ret)
            .ok_or_else(|| failed("the frame has no signature".into()))?;
        fields.push(("extent", val_to_json(c, ty, &v).map_err(failed)?));
        extent = Some(v);
    }
    let view = json_to_val(c, view_ty, &Value::object(fields)).map_err(failed)?;
    let val = match program.call_ui(item.entry.kind, a.view, vec![st, p, view]) {
        Ok(Outcome::Value(v)) => v,
        Ok(Outcome::Failed(v)) => return Err(failed(format!("`{}` failed: {}", a.view, v.show()))),
        Err(e) => return Err(Stop::Run(e)),
    };
    if item.entry.kind == UiEntryKind::View {
        let r = render(c, &val, extent.as_ref()).map_err(failed)?;
        return Ok(Shown {
            header: format!("{} · state {name}", a.view),
            name,
            lines: r.lines,
            clean: r.clean,
            pictures: Vec::new(),
        });
    }
    let read = BoxReader::new(c)
        .read(&val, &PanelOptions::default())
        .map_err(|e| failed(format!("`{}` returned no Box: {e:?}", a.view)))?;
    let measurer = Measurer::monospace();
    let inspected = inspect(&read.node, w, h, &measurer.probe(PANEL_FACE))
        .map_err(|e| failed(format!("the cell {w}x{h} is not a size: {e}")))?;
    let (lines, clean) = report(&inspected);
    let pictures = if a.png.is_some() {
        picture(&inspected)
    } else {
        Vec::new()
    };
    Ok(Shown {
        header: format!("{} · state {name} · {w}x{h}", a.view),
        name,
        lines,
        clean,
        pictures,
    })
}
