//! Review probes for the dock (commit 1ee1c77f), by rev62a. `red_probe_*` are findings not yet fixed.

use std::collections::{BTreeMap, HashMap};
use wb_abi::schema::event;
use wb_abi::{Event, Patch};
use wb_core::chrome::dock::{Dock, Pane, Place};
use wb_core::chrome::dock_model::{Dir, Layout, Node};
use wb_ui::dom::DomNode;

const KNOWN: [u32; 4] = [1, 2, 3, 4];

fn default_layout() -> Layout {
    Layout::new(Node::split(
        3,
        Dir::Row,
        vec![Node::tile(1, &[1]), Node::tile(2, &[2, 3, 4])],
        &[0.5, 0.5],
    ))
}

fn sound(l: &Layout) {
    fn walk(n: &Node, ids: &mut Vec<u32>) {
        ids.push(n.id());
        if let Node::Split(s) = n {
            assert!(s.kids.len() >= 2);
            assert_eq!(s.kids.len(), s.sizes.len());
            let total: f64 = s.sizes.iter().sum();
            assert!((total - 1.0).abs() < 1e-9, "sizes sum {total}");
            assert!(s.sizes.iter().all(|x| x.is_finite() && *x > 0.0), "{:?}", s.sizes);
            s.kids.iter().for_each(|k| walk(k, ids));
        }
    }
    let mut ids = Vec::new();
    if let Some(r) = &l.root {
        walk(r, &mut ids);
    }
    let n = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(n, ids.len(), "duplicate node ids");
    let mut open = l.open_views();
    let k = open.len();
    open.sort_unstable();
    open.dedup();
    assert_eq!(k, open.len());
}

fn stored(json: &str) -> Layout {
    Layout::deserialize(json.as_bytes(), &KNOWN, &default_layout())
}

#[test]
fn red_probe_stored_max_id_overflows() {
    let l = stored(r#"{"v":1,"root":{"t":"tile","id":4294967295,"views":[1,2],"active":1},"closed":[]}"#);
    sound(&l);
}

#[test]
fn red_probe_huge_sizes_become_zero_shares() {
    let l = stored(
        r#"{"v":1,"root":{"t":"split","id":1,"dir":"row","sizes":[1e308,1e308],"kids":[
        {"t":"tile","id":2,"views":[1],"active":1},{"t":"tile","id":3,"views":[2],"active":2}]},"closed":[]}"#,
    );
    sound(&l);
}

#[test]
fn red_probe_stored_tiny_share_is_under_the_floor() {
    let l = stored(
        r#"{"v":1,"root":{"t":"split","id":1,"dir":"row","sizes":[1e-300,1],"kids":[
        {"t":"tile","id":2,"views":[1],"active":1},{"t":"tile","id":3,"views":[2],"active":2}]},"closed":[]}"#,
    );
    sound(&l);
    if let Some(Node::Split(s)) = &l.root {
        assert!(s.sizes.iter().all(|x| *x >= 0.06 - 1e-9), "{:?}", s.sizes);
    }
}

#[test]
fn deep_nesting_in_storage_does_not_overflow_the_stack() {
    for depth in [1_000usize, 100_000] {
        let open = r#"{"t":"split","id":1,"dir":"row","sizes":[1],"kids":["#.repeat(depth);
        let json = format!("{{\"v\":1,\"root\":{open}{{}}{},\"closed\":[]}}", "]}".repeat(depth));
        sound(&stored(&json));
    }
    let json = format!(
        "{{\"v\":1,\"root\":{}{},\"closed\":[]}}",
        "[".repeat(200_000),
        "]".repeat(200_000)
    );
    sound(&stored(&json));
}

struct Lcg(u64);
impl Lcg {
    fn next(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 33) as usize) % n
    }
}

