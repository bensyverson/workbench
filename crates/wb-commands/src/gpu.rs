//! `wb gpu`: a Bench surface's GLSL, the way it is sent to the page, and what the IR interpreter says each pixel is; with a
//! readback, whether the GPU agrees within the kit's figure (`bench_gpu::compare`). The verb runs nothing on a GPU: a driver
//! (scripts/gpu-parity) draws the shader in a browser and hands the floats back.

use crate::bench::findings_text;
use crate::gpu_args::{Args, Parsed, parse};
use crate::gpu_cost::{CostAt, cost_at};
use crate::gpu_reference::{Froms, reference};
use crate::help;
use crate::view_call::{Stop, call_view};
use crate::{Exit, Host, Output};
use bench_check::{Checked, UiEntryKind};
use bench_eval::{Budget, Program, find_programs};
use bench_gpu::compare::{RefSet, Reference, compare};
use bench_gpu::{GType, UniformSource};
use bench_rt::Val;
use wb_base::{Literal, Value, canonical};
use wb_run::{Run, RunOptions};
use wb_ui::lower::Options;
use wb_ui::read::Reader;
use wb_ui::surface::{Shader, Surfaces};
use wb_ui::view::View;

/// One param set built: the shader as the page is sent it, and what the interpreter needs of the canvas.
pub(crate) struct Built {
    pub(crate) shader: Shader,
    pub(crate) frame: [f64; 4],
    pub(crate) program: String,
    pub(crate) view: String,
    pub(crate) label: String,
    /// The static estimate of the shader, the same for every set.
    pub(crate) cost: CostAt,
}

fn failed(exit: Exit, why: impl Into<String>) -> Output {
    Output::fail(exit, why.into())
}

/// `text` checked, or the findings as the verb's refusal.
fn checked(a: &Args, text: &str, host: &dyn Host) -> Result<Checked, Output> {
    let c = bench_check::check(a.target, text, host);
    if c.ok() {
        return Ok(c);
    }
    Err(Output {
        stdout: findings_text(&c, host, text, a.target),
        stderr: format!(
            "`{}` does not check, so no surface was read. Fix the findings above; `wb bench check {}` shows them again.\n",
            a.target, a.target
        ),
        exit: Exit::Target,
    })
}

/// One text for each param set: the file's text with each `(name, value)` of the set written into the Program's params
/// the way a slider writes them. A lifted lambda's name is its declaration's and its number there, not its offset, so a
/// longer literal does not change the shader.
fn set_texts(a: &Args, text: &str, host: &dyn Host) -> Result<Vec<String>, Output> {
    if a.sets.iter().all(Vec::is_empty) {
        return Ok(vec![text.to_string(); a.sets.len()]);
    }
    let c = checked(a, text, host)?;
    let mut program = Program::new(&c, Budget::default())
        .map_err(|e| failed(Exit::Env, format!("cannot build `{}`: {e:?}\n", a.target)))?;
    let name = pick_program(a, &c)?;
    // per set, per param: the literal's range in the file and the text to put there
    let mut written: Vec<Vec<wb_base::Edit>> = Vec::new();
    for set in &a.sets {
        let mut edits = Vec::new();
        for (param, value) in set {
            let address = if param.contains('.') {
                (*param).to_string()
            } else {
                format!("{name}.{param}.value")
            };
            let owned = text.to_string();
            let w = program
                .write_back(&address, Literal::F64(*value), &|f| (f.0 == 0).then(|| owned.clone()))
                .map_err(|r| {
                    failed(
                        Exit::Usage,
                        format!(
                            "cannot set `{param}` to {value}: {}, {}. `--set` writes the literal in the file's `param(...)`, so it needs one, within its `in:` range.\n",
                            r.code(),
                            r.meaning()
                        ),
                    )
                })?;
            // two names for one literal (`angle` and `swirl.angle.value`) would leave the last written to the first's say
            if edits.iter().any(|e: &wb_base::Edit| e.range == w.edit.range) {
                return Err(Output::usage(format!(
                    "`--set` names the literal of `{param}` twice in one set; give each param once, or use another `--set` for another value.\n"
                )));
            }
            edits.push(w.edit);
        }
        written.push(edits);
    }
    let mut texts = Vec::new();
    for edits in &written {
        let mut sorted: Vec<&wb_base::Edit> = edits.iter().collect();
        sorted.sort_by_key(|e| std::cmp::Reverse(e.range.start));
        let mut out = text.to_string();
        for e in sorted {
            out.replace_range(e.range.start..e.range.end, &e.text);
        }
        texts.push(out);
    }
    Ok(texts)
}

