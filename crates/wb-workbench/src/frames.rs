//! The frame graph of a workbench (`[wb.frames]`): every frame a wire's tags name, the units' derived
//! edges, then each `.edge` in order (S253, S257). A wire's conversions are paths through it (S251,
//! S252, S254, S255). Kit/seam's `frames.js` is the reference for the arithmetic.

use crate::cx::Cx;
use crate::leaves::{Leaf, leaves};
use crate::value::Handle;
use crate::wires::Planned;
use bench_check::{DeclInfo, DeclRef, FrameTag, TagKind};
use bench_syntax::ast::{Decl, TypeId, TypeKind};
use std::collections::BTreeSet;

const EPS: f64 = 1e-9;

#[derive(Clone, Debug, PartialEq)]
pub enum NodeKey {
    /// A unit of the kit's `units` package: one node whichever part names it.
    Unit(DeclRef),
    /// A frame (or a package's own unit) of one part.
    Own(usize, String),
}

#[derive(Clone, Debug)]
pub struct Node {
    pub key: NodeKey,
    /// The frame as a message writes it.
    pub name: String,
    /// `None` for a unit, which goes with any number of axes.
    pub dims: Option<u8>,
}

#[derive(Clone, Debug)]
pub struct GEdge {
    pub from: usize,
    pub to: usize,
    pub scale: Vec<f64>,
    pub offset: Vec<f64>,
    /// `.edge` or the unit's own scale.
    pub by: &'static str,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Aff {
    pub scale: Vec<f64>,
    pub offset: Vec<f64>,
}

fn at(v: &[f64], i: usize) -> f64 {
    v.get(i).or_else(|| v.first()).copied().unwrap_or(1.0)
}

impl Aff {
    fn len(&self) -> usize {
        self.scale.len().max(self.offset.len())
    }
    fn then(&self, b: &Aff) -> Aff {
        let n = self.len().max(b.len());
        Aff {
            scale: (0..n).map(|i| at(&self.scale, i) * at(&b.scale, i)).collect(),
            offset: (0..n)
                .map(|i| at(&self.offset, i) * at(&b.scale, i) + at(&b.offset, i))
                .collect(),
        }
    }
    fn inverse(&self) -> Aff {
        let n = self.len();
        Aff {
            scale: (0..n).map(|i| 1.0 / at(&self.scale, i)).collect(),
            offset: (0..n).map(|i| -at(&self.offset, i) / at(&self.scale, i)).collect(),
        }
    }
    fn same(&self, o: &Aff) -> bool {
        let n = self.len().max(o.len());
        let close = |x: f64, y: f64| (x - y).abs() <= EPS * 1.0_f64.max(x.abs()).max(y.abs());
        (0..n).all(|i| {
            close(at(&self.scale, i), at(&o.scale, i)) && close(offset_at(&self.offset, i), offset_at(&o.offset, i))
        })
    }
    /// One scale magnitude on every axis (a flip keeps a length's size).
    fn uniform(&self) -> bool {
        let first = at(&self.scale, 0).abs();
        (0..self.len()).all(|i| (at(&self.scale, i).abs() - first).abs() <= EPS * 1.0_f64.max(first))
    }
}

fn offset_at(v: &[f64], i: usize) -> f64 {
    v.get(i).or_else(|| v.first()).copied().unwrap_or(0.0)
}

pub fn num(x: f64) -> String {
    let r = (x * 1e9).round() / 1e9;
    format!("{r}")
}

fn one(v: &[f64]) -> String {
    let first = v.first().copied().unwrap_or(0.0);
    if v.iter().all(|x| (x - first).abs() <= EPS * 1.0_f64.max(first.abs())) {
        num(first)
    } else {
        format!("[{}]", v.iter().map(|x| num(*x)).collect::<Vec<_>>().join(", "))
    }
}

pub fn edge_text(a: &Aff) -> String {
    format!("{{ scale: {}, offset: {} }}", one(&a.scale), one(&a.offset))
}

#[derive(Default)]
pub struct Graph {
    pub nodes: Vec<Node>,
    pub edges: Vec<GEdge>,
    /// Frame pairs a refused `.edge` meant to join: a wire across one is not also S251.
    pub refused: BTreeSet<(usize, usize)>,
}

pub struct Path {
    pub aff: Aff,
    pub steps: Vec<(usize, bool)>,
}