#[test]
fn hostile_bytes_never_panic_and_stay_sound() {
    let good = default_layout().serialize().into_bytes();
    let mut rng = Lcg(7);
    for round in 0..3000 {
        let mut b = good.clone();
        match round % 4 {
            0 => b.truncate(rng.next(b.len())),
            1 => {
                let i = rng.next(b.len());
                b[i] = rng.next(256) as u8;
            }
            2 => {
                let i = rng.next(b.len());
                let j = rng.next(b.len());
                b.swap(i, j);
            }
            _ => b = (0..rng.next(80)).map(|_| rng.next(256) as u8).collect(),
        }
        let l = Layout::deserialize(&b, &KNOWN, &default_layout());
        sound(&l);
        assert_eq!(l, l.clone().normalize(&KNOWN), "normalize is idempotent");
        let rt = Layout::deserialize(l.serialize().as_bytes(), &KNOWN, &default_layout());
        assert_eq!(l, rt, "round trip");
        for p in KNOWN {
            assert!(l.open_views().contains(&p) || l.closed.contains(&p), "pane {p} lost");
        }
    }
}

#[test]
fn old_shapes_normalize() {
    for json in [
        r#"{"v":0,"root":null}"#,
        r#"{"v":1}"#,
        r#"{"v":1,"root":{"t":"tile","views":"x"}}"#,
        r#"{"v":1,"root":{"t":"tile","id":1,"views":[1,1,9,-1,1.5],"active":9},"closed":[2,2,77,"a"]}"#,
        r#"{"v":1,"root":{"t":"split","kids":[]},"closed":[]}"#,
        r#"{"v":1,"root":null,"closed":[1,2,3,4]}"#,
        r#"{"v":1,"root":null,"closed":[]}"#,
        "",
        "null",
        "[]",
    ] {
        sound(&stored(json));
    }
}

// ---- the dock end to end, with a page that loses what a removed node holds ----

#[derive(Default)]
struct Page {
    parent: HashMap<u32, u32>,
    kids: HashMap<u32, Vec<u32>>,
    attrs: HashMap<u32, BTreeMap<String, String>>,
    lost: Vec<u32>,
}
impl Page {
    fn add(&mut self, id: u32, parent: u32, before: u32) {
        assert!(self.kids.insert(id, Vec::new()).is_none(), "node {id} made twice");
        self.attrs.insert(id, BTreeMap::new());
        self.place(id, parent, before);
    }
    fn place(&mut self, id: u32, parent: u32, before: u32) {
        let list = self.kids.get_mut(&parent).unwrap_or_else(|| panic!("no node {parent}"));
        let at = if before == 0 {
            list.len()
        } else {
            list.iter().position(|k| *k == before).expect("before")
        };
        list.insert(at, id);
        self.parent.insert(id, parent);
    }
    fn detach(&mut self, id: u32) {
        let p = *self.parent.get(&id).unwrap_or_else(|| panic!("no node {id}"));
        self.kids.get_mut(&p).unwrap().retain(|k| *k != id);
    }
    fn forget(&mut self, id: u32) {
        for k in self.kids.remove(&id).unwrap_or_default() {
            self.forget(k);
        }
        self.parent.remove(&id);
        self.attrs.remove(&id);
        self.lost.push(id);
    }
    fn apply(&mut self, ps: &[Patch]) {
        for p in ps {
            match p {
                Patch::Create { id, parent, .. } => self.add(*id, *parent, 0),
                Patch::CreateBefore { id, parent, before, .. } | Patch::TextNode { id, parent, before, .. } => {
                    self.add(*id, *parent, *before)
                }
                Patch::Move { id, parent, before } => {
                    self.detach(*id);
                    self.place(*id, *parent, *before);
                }
                Patch::Attr { id, name, value } => {
                    self.attrs
                        .get_mut(id)
                        .unwrap_or_else(|| panic!("no node {id}"))
                        .insert(name.clone(), value.clone());
                }
                Patch::RemoveAttr { id, name } => {
                    self.attrs
                        .get_mut(id)
                        .unwrap_or_else(|| panic!("no node {id}"))
                        .remove(name);
                }
                Patch::Remove { id } => {
                    self.detach(*id);
                    self.forget(*id);
                }
                Patch::Clear { id } => {
                    for k in std::mem::take(self.kids.get_mut(id).expect("node")) {
                        self.forget(k);
                    }
                }
                _ => {}
            }
        }
    }
    /// Whether `id` is under node 8 or the stash 17.
    fn reachable(&self, mut id: u32) -> bool {
        loop {
            if id == 8 || id == 17 {
                return true;
            }
            match self.parent.get(&id) {
                Some(&p) if p != 0 => id = p,
                _ => return false,
            }
        }
    }
}

