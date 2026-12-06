//! Questions asked of a solved tree: which siblings differ only in data, and what is below what scrolling shows.

use crate::solve::SolvedBox;
use crate::values::stringify;
use std::collections::{HashMap, HashSet};

/// How many siblings of one shape it takes before only the first prints: a few buttons stay readable.
pub const COLLAPSE: usize = 4;
/// Props that hold a box's data rather than its look.
pub const DATA: [&str; 5] = ["key", "value", "min", "max", "step"];
/// Props that change how a box looks and not where it goes, so not what is wrong with it.
pub const LOOKS: [&str; 6] = ["color", "background", "tone", "bold", "line", "disabled"];

/// Numbers each box by its shape, which is the box apart from its data and its place: what two siblings must share to
/// print as one. A shape names its children by their numbers, not their text, which would double at every level.
pub struct Shapes<'a> {
    ignore: &'a [&'a str],
    numbers: HashMap<String, usize>,
    known: HashMap<String, usize>,
}

impl<'a> Shapes<'a> {
    pub fn new(ignore: &'a [&'a str]) -> Shapes<'a> {
        Shapes {
            ignore,
            numbers: HashMap::new(),
            known: HashMap::new(),
        }
    }

    pub fn of(&mut self, b: &SolvedBox) -> usize {
        if let Some(&n) = self.known.get(&b.path) {
            return n;
        }
        let mut props: Vec<(&str, String)> = b
            .props
            .iter()
            .filter(|(name, _)| !self.ignore.contains(name))
            .map(|(name, v)| {
                let shown = if name == "send" {
                    match v {
                        wb_base::Value::Object(m) => {
                            let mut keys: Vec<&String> = m.keys().collect();
                            keys.sort();
                            format!("{keys:?}")
                        }
                        v => stringify(v),
                    }
                } else {
                    stringify(v)
                };
                (name, shown)
            })
            .collect();
        props.sort_by(|a, b| a.0.cmp(b.0));
        let kids: Vec<usize> = b.children.iter().map(|c| self.of(c)).collect();
        let key = format!("{:?}|{:?}|{props:?}|{kids:?}", b.kind, b.col);
        let next = self.numbers.len();
        let n = *self.numbers.entry(key).or_insert(next);
        self.known.insert(b.path.clone(), n);
        n
    }
}

/// A box's children of one shape, where there are enough to collapse them; tabs keep every child. Each member's
/// entry is the indexes (into `children`) of all of its kind.
pub fn repeats(b: &SolvedBox, shapes: &mut Shapes, least: usize) -> Vec<Option<Vec<usize>>> {
    let mut alike: Vec<(usize, Vec<usize>)> = Vec::new();
    if b.kind != crate::node::NodeType::Tabs {
        for (i, c) in b.children.iter().enumerate() {
            let key = shapes.of(c);
            match alike.iter_mut().find(|(k, _)| *k == key) {
                Some((_, members)) => members.push(i),
                None => alike.push((key, vec![i])),
            }
        }
    }
    let mut of = vec![None; b.children.len()];
    for (_, members) in alike {
        if members.len() >= least {
            for &m in &members {
                of[m] = Some(members.clone());
            }
        }
    }
    of
}

/// Each box's path with every repeated sibling read as the first.
pub fn canonical(root: &SolvedBox, ignore: &[&str], least: usize) -> HashMap<String, String> {
    let mut shapes = Shapes::new(ignore);
    let mut paths = HashMap::new();
    paths.insert(root.path.clone(), root.path.clone());
    fn walk(b: &SolvedBox, shapes: &mut Shapes, least: usize, paths: &mut HashMap<String, String>) {
        let same = repeats(b, shapes, least);
        for (i, c) in b.children.iter().enumerate() {
            let first = same[i].as_ref().map_or(c, |m| &b.children[m[0]]);
            let mine = paths[&b.path].clone();
            paths.insert(c.path.clone(), format!("{mine}{}", &first.path[b.path.len()..]));
            walk(c, shapes, least, paths);
        }
    }
    walk(root, &mut shapes, least, &mut paths);
    paths
}

/// The boxes wholly below the bottom of a box that scrolls. A header row stays at the top, so neither it nor its
/// cells are among them.
pub fn hidden(root: &SolvedBox) -> HashSet<String> {
    fn walk(b: &SolvedBox, scroller: Option<(f64, f64)>, out: &mut HashSet<String>) {
        if b.props.get("header").is_some_and(|h| *h == wb_base::Value::Bool(true)) {
            return;
        }
        if let Some((y, h)) = scroller
            && b.y >= y + h
        {
            out.insert(b.path.clone());
        }
        let tighter = if b.props.get("scroll") == Some(&wb_base::Value::Bool(true))
            && scroller.is_none_or(|(y, h)| b.y + b.h < y + h)
        {
            Some((b.y, b.h))
        } else {
            scroller
        };
        for c in &b.children {
            walk(c, tighter, out);
        }
    }
    let mut out = HashSet::new();
    walk(root, None, &mut out);
    out
}

/// Every box, the outer first.
pub fn every(root: &SolvedBox) -> Vec<&SolvedBox> {
    let mut out = vec![root];
    for c in &root.children {
        out.extend(every(c));
    }
    out
}