impl Graph {
    fn node(&mut self, cx: &Cx, key: NodeKey) -> usize {
        if let Some(i) = self.nodes.iter().position(|n| n.key == key) {
            return i;
        }
        let (name, dims, base) = match &key {
            NodeKey::Unit(d) => {
                let name = frame_name(cx, *d);
                let (dims, base) = match cx.ck.decl(*d) {
                    Some(DeclInfo::Frame(f)) => (f.dims, f.base),
                    _ => (None, None),
                };
                (name, dims, base)
            }
            NodeKey::Own(p, n) => {
                let decl = frame_decl(cx, *p, n);
                let (dims, base) = match decl.and_then(|d| cx.ck.decl(d)) {
                    Some(DeclInfo::Frame(f)) => (f.dims, f.base),
                    _ => (None, None),
                };
                (format!("{}.{n}", cx.parts[*p].name), dims, base)
            }
        };
        self.nodes.push(Node {
            key: key.clone(),
            name,
            dims,
        });
        let i = self.nodes.len() - 1;
        // A unit is measured against another of its module: its own edge, derived.
        if let (None, Some((g, scale))) = (dims, base) {
            let gkey = match &key {
                NodeKey::Unit(_) => NodeKey::Unit(g),
                NodeKey::Own(p, _) => NodeKey::Own(*p, frame_name(cx, g)),
            };
            let j = self.node(cx, gkey);
            self.edges.push(GEdge {
                from: i,
                to: j,
                scale: vec![scale],
                offset: vec![0.0],
                by: "units",
            });
        }
        i
    }

    /// The shortest path by edges, running an edge backward where needed.
    pub fn path(&self, from: usize, to: usize) -> Option<Path> {
        let mut seen: Vec<Option<Path>> = (0..self.nodes.len()).map(|_| None).collect();
        seen[from] = Some(Path {
            aff: Aff {
                scale: vec![1.0],
                offset: vec![0.0],
            },
            steps: Vec::new(),
        });
        let mut queue = std::collections::VecDeque::from([from]);
        while let Some(here) = queue.pop_front() {
            if here == to {
                return seen[here].take();
            }
            let (aff, steps) = {
                let p = seen[here].as_ref()?;
                (p.aff.clone(), p.steps.clone())
            };
            for (k, e) in self.edges.iter().enumerate() {
                let (forward, backward) = (e.from == here, e.to == here);
                if !forward && !backward {
                    continue;
                }
                let next = if forward { e.to } else { e.from };
                if seen[next].is_some() {
                    continue;
                }
                let edge = Aff {
                    scale: e.scale.clone(),
                    offset: e.offset.clone(),
                };
                let step = if forward { edge } else { edge.inverse() };
                let mut s = steps.clone();
                s.push((k, !forward));
                seen[next] = Some(Path {
                    aff: aff.then(&step),
                    steps: s,
                });
                queue.push_back(next);
            }
        }
        None
    }

    pub fn path_text(&self, p: &Path) -> String {
        p.steps
            .iter()
            .map(|(k, back)| {
                let e = &self.edges[*k];
                let (a, b) = if *back { (e.to, e.from) } else { (e.from, e.to) };
                format!(
                    "{} -> {} ({}){}",
                    self.nodes[a].name,
                    self.nodes[b].name,
                    if e.by == "units" {
                        "the units' own scales"
                    } else {
                        ".edge"
                    },
                    if *back { " run backward" } else { "" }
                )
            })
            .collect::<Vec<_>>()
            .join("; ")
    }
}

fn frame_name(cx: &Cx, d: DeclRef) -> String {
    cx.ck
        .file(d.file)
        .parsed
        .file
        .decls
        .get(d.index as usize)
        .map(|x| x.head().name.clone())
        .unwrap_or_default()
}

/// Whether a frame is a unit of the kit's `units` package, shared by every part that imports it.
fn is_kit_unit(cx: &Cx, d: DeclRef) -> bool {
    cx.ck.file(d.file).path == "units" && matches!(cx.ck.decl(d), Some(DeclInfo::Frame(f)) if f.dims.is_none())
}

