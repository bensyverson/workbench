#![doc = include_str!("../README.md")]

/// A document the page opens: a name and its text.
#[derive(Clone, Copy, Debug)]
pub struct Doc<'a> {
    pub name: &'a str,
    pub text: &'a str,
}

const INDEX: &str = include_str!("../../../web/index.html");
const CSS: &str = include_str!("../../../web/host.css");

/// The thin layer's modules in dependency order: each may import only from the ones before it.
const MODULES: [(&str, &str); 5] = [
    ("abi.js", include_str!("../../../web/abi.js")),
    ("dom.js", include_str!("../../../web/dom.js")),
    ("text-input.js", include_str!("../../../web/text-input.js")),
    ("host.js", include_str!("../../../web/host.js")),
    ("boot.js", include_str!("../../../web/boot.js")),
];

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Standard base64 with padding.
pub fn base64(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = u32::from(c[0]) << 16 | u32::from(*c.get(1).unwrap_or(&0)) << 8 | u32::from(*c.get(2).unwrap_or(&0));
        for i in 0..4 {
            if i <= c.len() {
                out.push(B64[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// The modules as one module script: a one-line `import` is dropped and a leading `export `
/// removed, so the files concatenate in order. Multi-line imports are not supported.
pub fn join_modules(files: &[(&str, &str)]) -> String {
    let mut out = String::new();
    for (name, src) in files {
        out.push_str(&format!("// ---- {name}\n"));
        for line in src.lines() {
            if line.starts_with("import ") {
                continue;
            }
            out.push_str(line.strip_prefix("export ").unwrap_or(line));
            out.push('\n');
        }
    }
    out
}

/// A JSON string literal, with `<` escaped so the text can sit inside a `<script>` element.
fn json_string(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '<' => out.push_str("\\u003c"),
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The single-file page: opens from disk with no sibling files.
pub fn build(wasm: &[u8], docs: &[Doc]) -> String {
    let list: Vec<String> = docs
        .iter()
        .map(|d| format!("{{\"name\":{},\"text\":{}}}", json_string(d.name), json_string(d.text)))
        .collect();
    let data = format!(
        "<script type=\"application/octet-stream\" id=\"wb-wasm\">{}</script>\n<script type=\"application/json\" id=\"wb-docs\">[{}]</script>",
        base64(wasm),
        list.join(",")
    );
    let script = format!("<script type=\"module\">\n{}</script>", join_modules(&MODULES));
    INDEX
        .replace("<!--wb:css-->", &format!("<style>\n{CSS}</style>"))
        .replace("<!--wb:data-->", &data)
        .replace("<!--wb:script-->", &script)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_the_rfc_vectors() {
        for (i, o) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("fooba", "Zm9vYmE="),
            ("foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(base64(i.as_bytes()), o);
        }
        assert_eq!(base64(&[0xff, 0xfe, 0xfd, 0x00]), "//79AA==");
    }

    #[test]
    fn modules_join_without_imports_or_exports() {
        let j = join_modules(&[
            ("a.js", "export const X = 1;\n"),
            (
                "b.js",
                "import { X } from \"./a.js\";\nexport function f() { return X; }\nconst y = \"export \";\n",
            ),
        ]);
        assert!(!j.contains("import "));
        assert!(j.contains("\nconst X = 1;\n"));
        assert!(j.contains("\nfunction f() { return X; }\n"));
        assert!(j.contains("const y = \"export \";"), "only a leading export goes");
    }

    #[test]
    fn json_strings_survive_a_script_element() {
        let s = json_string("a</script>\u{2028}\"q\"\n\\");
        assert!(!s.contains("</script"));
        assert!(!s.contains('\n'));
        assert_eq!(s, "\"a\\u003c/script>\\u2028\\\"q\\\"\\n\\\\\"");
    }

    #[test]
    fn the_built_page_holds_the_wasm_the_docs_and_every_module() {
        let page = build(
            &[1, 2, 3],
            &[Doc {
                name: "a.bench",
                text: "bench 1\n",
            }],
        );
        assert!(page.contains(">AQID</script>"));
        assert!(page.contains("{\"name\":\"a.bench\",\"text\":\"bench 1\\n\"}"));
        assert!(page.contains("<script type=\"module\">"));
        assert!(!page.contains("<!--wb:"), "every marker is filled");
        assert!(!page.lines().any(|l| l.starts_with("import ")));
        for (name, _) in MODULES {
            assert!(page.contains(&format!("// ---- {name}")));
        }
    }
}
