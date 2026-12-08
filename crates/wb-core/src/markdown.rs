//! Markdown as elements, for the Ask transcript and for a book page: `wb_book::reader`'s blocks made into a tree of wb-ui
//! nodes. Safe by construction: the only elements are the ones named here, every piece of text enters as a text node, and
//! the only attributes are the ones this file sets, so raw HTML in a reply (a `<script>`, an `<img onerror>`) is shown as
//! the characters it is, while Markdown's own marks (`**`, `[text](target)`) are read into elements. No images.
//!
//! A link is made by its scheme and nothing else (`wb_book::link::classify`): `wb:` is a `button` carrying the target in
//! [`LINK_ATTR`] and an `ACTIVATE` listener, so a click is an event routed to the core and never an `href`; `https:` is an
//! anchor that opens a new tab; any other scheme (and a `wb:` link that does not parse) is shown as its text.
//! The transcript draws no links at all ([`Style::TRANSCRIPT`]); a book page draws them ([`Style::BOOK`]).

use crate::chrome::tree::Tree;
use bench_syntax::lexer::TokenKind;
use wb_abi::schema::event;
use wb_book::link::{Target, classify};
use wb_book::reader::{Anchors, Block, Fence, Inline, parse, plain};
use wb_ui::dom::DomNode;

/// The wrapper's class.
pub const CLASS: &str = "wb-md";
/// The attribute a live link's button carries its `wb:` target in.
pub const LINK_ATTR: &str = "data-wb-link";
/// The attribute a heading carries its anchor in (`wb:book?page=...&at=<anchor>`).
pub const ANCHOR_ATTR: &str = "data-wb-anchor";

/// How a document is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Style {
    /// `#` to `###` are `h1` to `h3`; otherwise every level is one small `h4`.
    pub heading_levels: bool,
    /// Links are drawn (by scheme); otherwise a link is its text.
    pub links: bool,
    /// A `bench` fence is highlighted; otherwise every fence is plain source.
    pub highlight: bool,
}

impl Style {
    /// The Ask transcript: one small heading, no links.
    pub const TRANSCRIPT: Style = Style {
        heading_levels: false,
        links: false,
        highlight: false,
    };
    /// A book page.
    pub const BOOK: Style = Style {
        heading_levels: true,
        links: true,
        highlight: true,
    };
}

/// `text` as a `div.wb-md` of block elements, as the Ask transcript draws it.
pub fn render(text: &str) -> DomNode {
    render_styled(text, Style::TRANSCRIPT)
}

/// `text` as a `div.wb-md`, drawn in `style`.
pub fn render_styled(text: &str, style: Style) -> DomNode {
    let mut t = Tree::new("div", &[("class", CLASS)]);
    fill(&mut t, 0, text, style);
    t.finish()
}

/// Adds `text`'s elements to `t` under a new `div.wb-md` in `parent`, as the Ask transcript draws them; its id.
pub fn render_into(t: &mut Tree, parent: usize, text: &str) -> usize {
    render_styled_into(t, parent, text, Style::TRANSCRIPT)
}

/// The same, drawn in `style`.
pub fn render_styled_into(t: &mut Tree, parent: usize, text: &str, style: Style) -> usize {
    let root = t.el(parent, "div", &[("class", CLASS)]);
    fill(t, root, text, style);
    root
}

fn fill(t: &mut Tree, root: usize, text: &str, style: Style) {
    blocks(t, root, &parse(text), style, &mut Anchors::default());
}

