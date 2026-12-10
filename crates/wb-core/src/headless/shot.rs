//! `shot file=<f> [pane=<p>]`: what the panes show at the clock's instant, on the run's state (not a preview's sample), as
//! files the executable writes (the library writes none), named `<f>-<pane>[-<what>].<ext>`. A panel is a PNG
//! (`wb-panel`'s `picture`, pixel-equal to the JavaScript one); a view is its markup, `.svg` when its root is an SVG
//! element and `.html` when it is not, since an HTML root is no SVG file; a part's `text` hook is `.txt`. No rasterizer
//! is linked, so a view is never a PNG; but each `image` node of a view is written as a PNG of its own pixels, beside the
//! markup, as `<f>-<pane>[-<what>]-image<n>.png` (`n` counts from 1 in document order). A GPU surface is not drawn: its shader's IR stays inside the editor's
//! `Surfaces`, and the run's requests carry only its GLSL, so the CPU reference of `wb gpu` has nothing to run on here.
//! The shot says so in a note and still writes the rest of the view.

use super::codes::{NO_RUN, UNRESOLVED};
use super::host::Host;
use super::{Row, Status, print};
use crate::live_bench::PaneShows;
use wb_panel::{Monospace, inspect, picture, png_rgba};
use wb_ui::dom::{DomNode, Kind};
use wb_ui::image::Pixels;
use wb_verbs::Command;

/// One file of a pane, before it is named: what it shows when the pane has several (a tab, a layer, a part), its
/// extension and its bytes.
struct Shot {
    what: String,
    ext: &'static str,
    bytes: Vec<u8>,
}

/// What a pane is, found without borrowing the run for long.
struct Found {
    pane: String,
    shots: Vec<Shot>,
    /// Parts whose text hook is read afterwards (it takes the run mutably); `None` is every part's.
    text_parts: Vec<Option<String>>,
    /// A GPU surface the pane holds.
    gpu: bool,
    /// A pane the kit draws as rows, which no file shows.
    rows_only: bool,
}

pub(crate) fn shot(host: &mut Host, cmd: &Command, rows: &mut Vec<Row>) -> Status {
    if host.run.live().is_none() && host.run.bench().is_none() {
        return Status::error(
            NO_RUN,
            "there is no run to shoot",
            "run `diagnostics` to see why the file did not open a run",
        );
    }
    let stem = stem(cmd.get("file").unwrap_or("shot"));
    let want = cmd.get("pane");
    let mut found = gather(host, want);
    if let Some(w) = want
        && found.is_empty()
    {
        let known: Vec<String> = print::view_hosts(host).into_iter().map(|(n, _)| n).collect();
        return Status::error(
            UNRESOLVED,
            format!("no pane `{w}` to shoot"),
            format!("the panes are {}; `names` lists them", known.join(", ")),
        );
    }
    // the text hooks, read now the run is free
    for f in &mut found {
        for part in std::mem::take(&mut f.text_parts) {
            let mut lines = Vec::new();
            if let Err(e) = print::text_rows(host, part.as_deref(), &mut lines) {
                return e;
            }
            let text: Vec<String> = lines
                .into_iter()
                .filter_map(|r| match r {
                    Row::Text { line, .. } => Some(line),
                    _ => None,
                })
                .collect();
            f.shots.push(Shot {
                what: part.unwrap_or_default(),
                ext: "txt",
                bytes: (text.join("\n") + "\n").into_bytes(),
            });
        }
    }
    let mut wrote = 0;
    for f in found {
        if f.gpu {
            rows.push(Row::Note(format!(
                "a GPU surface in `{}` is not drawn headless: the run's requests carry only its GLSL, and the CPU reference needs its IR",
                f.pane
            )));
        }
        if f.rows_only && f.shots.is_empty() {
            rows.push(Row::Note(format!(
                "`{0}` is drawn as rows, not pixels; `print pane={0}` shows it",
                f.pane
            )));
        }
        for s in f.shots {
            let what = if s.what.is_empty() {
                String::new()
            } else {
                format!("-{}", s.what)
            };
            rows.push(Row::File {
                path: format!("{stem}-{}{what}.{}", f.pane, s.ext),
                bytes: s.bytes,
            });
            wrote += 1;
        }
    }
    if wrote == 0 {
        return Status::Note("nothing to draw as a file in the panes asked".into());
    }
    Status::Ok
}

/// `file=` without a trailing extension of the kinds a shot writes: the names are made from it.
fn stem(file: &str) -> &str {
    for ext in [".png", ".svg", ".html", ".txt"] {
        if let Some(s) = file.strip_suffix(ext) {
            return s;
        }
    }
    file
}

