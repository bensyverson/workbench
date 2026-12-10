#![doc = include_str!("../README.md")]

/// A document the page opens: a name and its text.
#[derive(Clone, Copy, Debug)]
pub struct Doc<'a> {
    pub name: &'a str,
    pub text: &'a str,
    /// The package the file is of (its path is then `name`, inside the package); `None` for the Program.
    pub package: Option<&'a str>,
}

mod artifact;
mod gzip;
pub mod loader;

pub use artifact::{Capability, PAGE_SET, capabilities, declaration};

const INDEX: &str = include_str!("../../../web/index.html");
const CSS: &str = include_str!("../../../web/host.css");

/// The thin layer's modules in dependency order: each may import only from the ones before it.
const MODULES: [(&str, &str); 19] = [
    ("abi.js", include_str!("../../../web/abi.js")),
    ("measure.js", include_str!("../../../web/measure.js")),
    ("dom.js", include_str!("../../../web/dom.js")),
    ("devices.js", include_str!("../../../web/devices.js")),
    ("device-feed.js", include_str!("../../../web/device-feed.js")),
    ("lock-overlay.js", include_str!("../../../web/lock-overlay.js")),
    ("cap.js", include_str!("../../../web/cap.js")),
    ("gpu.js", include_str!("../../../web/gpu.js")),
    ("audio.js", include_str!("../../../web/audio.js")),
    ("text-input.js", include_str!("../../../web/text-input.js")),
    ("compiled.js", include_str!("../../../web/compiled.js")),
    ("relay.js", include_str!("../../../web/relay.js")),
    ("runner.js", include_str!("../../../web/runner.js")),
    ("host.js", include_str!("../../../web/host.js")),
    ("coalesce.js", include_str!("../../../web/coalesce.js")),
    ("frame-pace.js", include_str!("../../../web/frame-pace.js")),
    ("agent.js", include_str!("../../../web/agent.js")),
    ("docs.js", include_str!("../../../web/docs.js")),
    ("boot.js", include_str!("../../../web/boot.js")),
];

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

/// `text` as HTML text: the characters that could open or close markup are escaped.
fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// The page's title: `title` when given, else the stem of the Program (the first document, when it is not a
/// package's), else `Bench`. Neither the page model nor a Program declares a title, so the file name is what
/// the author already chose.
fn page_title(docs: &[Doc], title: Option<&str>) -> String {
    let stem = docs
        .first()
        .filter(|d| d.package.is_none())
        .map(|d| d.name.rsplit_once('.').map_or(d.name, |(s, _)| s))
        .filter(|s| !s.is_empty());
    escape_html(title.or(stem).unwrap_or("Bench"))
}

/// The single-file page: opens from disk with no sibling files. `title` is the page's `<title>`;
/// `None` takes the Program's file stem.
pub fn build(wasm: &[u8], docs: &[Doc], title: Option<&str>) -> String {
    build_with_book(wasm, docs, &[], title)
}

/// [`build`] with a book: each of `book` is listed in `wb-docs` after the documents, with `"role":"book"` (its name is
/// its path, `book/<file>`). The page reads them as the workbench's book, not as Programs or package files.
pub fn build_with_book(wasm: &[u8], docs: &[Doc], book: &[Doc], title: Option<&str>) -> String {
    let data = format!(
        "<script type=\"application/octet-stream\" id=\"wb-wasm\" data-encoding=\"gzip\">{}</script>\n{}",
        wb_base::base64::encode(&gzip::gzip(wasm)),
        docs_script(docs, book)
    );
    let script = format!("<script type=\"module\">\n{}</script>", join_modules(&MODULES));
    INDEX
        .replace(
            "<title>Bench</title>",
            &format!("<title>{}</title>", page_title(docs, title)),
        )
        .replace("<!--wb:css-->", &format!("<style>\n{CSS}</style>"))
        .replace("<!--wb:data-->", &data)
        .replace("<!--wb:script-->", &script)
}

