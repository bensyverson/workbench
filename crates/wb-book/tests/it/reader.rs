use wb_book::reader::{Block, Inline, parse};

fn text_of(inlines: &[Inline]) -> String {
    inlines
        .iter()
        .map(|i| match i {
            Inline::Text(t) | Inline::Code(t) => t.clone(),
            Inline::Strong(x) | Inline::Em(x) => text_of(x),
            Inline::Link { text, .. } => text_of(text),
        })
        .collect()
}

fn targets(inlines: &[Inline]) -> Vec<&str> {
    inlines
        .iter()
        .filter_map(|i| match i {
            Inline::Link { target, .. } => Some(target.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn headings_keep_their_level() {
    let b = parse("# One\n## Two\n### Three\n#### Four\n");
    let levels: Vec<u8> = b
        .iter()
        .map(|b| match b {
            Block::Heading { level, .. } => *level,
            _ => 0,
        })
        .collect();
    assert_eq!(levels, [1, 2, 3, 4]);
}

#[test]
fn a_link_is_text_and_a_target_and_a_link_in_code_is_not_a_link() {
    let b = parse("See [the **spots**](wb:show?pane=spots) and `[x](wb:pause)` here.");
    let Block::Paragraph { inlines, line } = &b[0] else {
        panic!("{b:?}")
    };
    assert_eq!(*line, 1);
    assert_eq!(targets(inlines), ["wb:show?pane=spots"]);
    assert_eq!(text_of(inlines), "See the spots and [x](wb:pause) here.");
}

#[test]
fn a_target_runs_to_its_balanced_parenthesis_and_an_unbalanced_one_is_text() {
    let b = parse("[a](wb:set?path=x.f(1)) [b](wb:pause");
    let Block::Paragraph { inlines, .. } = &b[0] else {
        panic!()
    };
    assert_eq!(targets(inlines), ["wb:set?path=x.f(1)"]);
    assert!(text_of(inlines).ends_with("[b](wb:pause"));
}

#[test]
fn block_quotes_lists_and_fences_with_an_id_and_a_file() {
    let md = "> a quote\n> goes on\n\n1. one\n2. two\n\n```text id=grammar\nA = \"a\"\n```\n\n```bench file=a/b.bench\nlet x = 1\n```\n\n```view name=spots\n```\n";
    let b = parse(md);
    assert!(matches!(&b[0], Block::Quote { blocks } if blocks.len() == 1));
    assert!(matches!(&b[1], Block::List { numbered: true, items, .. } if items.len() == 2));
    let Block::Fence(f) = &b[2] else { panic!("{b:?}") };
    assert_eq!(
        (f.lang.as_str(), f.id.as_deref(), f.file.as_deref()),
        ("text", Some("grammar"), None)
    );
    assert_eq!(f.body, "A = \"a\"\n");
    let Block::Fence(q) = &b[3] else { panic!() };
    assert_eq!((q.lang.as_str(), q.file.as_deref()), ("bench", Some("a/b.bench")));
    let Block::Fence(v) = &b[4] else { panic!() };
    assert_eq!(v.lang, "view");
    assert_eq!(v.line, 15);
}

#[test]
fn a_mark_with_no_partner_stays_as_typed() {
    let b = parse("half **bold and `code");
    let Block::Paragraph { inlines, .. } = &b[0] else {
        panic!()
    };
    assert_eq!(text_of(inlines), "half **bold and `code");
}

#[test]
fn raw_html_is_text() {
    let b = parse("<script>alert(1)</script> ![x](https://a/b.png)");
    let Block::Paragraph { inlines, .. } = &b[0] else {
        panic!()
    };
    // an image is its bang and a plain link: there is no <img>
    assert_eq!(text_of(inlines), "<script>alert(1)</script> !x");
}
