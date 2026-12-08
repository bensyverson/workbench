//! Plays every Control of a Program file's generated `controls` form and prints, per control and value, the text the page
//! would commit (the lines that changed). The control-to dogfood's driver (`scripts/control-to-dogfood`): a Control with
//! `to:` writes a literal of its target's type at its target's place, and this shows where and in what form.
//!
//! Usage: `cargo run -p wb-core --example play_controls -- <entry.bench> <packages dir>`
//! `<packages dir>/<name>/*.bench` are the packages the entry `use`s. Prints one JSON object per line:
//! `{"control": {<attrs of the changed node>}, "sent": "<value>", "commit": bool, "before": "<text>", "after": "<text>"}`.

use std::collections::BTreeMap;
use wb_abi::schema::event;
use wb_abi::{Event, Patch, RunFile};
use wb_core::live::Live;
use wb_core::sources::sources_of;

fn ev(node: u32, value: &str) -> Event {
    Event {
        node,
        target: node,
        kind: event::CHANGE_VALUE,
        mods: 0,
        pointer: 1,
        x: 0.0,
        y: 0.0,
        box_w: 0.0,
        box_h: 0.0,
        value: value.to_owned(),
        under: vec![],
    }
}

fn json(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

fn json_list(v: &[String]) -> String {
    format!("[{}]", v.iter().map(|s| json(s)).collect::<Vec<_>>().join(","))
}

/// What a form's patches built: each listening node with its attributes, and its `option` children's values.
struct Changer {
    id: u32,
    attrs: BTreeMap<String, String>,
    /// Each option's value and the text it shows.
    options: Vec<(String, String)>,
}

fn changers(shown: &[Patch]) -> (Vec<Changer>, Vec<String>) {
    let mut tag: BTreeMap<u32, String> = BTreeMap::new();
    let mut parent: BTreeMap<u32, u32> = BTreeMap::new();
    let mut attrs: BTreeMap<u32, BTreeMap<String, String>> = BTreeMap::new();
    let mut text: BTreeMap<u32, String> = BTreeMap::new();
    for p in shown {
        match p {
            Patch::Create {
                id, parent: pa, tag: t, ..
            }
            | Patch::CreateBefore {
                id, parent: pa, tag: t, ..
            } => {
                tag.insert(*id, t.clone());
                parent.insert(*id, *pa);
            }
            Patch::Attr { id, name, value } | Patch::Prop { id, name, value } => {
                attrs.entry(*id).or_default().insert(name.clone(), value.clone());
            }
            Patch::Text { id, text: t } => {
                text.insert(*id, t.clone());
            }
            Patch::TextNode { parent, text: t, .. } => {
                text.entry(*parent).or_default().push_str(t);
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    let shown_text: Vec<String> = text.values().filter(|t| !t.trim().is_empty()).cloned().collect();
    for p in shown {
        if let Patch::Listen { id, event: e } = p
            && *e == event::CHANGE_VALUE
        {
            let options = tag
                .iter()
                .filter(|(o, t)| t.as_str() == "option" && parent.get(o) == Some(id))
                .map(|(o, _)| {
                    let shown = text.get(o).cloned().unwrap_or_default();
                    let value = attrs.get(o).and_then(|a| a.get("value")).cloned();
                    (value.unwrap_or_else(|| shown.clone()), shown)
                })
                .collect();
            let mut a = attrs.get(id).cloned().unwrap_or_default();
            a.insert("tag".into(), tag.get(id).cloned().unwrap_or_default());
            out.push(Changer {
                id: *id,
                attrs: a,
                options,
            });
        }
    }
    (out, shown_text)
}

/// The values to send to a changer: a number input gets one inside its range (three quarters up, to its step), a
/// checkbox both, a select each of its options, a color one, a text a probe.
fn probes(c: &Changer) -> Vec<String> {
    let a = &c.attrs;
    let num = |k: &str| a.get(k).and_then(|v| v.parse::<f64>().ok());
    match (a.get("tag").map(String::as_str), a.get("type").map(String::as_str)) {
        (_, Some("checkbox")) => vec!["true".into(), "false".into()],
        (_, Some("color")) => vec!["#ff0000".into()],
        (_, Some("radio")) => vec![a.get("value").cloned().unwrap_or_else(|| "true".into())],
        (Some("select"), _) => c.options.iter().map(|(v, _)| v.clone()).collect(),
        (_, Some("text")) | (Some("textarea"), _) => vec!["probe".into()],
        (_, Some("number" | "range")) => {
            let lo = num("min").unwrap_or(0.0);
            let hi = num("max").unwrap_or(lo + 10.0);
            let step = num("step").unwrap_or(0.0);
            let mut v = lo + 0.75 * (hi - lo);
            if step > 0.0 {
                v = lo + ((v - lo) / step).round() * step;
            }
            vec![format!("{v}")]
        }
        _ => vec![],
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [entry, packages] = args.as_slice() else {
        eprintln!("usage: play_controls <entry.bench> <packages dir>");
        std::process::exit(2);
    };
    let text = std::fs::read_to_string(entry).expect("the entry file reads");
    let mut files = Vec::new();
    if let Ok(dir) = std::fs::read_dir(packages) {
        for pkg in dir.flatten().filter(|e| e.path().is_dir()) {
            let name = pkg.file_name().to_string_lossy().into_owned();
            for f in std::fs::read_dir(pkg.path()).expect("a package folder reads").flatten() {
                let path = f.path();
                if path.extension().is_some_and(|x| x == "bench") {
                    files.push(RunFile {
                        pkg: 0,
                        path: format!("{name}/{}", f.file_name().to_string_lossy()),
                        text: std::fs::read_to_string(&path).expect("a module reads"),
                    });
                }
            }
        }
    }
    let name = std::path::Path::new(entry)
        .file_name()
        .map_or_else(|| "entry.bench".into(), |n| n.to_string_lossy().into_owned());
    let open = || match Live::open_in(&name, &text, sources_of(&files)) {
        Ok(Some(l)) => l,
        Ok(None) => {
            println!("{{\"error\": \"the file has no views to open\"}}");
            std::process::exit(1)
        }
        Err(e) => {
            println!("{{\"error\": {}}}", json(&e));
            std::process::exit(1)
        }
    };
    let mut first = open();
    let Some(at) = first.views().iter().position(|v| v.name == "controls") else {
        println!("{{\"error\": \"no generated controls view: the file declares no Control\"}}");
        std::process::exit(1)
    };
    let (found, texts) = changers(&first.show(at));
    println!("{{\"controls\": {}, \"texts\": {}}}", found.len(), json_list(&texts));
    let before = first.in_force();
    for (i, c) in found.iter().enumerate() {
        for sent in probes(c) {
            let mut live = open();
            let shown = live.show(at);
            let (now, _) = changers(&shown);
            let Some(me) = now.get(i) else { continue };
            let r = live.event(&ev(me.id, &sent));
            let committed = r.commit.is_some();
            live.tick();
            let after = live.in_force();
            let attrs = c
                .attrs
                .iter()
                .map(|(k, v)| format!("{}: {}", json(k), json(v)))
                .collect::<Vec<_>>()
                .join(", ");
            let options = c
                .options
                .iter()
                .map(|(v, t)| format!("[{},{}]", json(v), json(t)))
                .collect::<Vec<_>>()
                .join(",");
            println!(
                "{{\"index\": {i}, \"control\": {{{attrs}}}, \"options\": [{options}], \"sent\": {}, \"commit\": {committed}, \"before\": {}, \"after\": {}}}",
                json(&sent),
                json(&before),
                json(&after)
            );
        }
    }
}