/// The frame or unit a part's language can name `name`: its own, or one its file imports (a unit
/// imported bare or qualified is named by its bare spelling).
pub fn frame_decl(cx: &Cx, part: usize, name: &str) -> Option<DeclRef> {
    let file = cx.parts[part].language.decl.file;
    let f = cx.ck.file(file);
    let find = |fi: bench_check::FileId| {
        cx.ck
            .file(fi)
            .parsed
            .file
            .decls
            .iter()
            .enumerate()
            .find_map(|(i, d)| match d {
                Decl::Frame { head, .. } if head.name == name => Some(DeclRef {
                    file: fi,
                    index: i as u32,
                }),
                _ => None,
            })
    };
    if let Some(d) = find(file) {
        return Some(d);
    }
    // The checker lists a part's frames package-wide (`Checked::part_frames`), so a frame declared
    // in another file of the part's package resolves too, imported or not.
    let siblings: Vec<&bench_check::CheckedFile> = match &f.pkg {
        Some(pkg) => cx.ck.files.iter().filter(|o| o.pkg.as_ref() == Some(pkg)).collect(),
        None => Vec::new(),
    };
    for (i, other) in cx.ck.files.iter().enumerate() {
        if siblings.iter().any(|s| std::ptr::eq(*s, other))
            && let Some(d) = find(bench_check::FileId(i as u32))
        {
            return Some(d);
        }
    }
    // What the language's file imports, and what any other file of its package imports (the checker
    // lists both).
    for u in std::iter::once(f)
        .chain(siblings.iter().copied())
        .flat_map(|s| &s.parsed.file.uses)
    {
        let takes = match &u.names {
            None => true,
            Some(ns) => ns.iter().any(|n| n.name == name || n.alias.as_deref() == Some(name)),
        };
        if !takes {
            continue;
        }
        for (i, other) in cx.ck.files.iter().enumerate() {
            if other.path == u.path
                && let Some(d) = find(bench_check::FileId(i as u32))
            {
                return Some(d);
            }
        }
    }
    None
}

pub fn node_of_frame(g: &mut Graph, cx: &Cx, part: usize, d: DeclRef) -> usize {
    let key = if is_kit_unit(cx, d) {
        NodeKey::Unit(d)
    } else {
        NodeKey::Own(part, frame_name(cx, d))
    };
    g.node(cx, key)
}

fn handle_node(g: &mut Graph, cx: &Cx, h: &Handle) -> Option<(usize, usize, DeclRef)> {
    let part = crate::ends::part_index(&cx.parts, &h.part)?;
    let d = frame_decl(cx, part, &h.port)?;
    Some((node_of_frame(g, cx, part, d), part, d))
}

/// The scale and offset an extent word or an anchor gives `e` from the two frames' extents, or why it cannot (S256).
fn read_extents(
    cx: &Cx,
    e: &crate::value::EdgeIn,
    (pa, na): (usize, &Node),
    (pb, nb): (usize, &Node),
) -> Result<(Vec<f64>, Vec<f64>), (String, String)> {
    let extent_of = |part: usize, h: &crate::value::Handle, n: &Node| {
        cx.parts[part]
            .extents
            .iter()
            .find(|(f, _)| *f == h.port)
            .map(|(_, x)| *x)
            .ok_or_else(|| {
                (
                    format!("the frame `{}` declares no extent, which the edge reads", n.name),
                    format!(
                        "declare it in its package's `ui` block: `frame {}(st: <State>, p: <Builder>) -> Extent {{ ... }}` (a 2-D frame)",
                        h.port
                    ),
                )
            })
    };
    if e.word.is_some() && e.anchor.is_some() {
        return Err((
            "a word takes no `anchor`: all of it comes from the two extents".to_owned(),
            "write the word alone, or `scale:` with an `anchor:`".to_owned(),
        ));
    }
    if e.word.is_some()
        && let (Some(x), Some(y)) = (na.dims, nb.dims)
        && x != y
    {
        return Err((
            format!(
                "`{}` has {x} dims and `{}` has {y}; a word reads two extents of one dims",
                na.name, nb.name
            ),
            "relate frames of the same dims".to_owned(),
        ));
    }
    let (a, b) = (extent_of(pa, &e.from, na)?, extent_of(pb, &e.to, nb)?);
    let size = |x: &wb_ui::node::Extent, i: usize| x.max[i] - x.min[i];
    if !a.is_box() || !b.is_box() {
        return Err((
            "an extent has no finite size on an axis".to_owned(),
            "an extent's `max` is above its `min` on every axis, and both are finite".to_owned(),
        ));
    }
    let mid = |x: &wb_ui::node::Extent, i: usize| (x.min[i] + x.max[i]) / 2.0;
    match e.word.as_deref() {
        Some("fit") => {
            let s = (size(&b, 0) / size(&a, 0)).min(size(&b, 1) / size(&a, 1));
            Ok((vec![s, s], (0..2).map(|i| mid(&b, i) - mid(&a, i) * s).collect()))
        }
        Some(_) => {
            let scale: Vec<f64> = (0..2).map(|i| size(&b, i) / size(&a, i)).collect();
            let offset = (0..2).map(|i| b.min[i] - a.min[i] * scale[i]).collect();
            Ok((scale, offset))
        }
        None => {
            let (from, to) = e.anchor.as_ref().expect("a word or an anchor");
            for (side, places) in [("from", from), ("to", to)] {
                if places.is_empty() || places.len() > 2 {
                    return Err((
                        format!(
                            "the anchor's `{side}:` has {} places; an extent is 2-D, so it takes one place for both axes or one per axis",
                            places.len()
                        ),
                        format!("write `{side}: [.min]` (every axis) or `{side}: [.min, .center]` (x, then y)"),
                    ));
                }
            }
            let place =
                |places: &[String], i: usize| places.get(i).or_else(|| places.first()).cloned().unwrap_or_default();
            let point = |x: &wb_ui::node::Extent, p: &str, i: usize| match p {
                "center" => mid(x, i),
                "max" => x.max[i],
                _ => x.min[i],
            };
            let scale: Vec<f64> = (0..2).map(|i| at(&e.scale, i)).collect();
            let offset = (0..2)
                .map(|i| {
                    point(&b, &place(to, i), i) - point(&a, &place(from, i), i) * scale[i] + offset_at(&e.offset, i)
                })
                .collect();
            Ok((scale, offset))
        }
    }
}

