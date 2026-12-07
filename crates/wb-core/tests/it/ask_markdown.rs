//! The Ask transcript shows the reply's markdown as elements: paragraphs, lists, tables, inline code and code blocks, made
//! only of elements the renderer picks and text nodes, so model text is never markup.

use wb_core::markdown::render;
use wb_ui::dom::DomNode;

fn html(text: &str) -> String {
    render(text).markup()
}

/// Every element tag in a tree.
fn tags(n: &DomNode, out: &mut Vec<String>) {
    if let Some(t) = n.tag() {
        out.push(t.to_owned());
    }
    for k in &n.kids {
        tags(k, out);
    }
}

#[test]
fn paragraphs_split_on_blank_lines_and_a_line_break_stays_in_its_paragraph() {
    assert_eq!(
        html("One\ntwo\n\nThree"),
        "<div class=\"wb-md\"><p>One two</p><p>Three</p></div>"
    );
}

#[test]
fn inline_code_bold_and_italic() {
    assert_eq!(
        html("a `b` and **c** and *d*"),
        "<div class=\"wb-md\"><p>a <code>b</code> and <strong>c</strong> and <em>d</em></p></div>"
    );
}

#[test]
fn an_unfinished_mark_stays_as_it_was_typed_so_a_streaming_reply_does_not_flicker_into_markup() {
    assert_eq!(
        html("half **bold and `code"),
        "<div class=\"wb-md\"><p>half **bold and `code</p></div>"
    );
}

#[test]
fn bulleted_and_numbered_lists() {
    assert_eq!(
        html("- one\n- two\n* three"),
        "<div class=\"wb-md\"><ul><li>one</li><li>two</li><li>three</li></ul></div>"
    );
    assert_eq!(
        html("Steps:\n1. first\n2. second"),
        "<div class=\"wb-md\"><p>Steps:</p><ol><li>first</li><li>second</li></ol></div>"
    );
}

#[test]
fn a_table_has_a_head_and_a_body() {
    let t = html("| Surface | Radius |\n|---|---:|\n| 1 | `61.5` |\n| 2 | -44 |");
    assert_eq!(
        t,
        "<div class=\"wb-md\"><table><thead><tr><th>Surface</th><th>Radius</th></tr></thead><tbody>\
<tr><td>1</td><td><code>61.5</code></td></tr><tr><td>2</td><td>-44</td></tr></tbody></table></div>"
    );
}

#[test]
fn a_fenced_block_keeps_its_lines_and_marks_inside_it_are_text() {
    assert_eq!(
        html("```bench\nlet a = **1**\n  b\n```\nafter"),
        "<div class=\"wb-md\"><pre><code>let a = **1**\n  b</code></pre><p>after</p></div>"
    );
    // an unfinished fence (the reply is still arriving) is a block too
    assert_eq!(
        html("```\nlet a"),
        "<div class=\"wb-md\"><pre><code>let a</code></pre></div>"
    );
}

#[test]
fn a_heading_is_a_small_heading() {
    assert_eq!(html("## Result"), "<div class=\"wb-md\"><h4>Result</h4></div>");
}

#[test]
fn model_text_that_looks_like_markup_is_inert_text() {
    let nasty = "<script>alert(1)</script> <img src=x onerror=alert(2)> [x](javascript:alert(3))\n\n\
- <b onclick=1>hi</b>\n\n| <i> | b |\n|--|--|\n| <script> | `<u>` |\n\n```\n<script>x</script>\n```";
    let tree = render(nasty);
    let mut all = Vec::new();
    tags(&tree, &mut all);
    for bad in ["script", "img", "b", "i", "u", "a"] {
        assert!(!all.iter().any(|t| t == bad), "an element <{bad}> was made: {all:?}");
    }
    let mut attrs = Vec::new();
    fn walk(n: &DomNode, out: &mut Vec<String>) {
        out.extend(n.attrs.keys().cloned());
        n.kids.iter().for_each(|k| walk(k, out));
    }
    walk(&tree, &mut attrs);
    assert!(
        attrs.iter().all(|a| a == "class"),
        "only the renderer's own class attributes: {attrs:?}"
    );
    assert!(
        tree.markup().contains("&lt;script&gt;alert(1)&lt;/script&gt;"),
        "{}",
        tree.markup()
    );
}

#[test]
fn an_empty_reply_is_an_empty_container() {
    assert_eq!(html(""), "<div class=\"wb-md\"></div>");
}