fn blocks(t: &mut Tree, root: usize, bs: &[Block], style: Style, anchors: &mut Anchors) {
    for b in bs {
        match b {
            Block::Heading { level, inlines, .. } => {
                let tag = if style.heading_levels && *level <= 3 {
                    ["h1", "h2", "h3"][*level as usize - 1]
                } else {
                    "h4"
                };
                let h = if style.heading_levels {
                    t.el(root, tag, &[(ANCHOR_ATTR, &anchors.next(&plain(inlines)))])
                } else {
                    t.el(root, tag, &[])
                };
                spans(t, h, inlines, style);
            }
            Block::Paragraph { inlines, .. } => {
                let p = t.el(root, "p", &[]);
                spans(t, p, inlines, style);
            }
            Block::List { numbered, items, .. } => {
                let list = t.el(root, if *numbered { "ol" } else { "ul" }, &[]);
                for item in items {
                    let li = t.el(list, "li", &[]);
                    spans(t, li, item, style);
                }
            }
            Block::Quote { blocks: inner } => {
                let q = t.el(root, "blockquote", &[]);
                blocks(t, q, inner, style, anchors);
            }
            Block::Table { head, rows, .. } => {
                let table = t.el(root, "table", &[]);
                let thead = t.el(table, "thead", &[]);
                let row = t.el(thead, "tr", &[]);
                for c in head {
                    let th = t.el(row, "th", &[]);
                    spans(t, th, c, style);
                }
                let tbody = t.el(table, "tbody", &[]);
                for r in rows {
                    let row = t.el(tbody, "tr", &[]);
                    for c in r {
                        let td = t.el(row, "td", &[]);
                        spans(t, td, c, style);
                    }
                }
            }
            Block::Fence(f) => fence(t, root, f, style),
        }
    }
}

/// A fenced block as `pre > code`. A `bench` fence is highlighted by the lexer's tokens, one `span.k-<kind>` each; every
/// other fence (`text`, the reserved `view` component fence, no word) is shown as the source it is.
fn fence(t: &mut Tree, root: usize, f: &Fence, style: Style) {
    let pre = t.el(root, "pre", &[]);
    let body = f.body.strip_suffix('\n').unwrap_or(&f.body);
    if f.lang != "bench" || !style.highlight {
        t.el_text(pre, "code", &[], body);
        return;
    }
    let code = t.el(pre, "code", &[]);
    let tokens = bench_syntax::parse(body).tokens;
    let mut at = 0;
    for tok in &tokens {
        let class = match tok.kind {
            TokenKind::Keyword => "k-kw",
            TokenKind::Int | TokenKind::Float => "k-num",
            TokenKind::Str => "k-str",
            TokenKind::Char => "k-chr",
            TokenKind::Comment => "k-com",
            TokenKind::DocComment => "k-doc",
            TokenKind::Ident | TokenKind::Punct => continue,
        };
        if tok.start < at
            || tok.end > body.len()
            || !body.is_char_boundary(tok.start)
            || !body.is_char_boundary(tok.end)
        {
            continue;
        }
        if tok.start > at {
            t.text(code, &body[at..tok.start]);
        }
        t.el_text(code, "span", &[("class", class)], &body[tok.start..tok.end]);
        at = tok.end;
    }
    if at < body.len() {
        t.text(code, &body[at..]);
    }
}

fn spans(t: &mut Tree, parent: usize, inlines: &[Inline], style: Style) {
    for i in inlines {
        match i {
            Inline::Text(s) => t.text(parent, s),
            Inline::Code(s) => {
                t.el_text(parent, "code", &[], s);
            }
            Inline::Strong(x) => {
                let el = t.el(parent, "strong", &[]);
                spans(t, el, x, style);
            }
            Inline::Em(x) => {
                let el = t.el(parent, "em", &[]);
                spans(t, el, x, style);
            }
            Inline::Link { text, target, .. } => link(t, parent, text, target, style),
        }
    }
}

fn link(t: &mut Tree, parent: usize, text: &[Inline], target: &str, style: Style) {
    if !style.links {
        return spans(t, parent, text, style);
    }
    match classify(target) {
        Target::Wb(Ok(_)) => {
            let b = t.el(
                parent,
                "button",
                &[("type", "button"), ("class", "wb-link"), (LINK_ATTR, target)],
            );
            t.node(b).listens = vec![event::ACTIVATE];
            spans(t, b, text, style);
        }
        Target::Wb(Err(why)) => {
            let s = t.el(parent, "span", &[("class", "wb-link-dead"), ("title", &why)]);
            spans(t, s, text, style);
        }
        Target::Https(url) => {
            let a = t.el(
                parent,
                "a",
                &[
                    ("class", "wb-ext"),
                    ("href", &url),
                    ("target", "_blank"),
                    ("rel", "noopener noreferrer"),
                ],
            );
            spans(t, a, text, style);
        }
        Target::Text => spans(t, parent, text, style),
    }
}