/// Every `.edge`, checked and added in order.
pub fn build(cx: &mut Cx) -> Graph {
    let mut g = Graph::default();
    let wb = cx.wb;
    for e in &wb.edges {
        let (Some((a, pa, da)), Some((b, pb, db))) = (handle_node(&mut g, cx, &e.from), handle_node(&mut g, cx, &e.to))
        else {
            continue;
        };
        let text = format!("{}, {}", e.from.text(), e.to.text());
        let refuse = |cx: &mut Cx, g: &mut Graph, msg: String, tip: String| {
            g.refused.insert((a.min(b), a.max(b)));
            cx.error(e.site, "S257", format!("`.edge({text})`: {msg}"), tip);
        };
        let (na, nb) = (g.nodes[a].clone(), g.nodes[b].clone());
        if pa == pb {
            refuse(
                cx,
                &mut g,
                "two frames of one part; the package relates its own frames".to_string(),
                "relate a frame of one part to a frame of another".to_string(),
            );
            continue;
        }
        let (mut e_scale, mut e_offset) = (e.scale.clone(), e.offset.clone());
        if e.word.is_some() || e.anchor.is_some() {
            match read_extents(cx, e, (pa, &na), (pb, &nb)) {
                Ok((scale, offset)) => (e_scale, e_offset) = (scale, offset),
                Err((msg, tip)) => {
                    g.refused.insert((a.min(b), a.max(b)));
                    cx.error(e.site, "S256", format!("`.edge({text})`: {msg}"), tip);
                    continue;
                }
            }
        }
        let (ua, ub) = (na.dims.is_none(), nb.dims.is_none());
        if ua && ub && da.file == db.file {
            refuse(
                cx,
                &mut g,
                format!(
                    "`{}` and `{}` are units of one module; their edge is derived from their scales",
                    frame_name(cx, da),
                    frame_name(cx, db)
                ),
                "remove the edge: a wire between them converts with no `.edge`".to_string(),
            );
            continue;
        }
        if let (Some(x), Some(y)) = (na.dims, nb.dims)
            && x != y
        {
            refuse(
                cx,
                &mut g,
                format!(
                    "`{}` has {x} dims and `{}` has {y}; an edge joins frames of one dims",
                    na.name, nb.name
                ),
                "relate frames of the same dims".to_string(),
            );
            continue;
        }
        let dims = na.dims.or(nb.dims);
        let shape = |v: &[f64]| v.len() == 1 || dims.is_none_or(|d| v.len() == d as usize);
        if !shape(&e_scale) || !shape(&e_offset) {
            refuse(
                cx,
                &mut g,
                format!(
                    "`scale` and `offset` are one number for every axis or one per axis ({} here), not {} numbers of scale and {} of offset",
                    dims.map_or("1 to 3".to_string(), |d| d.to_string()),
                    e_scale.len(),
                    e_offset.len()
                ),
                "write `scale: [<n>]` or one number per axis".to_string(),
            );
            continue;
        }
        if e_scale.contains(&0.0) {
            refuse(
                cx,
                &mut g,
                "a scale of 0 maps a whole frame to a point; it cannot run backward".to_string(),
                "use a scale above 0".to_string(),
            );
            continue;
        }
        if (ua || ub) && e_offset.iter().any(|o| *o != 0.0) {
            refuse(
                cx,
                &mut g,
                "an edge into or out of a unit takes no offset: a unit has no origin".to_string(),
                "remove `offset:`, or relate a frame with an origin".to_string(),
            );
            continue;
        }
        let aff = Aff {
            scale: e_scale.clone(),
            offset: e_offset.clone(),
        };
        if let Some(p) = g.path(a, b) {
            if !p.aff.same(&aff) {
                g.refused.insert((a.min(b), a.max(b)));
                let msg = format!(
                    "`.edge({text})` gives {}, and a path already joins the two frames with {}: {}",
                    edge_text(&aff),
                    edge_text(&p.aff),
                    g.path_text(&p)
                );
                cx.error(e.site, "S253", msg, "remove one of the two, or make them agree");
            }
            continue;
        }
        g.edges.push(GEdge {
            from: a,
            to: b,
            scale: e_scale.clone(),
            offset: e_offset.clone(),
            by: ".edge",
        });
    }
    g
}

