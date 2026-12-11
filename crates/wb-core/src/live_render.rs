//! A view of the live Program as the page shows it: run on the state in force, read, landed (Grips of a target the
//! text cannot write drawn disabled) and diffed against what the page holds. The call a host makes of a `ui`
//! entry, as `wb-ui`'s render check does (`render_check.rs`, which keeps its own copy private).

use crate::live_host::RunHost;
use bench_check::{Checked, FileId, TyId, UiEntryKind};
use bench_eval::json::{json_to_val, val_to_json};
use bench_eval::{Outcome, Program, RunError, UiItem, Val};
use bench_rt::fmt::js_f64;
use std::cell::RefCell;
use wb_abi::Patch;
use wb_base::{OffsetMap, Span, Value};
use wb_ui::control_input::{bind_target, play_control, play_shows};
use wb_ui::controls::{Control, Field};
use wb_ui::findings::{Finding, duplicate_keys};
use wb_ui::grip_desk::{mark_disabled, mark_grips};
use wb_ui::grip_target::read_move;
use wb_ui::grips::{GripDrag, GripHost, bound_range, bound_value, slider_state};
use wb_ui::land::land;
use wb_ui::lower::{InputRange, OptionSpec, Options};
use wb_ui::node::{Element, Extent, Node, Value as NodeValue};
use wb_ui::panel_read::{BoxReader, PanelOptions, Read as PanelRead};
use wb_ui::read::Reader;
use wb_ui::view::View;

/// What a view's run gave: its nodes and the extent of its frame.
pub(crate) struct Drawn {
    pub node: Node,
    pub extent: Option<Extent>,
}

/// Where a span is, as a person reads it: the file's path and its line and column (`wb bench`'s own place, without a
/// package host).
fn place(ck: &Checked, file: FileId, span: Span) -> String {
    let f = ck.file(file);
    match OffsetMap::new(&f.text).position(span.start) {
        Some(p) => format!("{}:{}:{}", f.path, p.line, p.column + 1),
        None => format!("{}:@{}", f.path, span.start),
    }
}

/// A run error as a person reads: a trap's kind, what it means and where it happened (the CLI's `trap <kind>: <message>`
/// line), never Rust's debug text.
fn say(ck: &Checked, e: &RunError) -> String {
    match e {
        RunError::Trap(t) => format!(
            "trap {}: {} at {}{}",
            t.kind.code(),
            t.kind.message(),
            place(ck, t.file, t.span),
            if t.function.is_empty() {
                String::new()
            } else {
                format!(" in `{}`", t.function)
            }
        ),
        RunError::Internal(i) => format!(
            "the interpreter does not run this form at {} (a kit bug)",
            place(ck, i.file, i.span)
        ),
        RunError::NotChecked => "the program has findings, so it does not run".to_string(),
        RunError::NoSuchFunction(n) => format!("there is no function `{n}`"),
        RunError::DataFile { name, message, .. } => {
            format!("the file `{name}` cannot be read: {message}")
        }
        RunError::Arity { expected, got } => {
            format!("the call takes {expected} arguments, not {got}")
        }
    }
}

