//! The CDN loader: the page's runtime as a versioned npm package, and the small page that loads it.

use crate::{BASE64, CSS, Doc, INDEX, MODULES, escape_html, join_modules, json_string, notices_element, page_title};

const LICENSE: &str = "MIT";

/// The npm package that carries the page's runtime.
pub const PACKAGE_NAME: &str = "@bensyverson/wb";

/// The package's version: the release's (the workspace version, the one `wb --version` reports).
pub const PACKAGE_VERSION: &str = env!("CARGO_PKG_VERSION");

/// The file that carries the page's JavaScript, as a module script.
pub const PAGE_FILE: &str = "page.js";

/// The file that carries the core: a classic script assigning its base64 to [`CORE_GLOBAL`].
pub const CORE_FILE: &str = "core.js";

/// The global `core.js` assigns and `web/boot.js` reads.
pub const CORE_GLOBAL: &str = "wbCoreBase64";

/// Where jsDelivr serves an npm package from: the one CDN path a published Claude.ai artifact's `script-src` allows
/// (`project/2026-12-08-claude-ai-probe-findings.md`).
const CDN: &str = "https://cdn.jsdelivr.net/npm";

/// A file of the npm package.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackageFile {
    pub name: &'static str,
    pub text: String,
}

/// The package's files: `package.json`, [`PAGE_FILE`] and [`CORE_FILE`].
pub fn package(wasm: &[u8]) -> Vec<PackageFile> {
    let manifest = format!(
        "{{\n  \"name\": \"{PACKAGE_NAME}\",\n  \"version\": \"{PACKAGE_VERSION}\",\n  \"description\": \"The Workbench page runtime: the page's JavaScript and the Bench core, for the loader page `wb bundle --loader` writes.\",\n  \"license\": \"{LICENSE}\",\n  \"repository\": \"github:bensyverson/wb\",\n  \"files\": [\"{PAGE_FILE}\", \"{CORE_FILE}\"]\n}}\n"
    );
    vec![
        PackageFile {
            name: "package.json",
            text: manifest,
        },
        PackageFile {
            name: PAGE_FILE,
            text: page_script(),
        },
        PackageFile {
            name: CORE_FILE,
            text: format!("globalThis.{CORE_GLOBAL} = \"{}\";\n", wb_base::base64::encode(wasm)),
        },
    ]
}

/// The page's JavaScript for a loader page. The single-file page's HTML holds the stylesheet and the held-element
/// filter around its script; a loader page holds neither, so the script adds them first.
fn page_script() -> String {
    let svg_start = INDEX.find("<svg ").expect("index.html holds the held-element filter");
    let svg_end = INDEX.find("</svg>").expect("closed") + "</svg>".len();
    format!(
        "// ---- loader prelude\n{{\n  const style = document.createElement(\"style\");\n  style.textContent = {};\n  document.head.appendChild(style);\n  document.body.insertAdjacentHTML(\"afterbegin\", {});\n}}\n{}",
        json_string(CSS),
        json_string(&INDEX[svg_start..svg_end]),
        join_modules(&MODULES)
    )
}

/// What the writer refuses to put in a page: a closing tag (it would end the element
/// and truncate the file) or a comment opener (after which a `<script` changes how the parser finds the end).
/// `wb bundle --loader` refuses a file with any rather than alter it, so the text in the page is always the file's own
/// bytes. A character the HTML parser rewrites (CR and CRLF become LF, NUL becomes U+FFFD) is no hazard here: such a
/// file rides in an octet-stream element as base64, which the parser leaves alone.
fn script_hazard(text: &str) -> Option<&'static str> {
    let lower = text.to_ascii_lowercase();
    if lower.contains("</script") {
        Some("</script")
    } else if lower.contains("<!--") {
        Some("<!--")
    } else {
        None
    }
}

/// Whether a document's bytes ride the page as base64 rather than plain text: not UTF-8 at all (a picture, a ROM),
/// or text holding a character the HTML parser rewrites in a script's text (a CR, a NUL), which plain text would not
/// carry as the file's own bytes.
fn rides_base64(d: &Doc) -> bool {
    match d.text() {
        None => true,
        Some(text) => text.contains('\r') || text.contains('\0'),
    }
}

/// The loader page: the pinned script tags and each document in its own element, keyed by path
/// (`data-wb-doc`: the name, `packages/<label>/<path>` for a package's file, `book/<file>` for a book page). A file of
/// UTF-8 text is plain text, so nothing is escaped by hand; any other — a file that is not UTF-8 (a picture, a ROM) or
/// a text file holding a CR or a NUL, which the HTML parser would rewrite — is base64 in an
/// `application/octet-stream` element that says `data-wb-encoding="base64"`. Short on purpose: an agent writes it whole.
/// An error names a text file whose text holds `</script` or `<!--`.
pub fn page(docs: &[Doc], book: &[Doc], title: Option<&str>) -> Result<String, String> {
    page_skipping(docs, book, title, &[])
}

