//! A layout as the bytes the page keeps: JSON `{"v":1,"root":...,"closed":[...]}`, and the reading back that falls to the
//! default on anything this version did not write.

use super::dock_model::{Dir, Layout, MAX_DEPTH, Node, PaneId, Split, Tile, VERSION};
use wb_base::json::{Value, canonical, parse};

fn num(n: u32) -> Value {
    Value::Number(f64::from(n))
}

fn write_node(n: &Node) -> Value {
    match n {
        Node::Tile(t) => Value::object([
            ("t", Value::string("tile")),
            ("id", num(t.id)),
            ("views", Value::Array(t.views.iter().map(|&v| num(v)).collect())),
            ("active", t.active.map_or(Value::Null, num)),
        ]),
        Node::Split(s) => Value::object([
            ("t", Value::string("split")),
            ("id", num(s.id)),
            ("dir", Value::string(if s.dir == Dir::Col { "col" } else { "row" })),
            ("kids", Value::Array(s.kids.iter().map(write_node).collect())),
            (
                "sizes",
                Value::Array(s.sizes.iter().map(|&x| Value::Number(x)).collect()),
            ),
        ]),
    }
}

fn pane(v: &Value) -> Option<u32> {
    let n = v.as_f64()?;
    (n.fract() == 0.0 && (0.0..=f64::from(u32::MAX)).contains(&n)).then_some(n as u32)
}

/// A node as written, as far as it can be read; `normalize` repairs the rest.
fn read_node(v: &Value, depth: usize) -> Option<Node> {
    if depth > MAX_DEPTH {
        return None;
    }
    let id = v.get("id").and_then(pane).unwrap_or(0);
    match v.get("t")?.as_str()? {
        "tile" => {
            let views: Vec<PaneId> = v.get("views")?.as_array()?.iter().filter_map(pane).collect();
            Some(Node::Tile(Tile {
                id,
                active: v.get("active").and_then(pane),
                views,
            }))
        }
        "split" => {
            let kids = v.get("kids")?.as_array()?;
            let sizes = v.get("sizes").and_then(Value::as_array).unwrap_or(&[]);
            let (mut out, mut shares) = (Vec::new(), Vec::new());
            for (i, k) in kids.iter().enumerate() {
                if let Some(n) = read_node(k, depth + 1) {
                    out.push(n);
                    shares.push(sizes.get(i).and_then(Value::as_f64).unwrap_or(f64::NAN));
                }
            }
            let dir = if v.get("dir").and_then(Value::as_str) == Some("col") {
                Dir::Col
            } else {
                Dir::Row
            };
            Some(Node::Split(Split {
                id,
                dir,
                kids: out,
                sizes: shares,
            }))
        }
        _ => None,
    }
}

/// Whether a stored layout (as `serialize` wrote it) names `pane`: in a tile, or among the closed.
pub fn mentions(text: &[u8], pane: PaneId) -> bool {
    fn walk(v: &Value, pane: PaneId) -> bool {
        let has = |key: &str| {
            v.get(key)
                .and_then(Value::as_array)
                .is_some_and(|a| a.iter().filter_map(self::pane).any(|p| p == pane))
        };
        has("views")
            || v.get("kids")
                .and_then(Value::as_array)
                .is_some_and(|k| k.iter().any(|k| walk(k, pane)))
    }
    let Some(data) = std::str::from_utf8(text).ok().and_then(|t| parse(t).ok()) else {
        return false;
    };
    let closed = data
        .get("closed")
        .and_then(Value::as_array)
        .is_some_and(|a| a.iter().filter_map(self::pane).any(|p| p == pane));
    closed || data.get("root").is_some_and(|r| walk(r, pane))
}

impl Layout {
    pub fn serialize(&self) -> String {
        canonical(&Value::object([
            ("v", num(VERSION)),
            ("root", self.root.as_ref().map_or(Value::Null, write_node)),
            ("closed", Value::Array(self.closed.iter().map(|&v| num(v)).collect())),
        ]))
    }

    /// A stored layout read back, normalized to the panes that exist now. Anything this version did not write (not JSON,
    /// another version, a root that holds no pane) gives `fallback`, normalized the same way.
    pub fn deserialize(text: &[u8], known: &[PaneId], fallback: &Layout) -> Layout {
        let again = || fallback.clone().normalize(known);
        let Ok(text) = std::str::from_utf8(text) else {
            return again();
        };
        let Ok(data) = parse(text) else { return again() };
        let (Some(version), Some(root)) = (data.get("v").and_then(Value::as_f64), data.get("root")) else {
            return again();
        };
        if version != f64::from(VERSION) {
            return again();
        }
        let raw = match root {
            Value::Null => None,
            Value::Object(_) => read_node(root, 0),
            _ => return again(),
        };
        let closed: Vec<PaneId> = data
            .get("closed")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(pane).collect())
            .unwrap_or_default();
        // with every pane called closed, `normalize` adds none: what is left of the root is all it held
        let held = Layout {
            root: raw.clone(),
            closed: known.to_vec(),
        };
        if matches!(root, Value::Object(_)) && held.normalize(known).root.is_none() {
            return again();
        }
        Layout { root: raw, closed }.normalize(known)
    }
}