/// Calls the entry `name` (a view or a panel) of the part `part`'s `ui` blocks on `state` and the Program value `program_value`, with
/// the `View` a host hands it: a live run at no time, and the extent of its frame. Gives what it returned and the
/// frame's extent value.
fn call_entry(
    ck: &Checked,
    program: &mut Program,
    part: &str,
    kind: UiEntryKind,
    name: &str,
    state: &Val,
    program_value: &Val,
) -> Result<(Val, Option<Val>), String> {
    let root = program.root_of(part).ok_or_else(|| format!("no part `{part}`"))?;
    let items = program.ui_items_of(root);
    let item = items
        .iter()
        .find(|i| i.entry.kind == kind && i.entry.name == name)
        .ok_or_else(|| format!("no entry `{name}`"))?;
    let view_ty: TyId = item
        .entry
        .sig
        .as_ref()
        .and_then(|s| s.params.get(2).map(|q| q.ty))
        .ok_or_else(|| format!("view `{name}` takes no View"))?;
    let mut fields = vec![
        ("time", Value::Number(0.0)),
        ("paused", Value::Bool(false)),
        ("live", Value::Bool(true)),
    ];
    let mut extent_val = None;
    if let Some(frame) = &item.entry.frame {
        let got = program
            .call_ui(
                root,
                UiEntryKind::Frame,
                frame,
                vec![state.clone(), program_value.clone()],
            )
            .map_err(|e| format!("frame `{frame}` stopped: {}", say(ck, &e)))?;
        let Outcome::Value(v) = got else {
            return Err(format!("frame `{frame}` failed"));
        };
        if let Some(ret) = frame_ret(&items, frame)
            && let Ok(j) = val_to_json(ck, ret, &v)
        {
            fields.push(("extent", j));
        }
        extent_val = Some(v);
    }
    let view_val = json_to_val(ck, view_ty, &Value::object(fields))?;
    let out = program
        .call_ui(root, kind, name, vec![state.clone(), program_value.clone(), view_val])
        .map_err(|e| format!("`{name}` stopped: {}", say(ck, &e)))?;
    let Outcome::Value(val) = out else {
        return Err(format!("`{name}` failed"));
    };
    Ok((val, extent_val))
}

/// Calls the view `name` and reads its nodes.
pub(crate) fn draw(
    ck: &Checked,
    program: &mut Program,
    part: &str,
    name: &str,
    state: &Val,
    program_value: &Val,
) -> Result<Drawn, String> {
    let (val, extent_val) = call_entry(ck, program, part, UiEntryKind::View, name, state, program_value)?;
    let root = program.root_of(part).ok_or_else(|| format!("no part `{part}`"))?;
    let reader = Reader::new(ck);
    let node = reader
        .node(&val)
        .map_err(|e| format!("the nodes of `{name}` cannot be read: {e:?}"))?;
    let frame = program
        .ui_items_of(root)
        .iter()
        .find(|i| i.entry.kind == UiEntryKind::View && i.entry.name == name)
        .and_then(|i| i.entry.frame.clone());
    let extent = extent_val
        .as_ref()
        .zip(frame.as_deref())
        .and_then(|(v, frame)| reader.extent_of(v, root, frame).ok());
    Ok(Drawn { node, extent })
}

/// Calls the panel `name` and reads its `Box`, with the Controls its sliders take their ranges from and, for a slider
/// bound to a target, the bounds and literal the Grip host gives (`wb_ui::grips::slider_state`, the one reader).
pub(crate) fn draw_panel(
    host: &mut RunHost<'_, '_>,
    part: &str,
    name: &str,
    state: &Val,
    program_value: &Val,
    controls: &[Control],
) -> Result<PanelRead, String> {
    let ck = host.cache.checked();
    let (val, _) = host
        .cache
        .with(|ck, p| call_entry(ck, p, part, UiEntryKind::Panel, name, state, program_value))?;
    let host = RefCell::new(host);
    let target_state = |address: &str| slider_state(&mut **host.borrow_mut(), address);
    let opts = PanelOptions {
        controls,
        target_of: Some(&target_state),
    };
    BoxReader::new(&ck)
        .read(&val, &opts)
        .map_err(|e| format!("the Box of `{name}` cannot be read: {e:?}"))
}

fn frame_ret(items: &[UiItem], frame: &str) -> Option<TyId> {
    items
        .iter()
        .find(|i| i.entry.kind == UiEntryKind::Frame && i.entry.name == frame)
        .and_then(|i| i.entry.sig.as_ref().map(|s| s.ret))
}

