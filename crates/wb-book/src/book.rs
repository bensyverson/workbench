//! A book read from its files: the pages in reading order, each as blocks with its title, summary and headings.

use crate::reader::{Anchors, Block, Fence, Inline, parse, plain};

/// The Quick Start's stem: every workbench has one.
pub const QUICK_START: &str = "quick-start";
/// The folder a book lives in, beside the entry file.
pub const FOLDER: &str = "book";

/// One Markdown page of the book.
#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    /// `book/<file>.md`.
    pub path: String,
    /// The file name without `.md`: what `wb:book?page=` names.
    pub stem: String,
    /// The first heading's text, else the stem.
    pub title: String,
    /// The paragraph that directly follows the title.
    pub summary: Option<String>,
    /// Every heading's anchor, in order (`wb:book?page=<stem>&at=<slug>`).
    pub headings: Vec<String>,
    pub blocks: Vec<Block>,
}

impl Page {
    pub fn read(path: &str, text: &str) -> Page {
        let blocks = parse(text);
        let stem = path
            .rsplit('/')
            .next()
            .unwrap_or(path)
            .trim_end_matches(".md")
            .to_owned();
        let mut headings = Vec::new();
        let mut title = None;
        // a quoted heading is drawn with its anchor too, so it is one
        fn walk(blocks: &[Block], headings: &mut Vec<String>, anchors: &mut Anchors, title: &mut Option<String>) {
            for b in blocks {
                match b {
                    Block::Heading { inlines, .. } => {
                        let t = plain(inlines);
                        headings.push(anchors.next(&t));
                        title.get_or_insert(t);
                    }
                    Block::Quote { blocks } => walk(blocks, headings, anchors, title),
                    _ => {}
                }
            }
        }
        walk(&blocks, &mut headings, &mut Anchors::default(), &mut title);
        let summary = match (blocks.first(), blocks.get(1)) {
            (Some(Block::Heading { .. }), Some(Block::Paragraph { inlines, .. })) => Some(plain(inlines)),
            _ => None,
        };
        Page {
            path: path.to_owned(),
            title: title.unwrap_or_else(|| stem.clone()),
            stem,
            summary,
            headings,
            blocks,
        }
    }

    /// Every link of the page in order: its inlines, with the line each starts on.
    pub fn links(&self) -> Vec<(&str, usize)> {
        let mut out = Vec::new();
        for_each_inline(&self.blocks, &mut |i| {
            if let Inline::Link { target, line, .. } = i {
                out.push((target.as_str(), *line));
            }
        });
        out
    }

    /// Every fence of the page.
    pub fn fences(&self) -> Vec<&Fence> {
        let mut out = Vec::new();
        fn walk<'a>(blocks: &'a [Block], out: &mut Vec<&'a Fence>) {
            for b in blocks {
                match b {
                    Block::Fence(f) => out.push(f),
                    Block::Quote { blocks } => walk(blocks, out),
                    _ => {}
                }
            }
        }
        walk(&self.blocks, &mut out);
        out
    }

    /// The command a link of this page names, with each fence reference made the fence's text (as the resolver reads it):
    /// `Ok(None)` for a link that is no command (`https:` or text), an error for a `wb:` link that does not parse or
    /// names a fence the page lacks. The page's click and `wb run --book` both read a link by this.
    pub fn command(&self, target: &str) -> Result<Option<wb_verbs::Command>, String> {
        use crate::link::{Target, classify};
        use wb_verbs::{Surface, Value};
        match classify(target) {
            Target::Wb(Ok(_)) => {}
            Target::Wb(Err(why)) => return Err(why),
            Target::Https(_) | Target::Text => return Ok(None),
        }
        let mut cmd =
            wb_verbs::parse_url_with(target, Surface::Link, crate::link::FENCE_ARGS).map_err(|e| e.message)?;
        for arg in &mut cmd.args {
            if let Value::Fence(id) = &arg.value {
                let body = self
                    .fences()
                    .iter()
                    .find(|f| f.id.as_deref() == Some(id.as_str()))
                    .map(|f| f.body.strip_suffix('\n').unwrap_or(&f.body).to_owned())
                    .ok_or_else(|| format!("`{}=#{id}` names no fence of the page", arg.name))?;
                arg.value = Value::Text(body);
            }
        }
        Ok(Some(cmd))
    }

    /// The words of the prose: headings, paragraphs, items, quotes and tables, not fences or link targets.
    pub fn words(&self) -> usize {
        let mut n = 0;
        for_each_text_run(&self.blocks, &mut |t| n += t.split_whitespace().count());
        n
    }
}

