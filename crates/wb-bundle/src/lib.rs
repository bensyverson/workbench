#![doc = include_str!("../README.md")]

use wb_package::{Files, Notices};

/// A document the page opens: a name and the file's bytes. A file whose bytes are UTF-8 is written as text in the page
/// file (readable and editable there); any other (a picture, a ROM) as base64.
#[derive(Clone, Copy, Debug)]
pub struct Doc<'a> {
    pub name: &'a str,
    pub bytes: &'a [u8],
    /// The package the file is of (its path is then `name`, inside the package); `None` for the Program.
    pub package: Option<&'a str>,
}

impl<'a> Doc<'a> {
    /// A document of text.
    pub fn of_text(name: &'a str, text: &'a str, package: Option<&'a str>) -> Doc<'a> {
        Doc {
            name,
            bytes: text.as_bytes(),
            package,
        }
    }

    /// The file as text, when its bytes are UTF-8; `None` for a file the page file holds as base64.
    pub fn text(&self) -> Option<&'a str> {
        std::str::from_utf8(self.bytes).ok()
    }
}

/// The name of the base64 encoding in a page file (`data-wb-encoding`, and `"encoding"` in `#wb-docs`): the one a
/// document may name besides plain text.
pub const BASE64: &str = "base64";

/// The size a published artifact may hold: a page over it is written but cannot be published (`wb bundle` warns, K027).
pub const ARTIFACT_CAP: usize = 16 * 1024 * 1024;

mod artifact;
mod gzip;
pub mod loader;

pub use artifact::{Capability, PAGE_SET, capabilities, declaration, declaration_with_tools};

const INDEX: &str = include_str!("../../../web/index.html");
const CSS: &str = include_str!("../../../web/host.css");

