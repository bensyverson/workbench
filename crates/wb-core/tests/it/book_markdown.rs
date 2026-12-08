//! A book page's markdown: headings h1 to h3, block quotes, highlighted `bench` fences, and links made by their scheme and
//! nothing else (a `wb:` link a button routed to the core, `https:` an anchor to a new tab, anything else text).

use wb_abi::schema::event;
use wb_core::markdown::{ANCHOR_ATTR, LINK_ATTR, Style, render, render_styled};
use wb_ui::dom::DomNode;

fn book(text: &str) -> DomNode {
    render_styled(text, Style::BOOK)
}

fn find<'a>(n: &'a DomNode, tag: &str, out: &mut Vec<&'a DomNode>) {
    if n.tag() == Some(tag) {
        out.push(n);
    }
    n.kids.iter().for_each(|k| find(k, tag, out));
}

fn all<'a>(n: &'a DomNode, tag: &str) -> Vec<&'a DomNode> {
    let mut v = Vec::new();
    find(n, tag, &mut v);
    v
}

#[test]
fn repeated_heading_texts_get_a_numbered_anchor_as_the_check_counts_them() {
    let t = book("# T\n## Try it\n> ## Try it\n## Try it");
    let anchors: Vec<_> = ["h1", "h2"]
        .iter()
        .flat_map(|tag| all(&t, tag))
        .filter_map(|h| h.attrs.get(ANCHOR_ATTR).cloned())
        .collect();
    assert_eq!(anchors, ["t", "try-it", "try-it-1", "try-it-2"]);
}

#[test]
fn headings_one_to_three_are_their_own_levels_with_an_anchor_and_deeper_ones_are_small() {
    let t = book("# One two\n## Two\n### Three\n#### Four");
    assert_eq!(
        t.markup(),
        format!(
            "<div class=\"wb-md\"><h1 {ANCHOR_ATTR}=\"one-two\">One two</h1><h2 {ANCHOR_ATTR}=\"two\">Two</h2><h3 {ANCHOR_ATTR}=\"three\">Three</h3><h4 {ANCHOR_ATTR}=\"four\">Four</h4></div>"
        )
    );
    assert_eq!(
        render("# One").markup(),
        "<div class=\"wb-md\"><h4>One</h4></div>",
        "the transcript keeps one small heading"
    );
}

#[test]
fn a_block_quote_holds_blocks() {
    assert_eq!(
        book("> a **quote**\n> goes on").markup(),
        "<div class=\"wb-md\"><blockquote><p>a <strong>quote</strong> goes on</p></blockquote></div>"
    );
}

#[test]
fn a_wb_link_is_a_button_routed_to_the_core_and_never_an_href() {
    let t = book("[stop down](wb:set?param=fnumber&value=8)");
    let b = all(&t, "button");
    assert_eq!(b.len(), 1);
    assert_eq!(
        b[0].attrs.get(LINK_ATTR).map(String::as_str),
        Some("wb:set?param=fnumber&value=8")
    );
    assert_eq!(b[0].listens, vec![event::ACTIVATE]);
    assert!(all(&t, "a").is_empty());
    assert!(!t.markup().contains("href"), "{}", t.markup());
}

#[test]
fn a_wb_link_that_does_not_parse_is_dead_text_with_its_reason() {
    let t = book("[x](wb:frobnicate)");
    assert!(all(&t, "button").is_empty());
    let s = all(&t, "span");
    assert_eq!(s.len(), 1);
    assert!(s[0].attrs.get("title").is_some_and(|w| w.contains("unknown verb")));
}

#[test]
fn an_https_link_is_an_anchor_that_opens_a_new_tab() {
    let t = book("[docs](https://example.org/a?b=c)");
    let a = all(&t, "a");
    assert_eq!(a.len(), 1);
    assert_eq!(
        a[0].attrs.get("href").map(String::as_str),
        Some("https://example.org/a?b=c")
    );
    assert_eq!(a[0].attrs.get("target").map(String::as_str), Some("_blank"));
    assert!(a[0].attrs.get("rel").is_some_and(|r| r.contains("noopener")));
}

#[test]
fn every_other_scheme_is_its_text() {
    for bad in [
        "http://example.org",
        "javascript:alert(1)",
        "JAVASCRIPT:alert(1)",
        " javascript:alert(1)",
        "data:text/html,x",
        "file:///etc/passwd",
        "mailto:a@b.c",
        "//example.org",
        "page.md",
    ] {
        let t = book(&format!("[the words]({bad})"));
        assert_eq!(t.markup(), "<div class=\"wb-md\"><p>the words</p></div>", "{bad}");
    }
}

#[test]
fn no_raw_html_and_no_image_element_is_ever_made() {
    let t = book("<script>x</script> <img src=x onerror=y> ![alt](https://a/b.png) <a href=\"https://x\">z</a>");
    for tag in ["script", "img", "a"] {
        let n = all(&t, tag).len();
        assert_eq!(
            n,
            usize::from(tag == "a"),
            "{tag}: only the markdown link of the image's text, as an anchor"
        );
    }
    assert!(t.markup().contains("&lt;script&gt;x&lt;/script&gt;"), "{}", t.markup());
}

#[test]
fn the_transcript_draws_no_link_even_a_wb_one() {
    let t = render("[x](wb:pause) [y](https://example.org)");
    assert_eq!(t.markup(), "<div class=\"wb-md\"><p>x y</p></div>");
}

#[test]
fn a_bench_fence_is_highlighted_and_any_other_fence_is_source() {
    let t = book("```bench\nbench 1\nlet x = 1.5 // note\n```\n\n```text\nlet x = 1\n```\n\n```view name=spots\n```");
    let spans: Vec<String> = all(&t, "span")
        .iter()
        .filter_map(|s| s.attrs.get("class").cloned())
        .collect();
    assert!(spans.contains(&"k-kw".to_owned()), "{spans:?}");
    assert!(spans.contains(&"k-num".to_owned()), "{spans:?}");
    assert!(spans.contains(&"k-com".to_owned()), "{spans:?}");
    let pres = all(&t, "pre");
    assert_eq!(pres.len(), 3);
    assert_eq!(all(pres[1], "span").len(), 0, "a text fence is not highlighted");
    assert_eq!(
        all(pres[2], "span").len(),
        0,
        "the reserved view fence is shown as source"
    );
    // the highlighted source reads back as the source it was
    assert_eq!(flat(pres[0]), "bench 1\nlet x = 1.5 // note");
}

fn flat(n: &DomNode) -> String {
    match &n.kind {
        wb_ui::dom::Kind::Text(s) => s.clone(),
        _ => n.kids.iter().map(flat).collect(),
    }
}

#[test]
fn a_rule_of_stars_above_an_emphasis_line_stays_as_typed_in_the_transcript() {
    assert_eq!(
        render("***\n*em*").markup(),
        "<div class=\"wb-md\"><p>*** <em>em</em></p></div>"
    );
}