fn for_each_text_run(blocks: &[Block], f: &mut dyn FnMut(&str)) {
    for b in blocks {
        match b {
            Block::Heading { inlines, .. } | Block::Paragraph { inlines, .. } => f(&plain(inlines)),
            Block::List { items, .. } => items.iter().for_each(|i| f(&plain(i))),
            Block::Quote { blocks } => for_each_text_run(blocks, f),
            Block::Table { head, rows, .. } => {
                head.iter().for_each(|c| f(&plain(c)));
                rows.iter().flatten().for_each(|c| f(&plain(c)));
            }
            Block::Fence(_) => {}
        }
    }
}

fn for_each_inline<'a>(blocks: &'a [Block], f: &mut dyn FnMut(&'a Inline)) {
    fn spans<'a>(inlines: &'a [Inline], f: &mut dyn FnMut(&'a Inline)) {
        for i in inlines {
            f(i);
            if let Inline::Strong(x) | Inline::Em(x) | Inline::Link { text: x, .. } = i {
                spans(x, f);
            }
        }
    }
    for b in blocks {
        match b {
            Block::Heading { inlines, .. } | Block::Paragraph { inlines, .. } => spans(inlines, f),
            Block::List { items, .. } => items.iter().for_each(|i| spans(i, f)),
            Block::Quote { blocks } => for_each_inline(blocks, f),
            Block::Table { head, rows, .. } => {
                head.iter().for_each(|c| spans(c, f));
                rows.iter().flatten().for_each(|c| spans(c, f));
            }
            Block::Fence(_) => {}
        }
    }
}

/// A workbench's book: the pages of `book/*.md` in reading order (the Quick Start, `contents`, then by file name) and
/// the run logs (`book/*.json`) a `play` link can name.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Book {
    pages: Vec<Page>,
    logs: Vec<(String, String)>,
}

impl Book {
    /// From files as (path, text); a path is `book/<file>`. Other files are not the book's.
    pub fn new(files: &[(String, String)]) -> Book {
        let mut pages: Vec<Page> = files
            .iter()
            .filter(|(p, _)| p.starts_with("book/") && p.ends_with(".md") && p.matches('/').count() == 1)
            .map(|(p, t)| Page::read(p, t))
            .collect();
        let rank = |p: &Page| match p.stem.as_str() {
            QUICK_START => 0,
            "contents" => 1,
            _ => 2,
        };
        pages.sort_by(|a, b| rank(a).cmp(&rank(b)).then_with(|| a.path.cmp(&b.path)));
        let logs = files
            .iter()
            .filter(|(p, _)| p.starts_with("book/") && p.ends_with(".json"))
            .cloned()
            .collect();
        Book { pages, logs }
    }

    pub fn pages(&self) -> &[Page] {
        &self.pages
    }

    pub fn page(&self, stem: &str) -> Option<&Page> {
        self.pages.iter().find(|p| p.stem == stem)
    }

    /// A run log of the book by its path (`book/<story>.json`).
    pub fn log(&self, path: &str) -> Option<&str> {
        self.logs.iter().find(|(p, _)| p == path).map(|(_, t)| t.as_str())
    }

    pub fn is_empty(&self) -> bool {
        self.pages.is_empty() && self.logs.is_empty()
    }
}