/// A wire's planned conversion of one tagged number.
#[derive(Clone, Debug)]
pub struct Conversion {
    pub field: String,
    pub kind: &'static str,
    pub rate: bool,
    pub from: String,
    pub to: String,
    pub aff: Aff,
    pub text: String,
}

fn kind_word(k: TagKind) -> &'static str {
    match k {
        TagKind::Quantity => "quantity",
        TagKind::Point(_) => "point",
        TagKind::Vector(_) => "vector",
    }
}

fn convert_text(c: &Conversion) -> String {
    let by = match c.kind {
        "quantity" => format!("x{}", num(c.aff.scale.first().copied().unwrap_or(1.0).abs())),
        "vector" => format!("x{}", one(&c.aff.scale)),
        _ => format!("x{} +{}", one(&c.aff.scale), one(&c.aff.offset)),
    };
    format!(
        "{}: {} -> {}, {}{}, {}",
        if c.field.is_empty() { "(value)" } else { &c.field },
        c.from,
        c.to,
        c.kind,
        if c.rate { " per second" } else { "" },
        by
    )
}

fn node_of_tag(g: &mut Graph, cx: &Cx, part: usize, tag: &FrameTag) -> usize {
    node_of_frame(g, cx, part, tag.frame)
}

/// The syntax node of what an end carries: an Event's record (the list's item), or a value's type.
fn carried_node(cx: &Cx, file: bench_check::FileId, node: Option<TypeId>, event: bool) -> Option<TypeId> {
    let ast = &cx.ck.file(file).parsed.ast;
    let mut n = node?;
    if let TypeKind::Map { value, .. } = &ast[n].kind {
        n = *value;
    }
    if event && let TypeKind::List { elem, .. } = &ast[n].kind {
        n = *elem;
    }
    Some(n)
}

fn top(path: &str) -> &str {
    path.split('.').next().unwrap_or("")
}