/// The thin layer's modules in dependency order: each may import only from the ones before it.
const MODULES: [(&str, &str); 28] = [
    ("abi.js", include_str!("../../../web/abi.js")),
    ("measure.js", include_str!("../../../web/measure.js")),
    ("dom.js", include_str!("../../../web/dom.js")),
    ("files.js", include_str!("../../../web/files.js")),
    ("devices.js", include_str!("../../../web/devices.js")),
    ("device-feed.js", include_str!("../../../web/device-feed.js")),
    ("lock-overlay.js", include_str!("../../../web/lock-overlay.js")),
    ("cap.js", include_str!("../../../web/cap.js")),
    ("gpu-accum.js", include_str!("../../../web/gpu-accum.js")),
    ("gpu.js", include_str!("../../../web/gpu.js")),
    ("audio.js", include_str!("../../../web/audio.js")),
    ("text-input.js", include_str!("../../../web/text-input.js")),
    ("compiled.js", include_str!("../../../web/compiled.js")),
    ("keep.js", include_str!("../../../web/keep.js")),
    ("pictures.js", include_str!("../../../web/pictures.js")),
    ("relay.js", include_str!("../../../web/relay.js")),
    ("runner.js", include_str!("../../../web/runner.js")),
    ("host.js", include_str!("../../../web/host.js")),
    ("coalesce.js", include_str!("../../../web/coalesce.js")),
    ("frame-pace.js", include_str!("../../../web/frame-pace.js")),
    ("agent.js", include_str!("../../../web/agent.js")),
    ("claude-use.js", include_str!("../../../web/claude-use.js")),
    ("model.js", include_str!("../../../web/model.js")),
    ("tools.js", include_str!("../../../web/tools.js")),
    ("secrets.js", include_str!("../../../web/secrets.js")),
    ("fetch.js", include_str!("../../../web/fetch.js")),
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

/// The notices report's data for the packages among `docs` (the kit's own are never documents of a page). `skipped`
/// are the links the files were read past, as (package, path).
pub fn notices_of_docs(docs: &[Doc], skipped: &[(String, String)]) -> Notices {
    let mut packages: Vec<(String, Files)> = Vec::new();
    for d in docs {
        let Some(label) = d.package else { continue };
        let at = packages.iter().position(|(l, _)| l == label).unwrap_or_else(|| {
            packages.push((label.to_owned(), Files::new()));
            packages.len() - 1
        });
        packages[at].1.insert(d.name.to_owned(), d.bytes.to_vec());
    }
    let mut notices = wb_package::notices_of(&packages);
    for (label, path) in skipped {
        notices.skipped_link(label, path);
    }
    notices
}

/// The notices as a page holds them: the report as inert, escaped text, so nothing a package holds can close the
/// element. Empty when no package has a license, a license file or an origin.
fn notices_element(docs: &[Doc], skipped: &[(String, String)]) -> String {
    let notices = notices_of_docs(docs, skipped);
    if !notices.belongs_in_a_page() {
        return String::new();
    }
    format!(
        "<template id=\"wb-notices\"><pre>{}</pre></template>\n",
        escape_html(&wb_package::format_notices(&notices))
    )
}

/// The single-file page: opens from disk with no sibling files. `title` is the page's `<title>`;
/// `None` takes the Program's file stem.
pub fn build(wasm: &[u8], docs: &[Doc], title: Option<&str>) -> String {
    build_with_book(wasm, docs, &[], title)
}

/// [`build`] with a book: each of `book` is listed in `wb-docs` after the documents, with `"role":"book"` (its name is
/// its path, `book/<file>`). The page reads them as the workbench's book, not as Programs or package files.
pub fn build_with_book(wasm: &[u8], docs: &[Doc], book: &[Doc], title: Option<&str>) -> String {
    build_skipping(wasm, docs, book, title, &[])
}

/// [`build_with_book`] for files read from folders with links in them: the notices name each of `skipped`.
pub fn build_skipping(
    wasm: &[u8],
    docs: &[Doc],
    book: &[Doc],
    title: Option<&str>,
    skipped: &[(String, String)],
) -> String {
    let data = format!(
        "{}<script type=\"application/octet-stream\" id=\"wb-wasm\" data-encoding=\"gzip\">{}</script>\n{}",
        notices_element(docs, skipped),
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
            None => format!("{{\"name\":{},{}}}", json_string(d.name), content_fields(d)),
            Some(p) => format!(
                "{{\"name\":{},{},\"package\":{}}}",
                json_string(d.name),
                content_fields(d),
                json_string(p)
            ),
        })
        .collect();
    list.extend(book.iter().map(|d| {
        format!(
            "{{\"name\":{},{},\"role\":\"book\"}}",
            json_string(d.name),
            content_fields(d)
        )
    }));
    format!(
        "<script type=\"application/json\" id=\"wb-docs\">[{}]</script>",
        list.join(",")
    )
}

