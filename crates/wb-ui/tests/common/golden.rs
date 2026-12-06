//! The frames web/test/dom-views.test.mjs applies to a fake DOM: what the Rust diff says for each state of
//! the fixture views, as the bytes the page would read, with the markup the page must end up holding.
//! Regenerate with `cargo run -p wb-ui --example gen_view_frames > web/test/fixtures/view-frames.json`.
#![allow(dead_code)]

use super::{checked, fixture::SOURCE, run};
use wb_abi::Frame;
use wb_ui::lower::Options;
use wb_ui::read::Reader;
use wb_ui::view::View;

/// Node 0 is the page's root, which the view fills.
const HOST: u32 = 0;

/// A scenario: the functions it renders in turn, and the extent function if the view is framed.
const SCENARIOS: &[(&str, &[&str], Option<&str>)] = &[
    (
        "a recursive tree, then one row more and a label changed",
        &["tree_a", "tree_b", "tree_a"],
        None,
    ),
    (
        "a framed cross-section whose y runs up, then a moved handle",
        &["section_a", "section_b"],
        Some("section_extent"),
    ),
];

fn base64(bytes: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | u32::from(*b) << (16 - 8 * i));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(A[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

fn json_string(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The golden file's text.
pub fn json() -> String {
    let ck = checked(SOURCE);
    let mut out = format!("{{\n  \"version\": {},\n  \"scenarios\": [", wb_abi::schema::VERSION);
    for (si, (name, steps, extent)) in SCENARIOS.iter().enumerate() {
        let mut view = View::new(HOST, wb_abi::schema::VIEW_NODE_BASE, 100_000);
        out.push_str(if si == 0 { "\n    " } else { ",\n    " });
        out.push_str(&format!("{{ \"name\": {}, \"steps\": [", json_string(name)));
        for (i, f) in steps.iter().enumerate() {
            let reader = Reader::new(&ck);
            let node = reader.node(&run(&ck, f)).expect("node");
            let ext = extent.map(|e| reader.extent(&run(&ck, e)).expect("extent"));
            let rendered = view.render(&node, ext.as_ref(), &Options::default()).expect("fits");
            let mut bytes = Vec::new();
            Frame {
                patches: rendered.patches,
                ..Frame::default()
            }
            .encode(&mut bytes);
            let markup = view.dom().expect("shown").markup();
            out.push_str(if i == 0 { "\n      " } else { ",\n      " });
            out.push_str(&format!(
                "{{ \"fn\": {}, \"frame\": \"{}\", \"markup\": {} }}",
                json_string(f),
                base64(&bytes),
                json_string(&markup)
            ));
        }
        out.push_str("\n    ] }");
    }
    out.push_str("\n  ]\n}\n");
    out
}