/// Plans each fitting wire's conversions and reports S251 to S255.
pub fn plan(cx: &mut Cx, g: &mut Graph, planned: &[Planned]) -> Vec<Vec<Conversion>> {
    let mut out = Vec::new();
    for p in planned {
        let mut convs = Vec::new();
        if !p.fits {
            out.push(convs);
            continue;
        }
        let w = &cx.wb.wires[p.wire];
        let text = format!("{} -> {}", p.from.text, p.to.text);
        let event = p.from.kind == crate::ends::Kind::Event;
        let a: Vec<Leaf> = leaves(
            cx.ck,
            p.from.item,
            p.from.file,
            carried_node(cx, p.from.file, p.from.node, event),
        );
        let mut b: Vec<Leaf> = leaves(
            cx.ck,
            p.to.item,
            p.to.file,
            carried_node(cx, p.to.file, p.to.node, event),
        );
        // A union's leaves are by case (`add.len`); a case handle takes its own case's fields alone.
        if let Some(case) = &p.to.case {
            b = b
                .into_iter()
                .filter_map(|mut l| {
                    l.path = l.path.strip_prefix(case.as_str())?.strip_prefix('.')?.to_string();
                    Some(l)
                })
                .collect();
        }
        for lb in &b {
            if p.sets.iter().any(|x| x.field == top(&lb.path)) {
                continue;
            }
            let la = a.iter().find(|la| {
                let t = top(&la.path);
                let renamed = p.renames.iter().find(|(s, _)| s == t).map_or(t, |(_, d)| d.as_str());
                let rest = la.path.strip_prefix(t).unwrap_or("");
                format!("{renamed}{rest}") == lb.path
            });
            let Some(la) = la else { continue };
            let field = if lb.path.is_empty() {
                "the value".to_string()
            } else {
                format!("the field `{}`", lb.path)
            };
            match (&la.tag, &lb.tag) {
                (None, None) => {}
                (Some(_), None) | (None, Some(_)) => {
                    let out_tagged = la.tag.is_some();
                    let numeric = if out_tagged { lb.number } else { la.number };
                    if numeric {
                        let which = if out_tagged {
                            "the output is tagged and the input is untagged"
                        } else {
                            "the output is untagged and the input is tagged"
                        };
                        cx.error(
                            w.site,
                            "S252",
                            format!("`{text}`: {field} is tagged on one side only ({which}), so no frame says how to convert it"),
                            "tag the other side in its package, or relate the frames with an `.edge` once both are tagged",
                        );
                    }
                }
                (Some(ta), Some(tb)) => {
                    let (ka, kb) = (ta.kind, tb.kind);
                    let pv = |k: TagKind| matches!(k, TagKind::Point(_) | TagKind::Vector(_));
                    if pv(ka) && pv(kb) && kind_word(ka) != kind_word(kb) {
                        cx.error(
                            w.site,
                            "S255",
                            format!("`{text}`: {field} is a {} in the output and the input takes a {}; a place and a displacement do not convert into each other", kind_word(ka), kind_word(kb)),
                            "a point feeds a point and a vector a vector",
                        );
                        continue;
                    }
                    if kind_word(ka) != kind_word(kb) || ta.rate != tb.rate {
                        let code = if lb.path.is_empty() { "S201" } else { "S202" };
                        cx.error(
                            w.site,
                            code,
                            format!(
                                "`{text}`: {field} is a {}{} in the output and the input takes a {}{}",
                                kind_word(ka),
                                if ta.rate { " per second" } else { "" },
                                kind_word(kb),
                                if tb.rate { " per second" } else { "" }
                            ),
                            "wire fields of the same kind of tag",
                        );
                        continue;
                    }
                    let from = node_of_tag(g, cx, p.from.part, ta);
                    let to = node_of_tag(g, cx, p.to.part, tb);
                    if from == to {
                        continue;
                    }
                    let (fname, tname) = (g.nodes[from].name.clone(), g.nodes[to].name.clone());
                    let Some(path) = g.path(from, to) else {
                        if g.refused.contains(&(from.min(to), from.max(to))) {
                            continue;
                        }
                        let (fh, th) = (
                            format!("{}.frame.{}", cx.parts[p.from.part].name, bare(&fname)),
                            format!("{}.frame.{}", cx.parts[p.to.part].name, bare(&tname)),
                        );
                        cx.error(
                            w.site,
                            "S251",
                            format!("`{text}`: {field} is a {} in {fname}, and `{}` takes a {} in {tname}, and no frame path joins them", kind_word(ka), p.to.text, kind_word(kb)),
                            format!("join the frames: `.edge(from: {fh}, to: {th}, scale: [<n>], offset: [<x>])`"),
                        );
                        continue;
                    };
                    if ka == TagKind::Quantity && !path.aff.uniform() {
                        cx.error(
                            w.site,
                            "S254",
                            format!(
                                "`{text}`: {field} is a quantity (a length) in {fname}, and the path to {tname} scales its axes differently ({}): {}",
                                edge_text(&path.aff),
                                g.path_text(&path)
                            ),
                            "relate the frames with one scale for every axis (or a flip), or offer the value as a vector",
                        );
                        continue;
                    }
                    let mut c = Conversion {
                        field: lb.path.clone(),
                        kind: kind_word(ka),
                        rate: ta.rate,
                        from: fname,
                        to: tname,
                        aff: path.aff.clone(),
                        text: String::new(),
                    };
                    c.text = convert_text(&c);
                    convs.push(c);
                }
            }
        }
        out.push(convs);
    }
    out
}

/// A frame node's name as a handle writes it: the part's prefix dropped.
fn bare(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or(name)
}