fn pick_program(a: &Args, c: &Checked) -> Result<String, Output> {
    let all: Vec<String> = find_programs(c).into_iter().map(|(n, _)| n).collect();
    match a.program {
        Some(p) if all.iter().any(|n| n == p) => Ok(p.to_string()),
        Some(p) => Err(Output::usage(format!(
            "`{}` has no Program `{p}`. Its Programs: {}.\n",
            a.target,
            if all.is_empty() {
                "none".to_string()
            } else {
                all.join(", ")
            }
        ))),
        None => all.into_iter().next().ok_or_else(|| {
            Output::usage(format!(
                "`{}` holds no Program (a top-level `pub let` of a language's builder), so it has no view to draw.\n",
                a.target
            ))
        }),
    }
}

/// One set built: the file's text with the set written in, its view run on the Program's state, and the surface read.
fn build(a: &Args, text: &str, set: &[(&str, f64)], host: &dyn Host) -> Result<Built, Output> {
    let c = checked(a, text, host)?;
    let name = pick_program(a, &c)?;
    let mut program = Program::new(&c, Budget::default())
        .map_err(|e| failed(Exit::Env, format!("cannot build `{}`: {e:?}\n", a.target)))?;
    let root = program
        .root_of(&name)
        .ok_or_else(|| failed(Exit::Env, format!("the Program `{name}` has no language\n")))?;
    let items = program.ui_items_of(root);
    let views: Vec<&bench_eval::UiItem> = items
        .iter()
        .filter(|i| i.entry.kind == UiEntryKind::View && a.view.is_none_or(|v| v == i.entry.name))
        .collect();
    if views.is_empty() {
        return Err(Output::usage(format!(
            "`{}` has no view{}. Its views: {}.\n",
            a.target,
            a.view.map_or(String::new(), |v| format!(" `{v}`")),
            items
                .iter()
                .filter(|i| i.entry.kind == UiEntryKind::View)
                .map(|i| i.entry.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        )));
    }
    let pv: Val = program
        .program_value(&name)
        .cloned()
        .ok_or_else(|| failed(Exit::Env, format!("the Program `{name}` has no value\n")))?;
    let state = Run::start(&c, &name, RunOptions::default())
        .map_err(|e| failed(Exit::No, format!("`{name}` did not start: {} {}\n", e.code, e.message)))?
        .state();
    let mut seen = 0usize;
    for item in views {
        let (val, extent) = match call_view(&c, &mut program, &items, item, &state, &pv) {
            Ok(x) => x,
            Err(Stop::Said(why)) => return Err(failed(Exit::No, format!("{why}\n"))),
            Err(Stop::Run(e)) => return Err(failed(Exit::No, format!("`{}` stopped: {e:?}\n", item.entry.name))),
        };
        let reader = Reader::new(&c);
        let node = reader
            .node(&val)
            .map_err(|e| failed(Exit::No, format!("the view's result is no node: {e:?}\n")))?;
        let extent = extent
            .zip(item.entry.frame.as_deref())
            .and_then(|(v, frame)| reader.extent_of(&v, item.root, frame).ok());
        let mut view = View::new(1, wb_abi::schema::VIEW_NODE_BASE, 1_000_000);
        view.render(&node, extent.as_ref(), &Options::default()).map_err(|t| {
            failed(
                Exit::No,
                format!("the view made {} nodes, more than a view can hold\n", t.nodes),
            )
        })?;
        let canvases = view.canvases();
        if let Some(at) = a.surface.checked_sub(seen).and_then(|i| canvases.get(i)) {
            let mut surfaces = Surfaces::new();
            let shader = surfaces.shader(&c, at.canvas, a.grid).map_err(|why| {
                // a kit function the shader cannot run is one finding at its call; lowering lists every line of the kit
                let kit: Vec<String> = bench_ir::check_gpu_slots(&c)
                    .iter()
                    .filter(|f| f.message.contains(bench_ir::KIT_CALL))
                    .map(|f| {
                        let before = text.get(..f.span.range.start).unwrap_or("");
                        let column = before.rsplit('\n').next().unwrap_or("").chars().count() + 1;
                        let line = before.matches('\n').count() + 1;
                        format!("{} {}:{line}:{column} {}", f.code, a.target, f.message)
                    })
                    .collect();
                failed(
                    Exit::No,
                    format!(
                        "the GPU did not take surface {} of `{}`: {}\n",
                        a.surface,
                        item.entry.name,
                        if kit.is_empty() { why } else { kit.join("\n") }
                    ),
                )
            })?;
            let cost = cost_at(&c, a.target, shader.module(), shader.accumulation().is_some());
            return Ok(Built {
                cost,
                shader,
                frame: at.canvas.frame,
                program: name,
                view: item.entry.name.clone(),
                label: label(set),
            });
        }
        seen += canvases.len();
    }
    Err(Output::usage(format!(
        "`{}` draws {seen} surface{}, so surface {} is not one. Surfaces number from 0 in each view's document order.\n",
        a.target,
        if seen == 1 { "" } else { "s" },
        a.surface
    )))
}

fn label(set: &[(&str, f64)]) -> String {
    if set.is_empty() {
        "as written".to_string()
    } else {
        set.iter()
            .map(|(n, v)| format!("{n}={}", canonical(&Value::Number(*v))))
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// The uniforms of one set as rows: name, type, source and the values its words hold.
fn uniform_rows(b: &Built, words: &[u32]) -> Vec<String> {
    let mut rows = Vec::new();
    let module = b.shader.module();
    for u in &module.uniforms {
        let source = match u.source {
            UniformSource::Capture(i) => format!("capture {i}"),
            UniformSource::Param(c) => format!(
                "param {}",
                b.shader
                    .program()
                    .consts
                    .get(c.index())
                    .map_or("?", |k| k.name.as_str())
            ),
        };
        // a record or list capture is one row for each number it holds (`u_scene.items[3].c`)
        for leaf in module.leaves(u) {
            let at = leaf.offset as usize;
            let n = module.words_of(leaf.ty) as usize;
            let shown: Vec<String> = words[at..at + n]
                .iter()
                .map(|w| match leaf.ty {
                    GType::I32 => (*w as i32).to_string(),
                    GType::U32 => w.to_string(),
                    GType::Bool => (*w != 0).to_string(),
                    _ => canonical(&Value::Number(f64::from(f32::from_bits(*w)))),
                })
                .collect();
            rows.push(format!(
                "  {} {} words {}..{}  {source}  = {}",
                leaf.name,
                leaf.ty.show(),
                at,
                at + n,
                shown.join(" ")
            ));
        }
    }
    // texture rows beside the uniform rows: a picture's texels follow the uniforms' words in a draw
    for t in &b.shader.table().textures {
        if t.name == wb_abi::GPU_ACCUMULATOR {
            rows.push(format!(
                "  {} {} (the page's own: the sum so far, as big as the canvas)",
                t.name,
                format_name(t.format)
            ));
            continue;
        }
        rows.push(format!(
            "  {} {} {}x{} (the draw's bytes{})",
            t.name,
            format_name(t.format),
            t.width,
            t.height,
            if t.rows_in_draw() {
                "; the most rows, each draw says its own"
            } else {
                ""
            }
        ));
    }
    let tail = &words[b.shader.module().words() as usize..];
    let shown = |ws: &[u32]| {
        ws.iter()
            .map(|w| canonical(&Value::Number(f64::from(f32::from_bits(*w)))))
            .collect::<Vec<_>>()
            .join(" ")
    };
    rows.push(format!(
        "  {} f32 (the page's size)  = {}",
        bench_gpu::RESOLUTION,
        shown(&tail[..2])
    ));
    rows.push(format!(
        "  {} f32 (the surface's frame)  = {}",
        bench_gpu::FRAME,
        shown(&tail[2..])
    ));
    rows
}

/// A texture format as its name; the decoder refuses any other.
fn format_name(format: u32) -> &'static str {
    match format {
        wb_abi::schema::gpu_texture_format::RGBA8 => "rgba8",
        wb_abi::schema::gpu_texture_format::RGBA32F => "rgba32f",
        wb_abi::schema::gpu_texture_format::RGBA32UI => "rgba32ui",
        _ => "?",
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn floats(bytes: &[u8]) -> Vec<f32> {
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| f32::from_le_bytes(*c))
        .collect()
}

pub(crate) fn gpu_verb(args: &[&str], host: &dyn Host) -> Output {
    let a = match parse(args) {
        Ok(Parsed::Help) => return Output::ok(help::GPU_HELP),
        Ok(Parsed::Run(a)) => a,
        Err(o) => return o,
    };
    let text = match host.read_entry(a.target) {
        Ok(t) => t,
        Err(e) => {
            return failed(
                Exit::Target,
                format!(
                    "cannot read `{}`: {e}. Check the path, then run `wb gpu` again.\n",
                    a.target
                ),
            );
        }
    };
    let texts = match set_texts(&a, &text, host) {
        Ok(t) => t,
        Err(o) => return o,
    };
    let mut built = Vec::new();
    for (set, set_text) in a.sets.iter().zip(&texts) {
        match build(&a, set_text, set, host) {
            Ok(b) => built.push(b),
            Err(o) => return o,
        }
    }
    let first = &built[0];
    for b in &built[1..] {
        if b.shader.glsl().source != first.shader.glsl().source
            || b.shader.table() != first.shader.table()
            || shows(&b.shader) != shows(&first.shader)
        {
            return failed(
                Exit::No,
                format!(
                    "the param sets `{}` and `{}` compile to different shaders, so one program cannot be drawn for both; a `--set` may change only a value the shader reads as a uniform.\n",
                    first.label, b.label
                ),
            );
        }
    }
    // `--passes` is for a surface that accumulates: the one that does not has no passes to sum
    let accumulating = first.shader.accumulation().is_some();
    if a.passes.is_some() && !accumulating {
        return Output::usage(format!(
            "`--passes` needs an accumulating surface, and surface {} of `{}` does not accumulate: it is drawn by `surface(...)`, not `accumulate(...)`.\n",
            a.surface, first.view
        ));
    }
    if let Some(acc) = first.shader.accumulation() {
        if a.pixel.is_some() {
            return Output::usage(
                "the pixel debugger has no pass index for accumulate surfaces yet: `--pixel` cannot trace one pixel of a picture that is a mean of passes.\n"
                    .to_string(),
            );
        }
        // a count the page cannot run (W020) is not summed as some other number: the verb's own `--passes` is the way to look anyway
        if a.passes.is_none() && !(1..=i64::from(wb_ui::findings::MAX_PASSES as i32)).contains(&acc.passes) {
            return failed(
                Exit::No,
                format!(
                    "W020 the surface's `passes` is {}, and an accumulating surface sums from 1 to {} passes; fix it in the view, or give `--passes <n>` to look at the shader anyway.\n",
                    acc.passes,
                    wb_ui::findings::MAX_PASSES
                ),
            );
        }
    }
    if let Some(at) = a.pixel {
        return crate::gpu_pixel::pixel(&a, &built, &texts, at, host);
    }
    if a.no_reference {
        return Output::ok(describe_json(&a, &built, None));
    }
    let mut froms = Froms::default();
    let mut sets = Vec::new();
    for b in &built {
        match reference(&b.shader, b.frame, a.grid, a.passes, &mut froms) {
            Ok(r) => sets.push(RefSet {
                label: b.label.clone(),
                pixels: r.colors,
                from: r.from,
            }),
            Err(why) => return failed(Exit::No, format!("{why}\n")),
        }
    }
    let reference = Reference {
        width: a.grid.0,
        height: a.grid.1,
        sets,
        froms: froms.list,
    };
    let files = |id: u32| (id == 0).then(|| (a.target.to_string(), texts[0].clone()));
    if let Some(path) = a.readback {
        return compared(&a, path, &reference, first, host, &files);
    }
    if a.json {
        return Output::ok(describe_json(&a, &built, Some(&reference)));
    }
    Output::ok(describe(&a, &built, &reference, &texts[0]))
}

/// An accumulating surface's display program and table, which must be one for every set as the shader is.
fn shows(s: &Shader) -> Option<(String, Vec<u8>)> {
    let show = s.accumulation()?.show.as_deref()?;
    Some((show.glsl().source.clone(), show.table().encode()))
}

fn compared(
    a: &Args,
    path: &str,
    reference: &Reference,
    first: &Built,
    host: &dyn Host,
    files: &dyn Fn(u32) -> Option<(String, String)>,
) -> Output {
    let bytes = match host.read_bytes(path) {
        Ok(b) => b,
        Err(e) => {
            return failed(
                Exit::Target,
                format!(
                    "cannot read the readback `{path}`: {e}. It is RGBA32F floats, little-endian, every set's grid in order.\n"
                ),
            );
        }
    };
    if bytes.len() % 4 != 0 {
        return failed(
            Exit::Target,
            format!(
                "the readback `{path}` is {} bytes, not a whole number of floats.\n",
                bytes.len()
            ),
        );
    }
    let report = match compare(reference, &floats(&bytes), first.shader.glsl(), &a.figure) {
        Ok(r) => r,
        Err(e) => return failed(Exit::Target, format!("{e}.\n")),
    };
    let text = report.show(files);
    let stdout = if a.json {
        let worst = report.worst.as_ref().map_or(0.0, |w| f64::from(w.diff));
        canonical(&Value::object([
            ("ok", Value::Bool(report.ok())),
            ("worst", Value::Number(if worst.is_finite() { worst } else { f64::MAX })),
            (
                "alphaMisses",
                Value::Number(report.sets.iter().map(|s| s.alpha_misses as f64).sum()),
            ),
            ("text", Value::string(text)),
        ])) + "\n"
    } else {
        text
    };
    Output {
        stdout,
        stderr: String::new(),
        exit: if report.ok() { Exit::Ok } else { Exit::No },
    }
}

fn describe_json(a: &Args, built: &[Built], r: Option<&Reference>) -> String {
    let first = &built[0];
    let sets = built.iter().enumerate().map(|(i, b)| {
        let mut set = vec![
            ("label", Value::string(b.label.clone())),
            (
                "words",
                Value::Array(
                    b.shader
                        .draw_words()
                        .iter()
                        .map(|w| Value::Number(f64::from(*w)))
                        .collect(),
                ),
            ),
        ];
        if let Some(s) = r.map(|r| &r.sets[i]) {
            let pixels = s.pixels.iter().flatten().map(|x| Value::Number(f64::from(*x)));
            set.push(("reference", Value::Array(pixels.collect())));
        }
        // the second program's words follow, as the draw carries them after the passes
        if let Some(acc) = b.shader.accumulation() {
            let words = acc.show_words().iter().map(|w| Value::Number(f64::from(*w))).collect();
            set.push(("showWords", Value::Array(words)));
        }
        Value::object(set)
    });
    // an accumulating surface: the count of passes the reference sums and the page's second program (the pass program is
    // the top-level `glsl`); each set's `showWords` are that program's words, which follow `words` and the passes in a draw
    let accumulate = first.shader.accumulation().map(|acc| {
        Value::object([
            (
                "passes",
                Value::Number(f64::from(a.passes.unwrap_or(acc.passes as u32))),
            ),
            (
                "show",
                Value::object([
                    ("glsl", Value::string(acc.show_glsl())),
                    ("table", Value::string(hex(&acc.show_table().encode()))),
                ]),
            ),
        ])
    });
    let mut fields = vec![
        ("target", Value::string(a.target)),
        ("program", Value::string(first.program.clone())),
        ("view", Value::string(first.view.clone())),
        ("surface", Value::Number(a.surface as f64)),
        ("width", Value::Number(f64::from(a.grid.0))),
        ("height", Value::Number(f64::from(a.grid.1))),
        ("glsl", Value::string(first.shader.glsl().source.clone())),
        ("lineMap", Value::string(first.shader.glsl().show_line_map())),
        ("table", Value::string(hex(&first.shader.table().encode()))),
        (
            "figure",
            Value::object([
                ("tolerance", Value::Number(f64::from(a.figure.tolerance()))),
                ("reason", a.figure.reason().map_or(Value::Null, Value::string)),
            ]),
        ),
        ("cost", first.cost.json()),
        ("sets", Value::Array(sets.collect())),
    ];
    if let Some(x) = accumulate {
        fields.push(("accumulate", x));
    }
    canonical(&Value::object(fields)) + "\n"
}

/// How many sample pixels a set prints without `--pixels`.
const SAMPLES: usize = 5;

fn describe(a: &Args, built: &[Built], r: &Reference, text: &str) -> String {
    let first = &built[0];
    let g = first.shader.glsl();
    let (w, h) = a.grid;
    let mut s = format!(
        "gpu {}: Program {}, view {}, surface {}, {w}x{h}, {} set{}\n",
        a.target,
        first.program,
        first.view,
        a.surface,
        built.len(),
        if built.len() == 1 { "" } else { "s" }
    );
    s.push_str(&format!(
        "\nGLSL\n{}\nline map (GLSL line | text <- Bench function and span)\n{}",
        g.source,
        g.show_line_map()
    ));
    s.push_str(&format!(
        "\nfigure: {}\n",
        match a.figure.reason() {
            None => format!("the kit's {} per component, alpha exactly 1", a.figure.tolerance()),
            Some(why) => format!("overridden to {} because {why}; alpha exactly 1", a.figure.tolerance()),
        }
    ));
    s.push_str(&first.cost.show());
    for (b, set) in built.iter().zip(&r.sets) {
        s.push_str(&format!("\nset {}\nuniforms (the table, then its words)\n", set.label));
        for row in uniform_rows(b, b.shader.words()) {
            s.push_str(&row);
            s.push('\n');
        }
        s.push_str("reference (the IR interpreter at pixel centers, rows from the bottom)\n");
        let (wi, hi) = (w as usize, h as usize);
        let picks: Vec<usize> = if a.pixels {
            (0..wi * hi).collect()
        } else {
            let mut p = vec![0, wi - 1, (hi - 1) * wi, hi * wi - 1, (hi / 2) * wi + wi / 2];
            p.dedup();
            p.truncate(SAMPLES);
            p
        };
        for i in picks {
            let c = set.pixels[i];
            let from = set.from[i].and_then(|f| r.froms.get(f)).map_or(String::new(), |f| {
                let (line, col) = line_col(text, f.span.range.start);
                format!("  from `{}` return at {}:{line}:{col}", f.func, a.target)
            });
            s.push_str(&format!(
                "  ({}, {})  {} {} {} {}{from}\n",
                i % wi,
                i / wi,
                c[0],
                c[1],
                c[2],
                c[3]
            ));
        }
    }
    s
}

fn line_col(text: &str, at: usize) -> (usize, usize) {
    let head = text.get(..at).unwrap_or(text);
    (
        head.matches('\n').count() + 1,
        head.rsplit('\n').next().map_or(0, |l| l.chars().count()) + 1,
    )
}