fn all<'a>(n: &'a DomNode, out: &mut Vec<&'a DomNode>) {
    out.push(n);
    n.kids.iter().for_each(|k| all(k, out));
}

fn panes(n: u32) -> Vec<Pane> {
    (1..=n)
        .map(|i| Pane {
            id: i,
            title: format!("P{i}"),
            tip: String::new(),
            host: 100 + i,
        })
        .collect()
}

fn ev(kind: u32, node: u32, x: f32, y: f32, under: Vec<u32>, value: &str, w: f32) -> Event {
    Event {
        node,
        target: node,
        kind,
        mods: 0,
        pointer: 1,
        x,
        y,
        box_w: w,
        box_h: 600.0,
        value: value.into(),
        under,
    }
}

fn check(dock: &mut Dock, page: &mut Page, n: u32, seed: u64, bytes: &mut Vec<u8>) {
    let p = dock.render();
    page.apply(&p);
    for r in dock.take_requests() {
        if let wb_abi::Request::StorageSet { bytes: b, .. } = r {
            *bytes = b;
        }
    }
    assert!(
        page.lost.iter().all(|id| !(101..=106).contains(id)),
        "seed {seed}: host lost {:?}",
        page.lost
    );
    for i in 1..=6u32 {
        assert!(page.reachable(100 + i), "seed {seed}: host {} detached", 100 + i);
    }
    sound(dock.layout());
    if !bytes.is_empty() {
        let known: Vec<u32> = (1..=n).collect();
        sound(&Layout::deserialize(bytes, &known, &default_layout()));
    }
}

/// The fast suite's sample of the 40 seeds below: the first ten.
#[test]
fn a_sample_of_the_fuzz_every_host_survives_and_the_layout_stays_sound() {
    fuzz(10);
}

#[test]
#[ignore = "prerelease"]
fn fuzz_every_host_survives_and_the_layout_stays_sound() {
    fuzz(40);
}