/// [`page`] whose notices name each of `skipped`, as [`crate::build_skipping`]'s do.
pub fn page_skipping(
    docs: &[Doc],
    book: &[Doc],
    title: Option<&str>,
    skipped: &[(String, String)],
) -> Result<String, String> {
    let base = format!("{CDN}/{PACKAGE_NAME}@{PACKAGE_VERSION}");
    let mut elements = String::new();
    for d in docs.iter().chain(book) {
        let path = match d.package {
            Some(label) => format!("packages/{label}/{}", d.name),
            None => d.name.to_owned(),
        };
        let attr = escape_html(&path).replace('"', "&quot;");
        if let Some(hazard) = d.text().and_then(script_hazard) {
            return Err(format!(
                "`{path}` holds `{hazard}`, which a plain-text loader page cannot carry (the page would hold other text than the file). Remove it from the file, or write the single-file page (`wb bundle` without --loader), which escapes it.\n"
            ));
        }
        if rides_base64(d) {
            elements.push_str(&format!(
                "<script type=\"application/octet-stream\" data-wb-doc=\"{attr}\" data-wb-encoding=\"{BASE64}\">\n{}\n</script>\n",
                wb_base::base64::encode(d.bytes)
            ));
        } else {
            // safe: plain UTF-8 text with no character the HTML parser rewrites
            let text = d.text().expect("not base64, so text");
            elements.push_str(&format!(
                "<script type=\"text/plain\" data-wb-doc=\"{attr}\">\n{text}</script>\n"
            ));
        }
    }
    Ok(format!(
        "<!doctype html>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>{}</title>\n<div id=\"wb-root\"></div>\n{}{elements}<script src=\"{base}/{CORE_FILE}\"></script>\n<script type=\"module\" src=\"{base}/{PAGE_FILE}\"></script>\n",
        page_title(docs, title),
        notices_element(docs, skipped)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(name: &'static str, text: &'static str) -> Doc<'static> {
        Doc::of_text(name, text, None)
    }

    fn file<'a>(files: &'a [PackageFile], name: &str) -> &'a str {
        &files.iter().find(|f| f.name == name).expect("a package file").text
    }

    #[test]
    fn the_package_is_named_and_versioned_as_the_release() {
        let files = package(&[0, 97, 115, 109]);
        let json = file(&files, "package.json");
        assert!(json.contains(&format!("\"name\": \"{PACKAGE_NAME}\"")), "{json}");
        assert!(json.contains(&format!("\"version\": \"{PACKAGE_VERSION}\"")), "{json}");
        assert_eq!(PACKAGE_VERSION, env!("CARGO_PKG_VERSION"));
        assert!(json.contains("\"license\": \"MIT\""));
        assert!(
            json.contains("\"page.js\"") && json.contains("\"core.js\""),
            "files lists both: {json}"
        );
    }

    #[test]
    fn core_js_carries_the_core_bytes_as_base64_in_one_assignment() {
        let wasm: Vec<u8> = (0..=255u8).chain(0..=255).collect();
        let files = package(&wasm);
        let js = file(&files, CORE_FILE);
        let b64 = js
            .strip_prefix(&format!("globalThis.{CORE_GLOBAL} = \""))
            .and_then(|r| r.strip_suffix("\";\n"))
            .expect("one assignment");
        assert_eq!(wb_base::base64::decode(b64).expect("base64"), wasm);
    }

    #[test]
    fn page_js_is_the_page_modules_after_a_prelude_that_adds_the_style() {
        let files = package(&[]);
        let js = file(&files, PAGE_FILE);
        assert!(!js.lines().any(|l| l.starts_with("import ")));
        for (name, _) in MODULES {
            assert!(js.contains(&format!("// ---- {name}")));
        }
        assert!(
            js.contains("createElement(\"style\")"),
            "the stylesheet comes with the script"
        );
        assert!(js.contains("wb-held"), "so does the held-element filter");
        assert!(!js.contains("<!--wb:"));
    }

    fn pkg(name: &'static str, text: &'static str, package: &'static str) -> Doc<'static> {
        Doc::of_text(name, text, Some(package))
    }

    #[test]
    fn the_loader_names_the_pinned_version_and_holds_each_document_as_plain_text() {
        let html = page(
            &[
                doc("a.bench", "bench 1\nlet q = \"x\" // \\n\n"),
                pkg("lib.bench", "bench 1\n", "geo"),
            ],
            &[doc("book/q.md", "# Q <b>\n")],
            None,
        )
        .expect("a page");
        let base = format!("https://cdn.jsdelivr.net/npm/{PACKAGE_NAME}@{PACKAGE_VERSION}");
        assert!(
            html.contains(&format!("<script src=\"{base}/core.js\"></script>")),
            "{html}"
        );
        assert!(
            html.contains(&format!("<script type=\"module\" src=\"{base}/page.js\"></script>")),
            "{html}"
        );
        assert!(!html.contains("wb-docs"), "no JSON to escape by hand");
        assert!(
            html.contains(
                "<script type=\"text/plain\" data-wb-doc=\"a.bench\">\nbench 1\nlet q = \"x\" // \\n\n</script>"
            ),
            "the text is verbatim: {html}"
        );
        assert!(html.contains("data-wb-doc=\"packages/geo/lib.bench\">\nbench 1\n</script>"));
        assert!(html.contains("data-wb-doc=\"book/q.md\">\n# Q <b>\n</script>"));
        assert!(html.contains("<div id=\"wb-root\"></div>"));
        assert!(html.contains("<title>a</title>"), "titled as the single-file page is");
        assert!(!html.contains("@latest"), "never an unpinned version");
        assert_eq!(html.matches("@bensyverson/wb@").count(), 2);
        let small = page(&[doc("a.bench", "bench 1\n")], &[], None).expect("a page");
        assert!(small.len() < 700, "short enough to write whole: {}", small.len());
    }

    #[test]
    fn the_core_script_comes_first() {
        let html = page(&[doc("a.bench", "x")], &[], Some("T")).expect("a page");
        assert!(html.find("core.js").unwrap() < html.find("page.js").unwrap());
        assert!(html.contains("<title>T</title>"));
    }

    #[test]
    fn a_file_that_would_close_its_element_is_refused_by_name_never_truncated() {
        for bad in ["a </script> b", "a </SCRIPT\n", "<!-- <script>"] {
            let e = page(&[doc("a.bench", "ok")], &[doc("book/x.md", bad)], None).expect_err(bad);
            assert!(e.contains("book/x.md"), "names the file: {e}");
            assert!(e.contains("single-file"), "says the way out: {e}");
        }
        assert!(
            page(&[doc("a.bench", "a < b && c > d")], &[], None).is_ok(),
            "ordinary angle brackets are fine"
        );
    }

    #[test]
    fn a_text_file_the_html_parser_would_rewrite_rides_as_base64_and_an_ordinary_text_stays_text() {
        // The HTML parser turns CR and CRLF into LF and NUL into U+FFFD in a script's text, so such a file rides in an
        // octet-stream element as base64: the page then holds the file's own bytes, never a rewrite.
        for awkward in ["a\r\nb\r\n", "a\rb", "a\0b"] {
            let html = page(&[doc("a.bench", "ok")], &[doc("book/x.md", awkward)], None)
                .unwrap_or_else(|e| panic!("{awkward:?} is written, not refused: {e}"));
            let b64 = wb_base::base64::encode(awkward.as_bytes());
            assert!(
                html.contains(&format!(
                    "<script type=\"application/octet-stream\" data-wb-doc=\"book/x.md\" data-wb-encoding=\"base64\">\n{b64}\n</script>"
                )),
                "the file rides as base64: {html}"
            );
            assert!(!html.contains(awkward), "the raw {awkward:?} is not in the page");
        }
        // A Program holding a CR rides the same way: its bytes reach the page whole.
        let crlf = page(&[doc("a.bench", "bench 1\r\n")], &[], None).expect("a CRLF Program is written");
        assert!(
            crlf.contains(&format!(
                "<script type=\"application/octet-stream\" data-wb-doc=\"a.bench\" data-wb-encoding=\"base64\">\n{}\n</script>",
                wb_base::base64::encode(b"bench 1\r\n")
            )),
            "{crlf}"
        );
        for ok in ["", "\n", "\n\n", "\u{feff}caf\u{e9} \u{1f600}\n", "a\tb\u{85}c\u{2028}"] {
            let html = page(&[doc("a.bench", ok)], &[], None).expect(ok);
            assert!(
                html.contains("data-wb-doc=\"a.bench\">"),
                "{ok:?} stays plain text: {html}"
            );
        }
    }

    #[test]
    fn a_file_that_is_not_text_is_base64_in_an_octet_stream_element_and_text_stays_text() {
        let png = [0x89u8, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0xFF, 0xC3];
        let picture = Doc {
            name: "cat.png",
            bytes: &png,
            package: Some("pic"),
        };
        let html = page(&[doc("a.bench", "bench 1\n"), picture], &[], None).expect("a page");
        assert!(
            html.contains(&format!(
                "<script type=\"application/octet-stream\" data-wb-doc=\"packages/pic/cat.png\" data-wb-encoding=\"base64\">\n{}\n</script>",
                wb_base::base64::encode(&png)
            )),
            "{html}"
        );
        assert!(
            html.contains("<script type=\"text/plain\" data-wb-doc=\"a.bench\">\nbench 1\n</script>"),
            "{html}"
        );
        assert_eq!(
            html.matches("data-wb-encoding").count(),
            1,
            "only the picture names an encoding"
        );
    }
}