/// The `#wb-docs` element: the documents, then the book's files with `"role":"book"`, one JSON object per entry.
fn docs_script(docs: &[Doc], book: &[Doc]) -> String {
    let mut list: Vec<String> = docs
        .iter()
        .map(|d| match d.package {
            None => format!("{{\"name\":{},\"text\":{}}}", json_string(d.name), json_string(d.text)),
            Some(p) => format!(
                "{{\"name\":{},\"text\":{},\"package\":{}}}",
                json_string(d.name),
                json_string(d.text),
                json_string(p)
            ),
        })
        .collect();
    list.extend(book.iter().map(|d| {
        format!(
            "{{\"name\":{},\"text\":{},\"role\":\"book\"}}",
            json_string(d.name),
            json_string(d.text)
        )
    }));
    format!(
        "<script type=\"application/json\" id=\"wb-docs\">[{}]</script>",
        list.join(",")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn every_module_a_module_imports_is_bundled_before_it() {
        for (i, (name, src)) in MODULES.iter().enumerate() {
            for line in src.lines().filter(|l| l.starts_with("import ")) {
                let from = line.split("from \"./").nth(1).and_then(|r| r.split('"').next());
                let Some(from) = from else { continue };
                assert!(
                    MODULES[..i].iter().any(|(n, _)| *n == from),
                    "{name} imports ./{from}, which is not bundled before it: the page would not start"
                );
            }
        }
    }

    #[test]
    fn json_strings_survive_a_script_element() {
        let s = json_string("a</script>\u{2028}\"q\"\n\\");
        assert!(!s.contains("</script"));
        assert!(!s.contains('\n'));
        assert_eq!(s, "\"a\\u003c/script>\\u2028\\\"q\\\"\\n\\\\\"");
    }

    fn titled(docs: &[Doc], title: Option<&str>) -> String {
        let page = build(&[], docs, title);
        let start = page.find("<title>").expect("a title") + 7;
        page[start..start + page[start..].find("</title>").expect("closed")].to_string()
    }

    #[test]
    fn the_title_is_the_given_one_else_the_first_programs_stem_else_bench() {
        let a = Doc {
            name: "pendulum.bench",
            text: "",
            package: None,
        };
        assert_eq!(titled(&[a], None), "pendulum");
        assert_eq!(titled(&[a], Some("Swing")), "Swing");
        assert_eq!(titled(&[], None), "Bench");
        let pkg = Doc {
            package: Some("geo"),
            ..a
        };
        assert_eq!(titled(&[pkg], None), "Bench", "a package file does not title the page");
    }

    #[test]
    fn a_title_cannot_close_its_element() {
        assert_eq!(titled(&[], Some("a</title><b>&")), "a&lt;/title&gt;&lt;b&gt;&amp;");
    }

    #[test]
    fn the_built_page_holds_the_wasm_the_docs_and_every_module() {
        let page = build(
            &[1, 2, 3],
            &[Doc {
                name: "a.bench",
                text: "bench 1\n",
                package: None,
            }],
            None,
        );
        let tag = "id=\"wb-wasm\" data-encoding=\"gzip\">";
        let start = page.find(tag).expect("the core is inlined, gzipped") + tag.len();
        let inlined = &page[start..start + page[start..].find("</script>").expect("closed")];
        let member = wb_base::base64::decode(inlined).expect("base64");
        assert_eq!(
            member,
            gzip::gzip(&[1, 2, 3]),
            "the page holds the gzip of the core it was given"
        );
        assert_eq!(&member[..2], &[0x1f, 0x8b]);
        assert!(page.contains("{\"name\":\"a.bench\",\"text\":\"bench 1\\n\"}"));
        assert!(page.contains("<script type=\"module\">"));
        assert!(!page.contains("<!--wb:"), "every marker is filled");
        assert!(!page.lines().any(|l| l.starts_with("import ")));
        for (name, _) in MODULES {
            assert!(page.contains(&format!("// ---- {name}")));
        }
    }

    #[test]
    fn a_books_files_ride_wb_docs_after_the_documents_with_the_role_book() {
        let doc = Doc {
            name: "a.bench",
            text: "bench 1\n",
            package: None,
        };
        let page = |book: &[Doc]| build_with_book(&[1], &[doc], book, None);
        assert_eq!(page(&[]), build(&[1], &[doc], None), "no book, no change");
        let with = page(&[Doc {
            name: "book/quick-start.md",
            text: "# T\n\n</script>\n",
            package: None,
        }]);
        assert!(
            with.contains(
                "{\"name\":\"a.bench\",\"text\":\"bench 1\\n\"},{\"name\":\"book/quick-start.md\",\"text\":\"# T\\n\\n\\u003c/script>\\n\",\"role\":\"book\"}"
            ),
            "the book follows the Program and is escaped as any text is"
        );
    }
}