/// The panes asked for, each with what a file of it is made of.
fn gather(host: &Host, want: Option<&str>) -> Vec<Found> {
    let wanted = |n: &str| want.is_none_or(|w| print::book_spelling(w) == print::book_spelling(n));
    let mut out = Vec::new();
    if let Some(live) = host.run.live() {
        for (i, v) in live.views().iter().enumerate() {
            if !wanted(&v.name) {
                continue;
            }
            let mut f = Found::new(&v.name);
            match live.panel_node(i).zip(live.panel_cell(i)) {
                Some((node, cell)) => f.panel(node, cell),
                None => match live.view_dom(i) {
                    Some(d) => f.view(d, ""),
                    None => f.rows_only = true,
                },
            }
            out.push(f);
        }
    } else if let Some(bench) = host.run.bench() {
        for (i, name) in bench.views().iter().enumerate() {
            if !wanted(name) {
                continue;
            }
            let mut f = Found::new(&print::book_spelling(name));
            let cells = bench.pane_panel_cells(i);
            // each drawn panel with its part, view, tree and cell (an unrendered one has no tree to draw)
            let panels: Vec<(&str, &str, &wb_panel::Node, (f64, f64))> = bench
                .pane_panels(i)
                .into_iter()
                .zip(cells)
                .filter_map(|((p, v, n), c)| Some((p, v, n?, c?)))
                .collect();
            let layers = match bench.pane_shows(i) {
                Some(PaneShows::Layers(ls)) => ls,
                Some(PaneShows::Part(p)) => {
                    f.text_parts.push(Some(p.to_owned()));
                    Vec::new()
                }
                Some(PaneShows::Texts) => {
                    f.text_parts.push(None);
                    Vec::new()
                }
                _ => {
                    f.rows_only = true;
                    Vec::new()
                }
            };
            let several = layers.len() > 1;
            for (part, view, dom) in layers {
                // two layers of one pane may share a view name across parts, so each is named by its part too
                let name = if several {
                    format!("{part}.{view}")
                } else {
                    String::new()
                };
                match panels.iter().find(|(p, v, _, _)| *p == part && *v == view) {
                    Some((_, _, node, cell)) => f.panel_named(node, *cell, &name),
                    None => {
                        if let Some(d) = dom {
                            f.view(d, &name);
                        }
                    }
                }
            }
            out.push(f);
        }
    }
    out
}

impl Found {
    fn new(pane: &str) -> Found {
        Found {
            pane: pane.to_owned(),
            shots: Vec::new(),
            text_parts: Vec::new(),
            gpu: false,
            rows_only: false,
        }
    }

    fn panel(&mut self, node: &wb_panel::Node, cell: (f64, f64)) {
        self.panel_named(node, cell, "");
    }

    /// A panel's pictures: the first of a panel is `name` alone, a tabs box's other tabs add theirs.
    fn panel_named(&mut self, node: &wb_panel::Node, cell: (f64, f64), name: &str) {
        match inspect(node, cell.0, cell.1, &Monospace) {
            Ok(inspected) => {
                for p in picture(&inspected) {
                    let what = [name, p.suffix.as_str()]
                        .iter()
                        .filter(|s| !s.is_empty())
                        .copied()
                        .collect::<Vec<_>>()
                        .join("-");
                    self.shots.push(Shot {
                        what,
                        ext: "png",
                        bytes: p.png,
                    });
                }
            }
            // a cell with no size (a hidden tab): nothing to draw
            Err(_) => self.rows_only = true,
        }
    }

    fn view(&mut self, dom: &DomNode, name: &str) {
        self.gpu |= has_canvas(dom);
        let svg = matches!(&dom.kind, Kind::Element { svg: true, tag } if tag == "svg");
        let mut text = dom.markup();
        if svg && !text.contains("xmlns=") {
            text = text.replacen("<svg", "<svg xmlns=\"http://www.w3.org/2000/svg\"", 1);
        }
        self.shots.push(Shot {
            what: name.to_owned(),
            ext: if svg { "svg" } else { "html" },
            bytes: text.into_bytes(),
        });
        // the markup of an image node is an empty canvas, so each image's own pixels are written beside it
        let mut images = Vec::new();
        collect_images(dom, &mut images);
        for (i, px) in images.into_iter().enumerate() {
            let what = [name, &format!("image{}", i + 1)]
                .iter()
                .filter(|s| !s.is_empty())
                .copied()
                .collect::<Vec<_>>()
                .join("-");
            self.shots.push(Shot {
                what,
                ext: "png",
                bytes: png_rgba(px.width, px.height, &px.rgba),
            });
        }
    }
}

/// The pixels of every image node of the tree, in document order.
fn collect_images<'a>(n: &'a DomNode, out: &mut Vec<&'a Pixels>) {
    out.extend(n.pixels.as_ref());
    for k in &n.kids {
        collect_images(k, out);
    }
}

fn has_canvas(n: &DomNode) -> bool {
    n.canvas.is_some() || n.kids.iter().any(has_canvas)
}