/// A document's content as `#wb-docs` holds it: `"text"` for UTF-8, else `"encoding":"base64"` and `"data"`.
fn content_fields(d: &Doc) -> String {
    match d.text() {
        Some(text) => format!("\"text\":{}", json_string(text)),
        None => format!(
            "\"encoding\":\"{BASE64}\",\"data\":\"{}\"",
            wb_base::base64::encode(d.bytes)
        ),
    }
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
        let a = Doc::of_text("pendulum.bench", "", None);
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
        let page = build(&[1, 2, 3], &[Doc::of_text("a.bench", "bench 1\n", None)], None);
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
        let doc = Doc::of_text("a.bench", "bench 1\n", None);
        let page = |book: &[Doc]| build_with_book(&[1], &[doc], book, None);
        assert_eq!(page(&[]), build(&[1], &[doc], None), "no book, no change");
        let with = page(&[Doc::of_text("book/quick-start.md", "# T\n\n</script>\n", None)]);
        assert!(
            with.contains(
                "{\"name\":\"a.bench\",\"text\":\"bench 1\\n\"},{\"name\":\"book/quick-start.md\",\"text\":\"# T\\n\\n\\u003c/script>\\n\",\"role\":\"book\"}"
            ),
            "the book follows the Program and is escaped as any text is"
        );
    }

    #[test]
    fn a_file_that_is_not_utf8_rides_wb_docs_as_base64_and_a_text_file_stays_text() {
        let png = [0x89u8, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0xFF, 0xC3];
        let picture = Doc {
            name: "cat.png",
            bytes: &png,
            package: Some("pic"),
        };
        let page = build(&[1], &[Doc::of_text("a.bench", "bench 1\n", None), picture], None);
        assert!(
            page.contains(&format!(
                "{{\"name\":\"cat.png\",\"encoding\":\"base64\",\"data\":\"{}\",\"package\":\"pic\"}}",
                wb_base::base64::encode(&png)
            )),
            "the picture is base64 in its own entry"
        );
        assert!(
            page.contains("{\"name\":\"a.bench\",\"text\":\"bench 1\\n\"}"),
            "a Bench file is still plain text"
        );
        let docs = &page[page.find("id=\"wb-docs\"").expect("the docs")..];
        let docs = &docs[..docs.find("</script>").expect("closed")];
        assert!(
            !docs.contains("\\ufffd") && !docs.contains('\u{FFFD}'),
            "no byte is guessed into text"
        );
    }

    fn licensed(text: &'static str) -> [Doc<'static>; 4] {
        let of = |name, text| Doc::of_text(name, text, Some("geo"));
        let manifest =
            "{\"name\":\"geo\",\"version\":\"1.0.0\",\"license\":\"MIT\",\"modules\":[\"geo.bench\"],\"files\":{}}";
        [
            Doc::of_text("a.bench", "bench 1\n", None),
            of("wb-package.json", manifest),
            of("geo.bench", "bench 1\n"),
            of("LICENSE", text),
        ]
    }

    /// The text of the page's notices element, as the parser would give it: up to the first closing tag.
    fn notices(page: &str) -> &str {
        let start = page
            .find("<template id=\"wb-notices\"><pre>")
            .expect("a notices element")
            + 31;
        let rest = &page[start..];
        &rest[..rest.to_ascii_lowercase().find("</").expect("closed")]
    }

    #[test]
    fn a_page_carries_the_notices_of_a_licensed_package_and_its_text_cannot_close_the_element() {
        let text = "Copyright A & B\n</template></TEMPLATE></pre></Script></script> --> <!-- <script>\nlast line\n";
        let docs = licensed(text);
        for page in [
            build(&[1], &docs, None),
            loader::page(
                &[
                    docs[0],
                    docs[1],
                    docs[2],
                    Doc::of_text("LICENSE", "MIT terms\n", Some("geo")),
                ],
                &[],
                None,
            )
            .expect("a page"),
        ] {
            assert_eq!(page.matches("id=\"wb-notices\"").count(), 1);
            let n = notices(&page);
            assert!(n.starts_with("Notices: 1 package\n"), "{n}");
            assert!(n.contains("geo 1.0.0\n  license: MIT"), "{n}");
            assert!(!n.contains('<') && !n.contains('>'), "{n}");
        }
        let page = build(&[1], &docs, None);
        let n = notices(&page);
        assert!(n.contains("Copyright A &amp; B"), "{n}");
        assert!(
            n.contains("&lt;/template&gt;&lt;/TEMPLATE&gt;") && n.contains("--&gt; &lt;!--"),
            "{n}"
        );
        assert!(n.contains("    last line\n"), "the whole text is inside: {n}");
    }

    #[test]
    fn a_page_of_packages_with_no_license_and_no_origin_carries_no_notices() {
        let plain = Doc::of_text(
            "wb-package.json",
            "{\"name\":\"geo\",\"version\":\"1.0.0\",\"modules\":[\"geo.bench\"],\"files\":{}}",
            Some("geo"),
        );
        let program = Doc::of_text("a.bench", "bench 1\n", None);
        for docs in [vec![program], vec![program, plain]] {
            assert!(!build(&[1], &docs, None).contains("<template id=\"wb-notices\""));
            assert!(!loader::page(&docs, &[], None).expect("a page").contains("wb-notices"));
        }
    }

    #[test]
    fn a_package_whose_manifest_cannot_be_read_is_named_in_the_pages_notices() {
        let docs = [
            Doc::of_text("a.bench", "bench 1\n", None),
            Doc::of_text("wb-package.json", "{", Some("geo")),
        ];
        assert!(notices(&build(&[1], &docs, None)).contains("geo: its manifest cannot be read"));
    }
}