fn fuzz(seeds: u64) {
    let mut seen = std::collections::HashSet::new();
    let mut splits = 0;
    for seed in 0..seeds {
        let mut rng = Lcg(seed + 1);
        let mut page = Page::default();
        page.kids.insert(0, vec![]);
        page.add(8, 0, 0);
        page.add(17, 0, 0);
        let mut n = 4;
        for p in panes(6) {
            page.add(p.host, 17, 0);
        }
        let mut dock = Dock::new(
            Place {
                host: 8,
                stash: 17,
                first: 1 << 20,
                span: 1 << 20,
            },
            default_layout(),
        );
        dock.set_panes(panes(n));
        dock.use_key("k");
        let mut bytes = Vec::new();
        check(&mut dock, &mut page, n, seed, &mut bytes);
        for _ in 0..300 {
            let mut nodes = Vec::new();
            if let Some(d) = dock.dom() {
                all(d, &mut nodes);
            }
            let ids: Vec<u32> = nodes.iter().map(|d| d.id).collect();
            let pick = |rng: &mut Lcg| ids[rng.next(ids.len())];
            match [0, 2, 2, 2, 2, 2, 2, 2, 2, 3, 4, 5, 6, 7, 8][rng.next(15)] {
                0 | 1 | 3 => {
                    let id = pick(&mut rng);
                    dock.click(id);
                }
                2 => {
                    let tabs: Vec<u32> = nodes
                        .iter()
                        .filter(|d| d.key.as_deref().is_some_and(|k| k.starts_with("Tab")))
                        .map(|d| d.id)
                        .collect();
                    let down = if tabs.is_empty() {
                        pick(&mut rng)
                    } else {
                        tabs[rng.next(tabs.len())]
                    };
                    dock.event(&ev(event::POINTER_DOWN, down, 100.0, 10.0, vec![down], "", 1000.0));
                    dock.event(&ev(event::POINTER_MOVE, down, 110.0, 10.0, vec![down], "", 1000.0));
                    // the zones exist only once drawn
                    check(&mut dock, &mut page, n, seed, &mut bytes);
                    let mut after = Vec::new();
                    if let Some(d) = dock.dom() {
                        all(d, &mut after);
                    }
                    let targets: Vec<u32> = after
                        .iter()
                        .filter(|d| {
                            d.key.as_deref().is_some_and(|k| {
                                k.starts_with("Zone") || k.starts_with("Strip") || k.starts_with("Tab")
                            })
                        })
                        .map(|d| d.id)
                        .collect();
                    let edges: Vec<u32> = after
                        .iter()
                        .filter(|d| d.key.as_deref().is_some_and(|k| k.contains("Edge")))
                        .map(|d| d.id)
                        .collect();
                    let targets = if !edges.is_empty() && rng.next(3) != 0 {
                        edges
                    } else {
                        targets
                    };
                    let under: Vec<u32> = if targets.is_empty() || rng.next(6) == 0 {
                        (0..1 + rng.next(3)).map(|_| after[rng.next(after.len())].id).collect()
                    } else {
                        vec![targets[rng.next(targets.len())]]
                    };
                    dock.event(&ev(event::POINTER_MOVE, down, 120.0, 10.0, under.clone(), "", 1000.0));
                    check(&mut dock, &mut page, n, seed, &mut bytes);
                    let up = if rng.next(5) == 0 {
                        event::POINTER_CANCEL
                    } else {
                        event::POINTER_UP
                    };
                    dock.event(&ev(up, down, 120.0, 10.0, under, "", 1000.0));
                }
                5 => {
                    let g = pick(&mut rng);
                    let x = (rng.next(1400) as f32) - 200.0;
                    dock.event(&ev(event::POINTER_DOWN, g, x, x, vec![g], "", 1000.0));
                    dock.event(&ev(event::POINTER_MOVE, g, x, x, vec![g], "", 1000.0));
                    dock.event(&ev(event::POINTER_UP, g, x, x, vec![g], "", 1000.0));
                }
                6 => {
                    let g = pick(&mut rng);
                    let v = ["0", "100", "-50", "1e400", "NaN", "inf", "37.5", "abc", "1e-320"][rng.next(9)];
                    dock.event(&ev(event::INPUT, g, 0.0, 0.0, vec![], v, 1000.0));
                }
                7 => {
                    let root = nodes.first().map_or(0, |d| d.id);
                    let w = [500.0, 1200.0, 900.0, 901.0][rng.next(4)];
                    dock.event(&ev(event::RESIZE, root, 0.0, 0.0, vec![], "", w));
                }
                _ => {
                    n = 1 + rng.next(6) as u32;
                    dock.set_panes(panes(n));
                }
            }
            check(&mut dock, &mut page, n, seed, &mut bytes);
            seen.insert(dock.layout().serialize());
            splits += usize::from(dock.layout().tiles().len() >= 3);
        }
    }
    assert!(
        seen.len() as u64 > 5 * seeds,
        "the fuzz reached only {} layouts",
        seen.len()
    );
    assert!(
        splits as u64 > 25 * seeds / 2,
        "too few steps with three tiles: {splits}"
    );
}