/// Shows `drawn` in `view`: landed, each Grip of a target the text cannot write marked `wb-disabled` (`[grip.disabled]`),
/// and diffed. Gives the patches and the render check's findings of this render.
pub(crate) fn show(
    view: &mut View,
    ck: &Checked,
    host: &mut RunHost<'_, '_>,
    drawn: &Drawn,
    files: &[Control],
) -> Result<(Vec<Patch>, Vec<Finding>), String> {
    // a native input a view binds to a target shows the target's value now, and one it plays shows what the view
    // printed for it (`[gesture.play]`)
    let landed = {
        let cell = RefCell::new(&mut *host);
        let value = |e: &Element| -> Option<String> {
            let Some(NodeValue::Gesture(g)) = e.attrs.get("on") else {
                return None;
            };
            if let Some(shown) = play_shows(ck, g) {
                return Some(shown);
            }
            let address = bind_target(ck, g)?;
            let mut host = cell.borrow_mut();
            if let Some(n) = bound_value(&mut **host, &address) {
                return Some(js_f64(n));
            }
            // a `select` shows its choice by the option it marks, not by a value
            if e.tag.name() == "select" {
                return None;
            }
            let base = host.in_force().text;
            match host.field_at(&base, &address)? {
                Field::Str(s) | Field::Member(s) => Some(s),
                _ => None,
            }
        };
        // a `select` bound to an enum target lists its members, the one in force selected (`[gesture.options]`)
        let options = |e: &Element| -> Option<Vec<OptionSpec>> {
            if e.tag.name() != "select" {
                return None;
            }
            let Some(NodeValue::Gesture(g)) = e.attrs.get("on") else {
                return None;
            };
            let address = bind_target(ck, g)?;
            let mut host = cell.borrow_mut();
            let base = host.in_force().text;
            let members = host.members_at(&base, &address)?;
            let now = host.field_at(&base, &address);
            Some(
                members
                    .into_iter()
                    .map(|m| OptionSpec {
                        selected: matches!(&now, Some(Field::Member(n)) if *n == m),
                        text: wb_ui::controls_multi::readable(&m),
                        value: m,
                    })
                    .collect(),
            )
        };
        // a number or range input takes the target's range where the element names none (`[gesture.range]`);
        // one that plays a Control takes its Control's record instead (`[control.record]`, as the generated form's
        // slider and a panel's play slider do), for a shows path is a plain field and carries no range
        let range = |e: &Element| -> Option<InputRange> {
            let Some(NodeValue::Gesture(g)) = e.attrs.get("on") else {
                return None;
            };
            let numeric = matches!(
                e.attrs.get("kind"),
                Some(NodeValue::Member(k)) if k == "range" || k == "number"
            );
            if let Some(address) = bind_target(ck, g).filter(|_| numeric) {
                return Some(bound_range(&mut **cell.borrow_mut(), &address));
            }
            let name = play_control(ck, g).filter(|_| numeric)?;
            let c = files.iter().find(|c| c.name == name)?;
            let (lo, hi) = c.value_range()?;
            Some(InputRange {
                min: lo.is_finite().then_some(lo),
                max: hi.is_finite().then_some(hi),
                step: c.step(),
            })
        };
        let opts = Options {
            value_of: Some(&value),
            options_of: Some(&options),
            range_of: Some(&range),
            files: None,
        };
        land(&drawn.node, drawn.extent.as_ref(), &opts)
    };
    let mut findings = landed.findings;
    findings.extend(duplicate_keys(&drawn.node));
    let mut dom = landed.dom;
    mark_grips(&mut dom, &mut |g| read_move(ck, g).ok());
    wb_ui::file_gestures::mark_files(&mut dom, files);
    mark_disabled(&mut dom, &mut |g| {
        let mv = read_move(ck, g).ok()?;
        GripDrag::disabled(host, &mv)
    });
    let patches = view
        .show(dom)
        .map_err(|t| format!("the view makes {} nodes, more than a view may hold", t.nodes))?;
    Ok((patches, findings))
}
