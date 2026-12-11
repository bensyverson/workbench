//! `wb run --book`: each page of the book beside the entry run on a fresh headless page. A page's `wb:` links are run in
//! document order as the `wb run` lines they are (a link whose verb the page cannot do headless is the page's own
//! answer); the first state a page reaches is the one its next link meets, so a link can be fine alone and refused here.
//! The page and the book's resolver decide what a link does; this file reads the files, runs the links and reports.

use wb_book::Book;

use bench_lir::session::Backend;
use wb_core::headless::{Block, Page, Status, block_json, block_text, codes};
use wb_core::texts::Open;
use wb_verbs::Verb;

/// One link that did not run: where it is and what went wrong.
pub struct Failure {
    pub page: String,
    pub line: usize,
    pub link: String,
    pub why: String,
}

impl Failure {
    pub fn text(&self) -> String {
        format!("{} line {}: `{}` {}\n", self.page, self.line, self.link, self.why)
    }
}

/// Runs every page. `open` makes a fresh page's files; the text of each page's blocks is `say`d as it is made.
/// Answers the links that failed.
pub fn run_pages(
    files: &[(String, String)],
    open: &dyn Fn() -> Open,
    c: Option<&'static dyn Backend>,
    json: bool,
    say: &dyn Fn(&str),
) -> Vec<Failure> {
    let mut failures = Vec::new();
    for bp in Book::new(files).pages() {
        // a store of nothing is refused by `open_on` alone, so this cannot fail
        let Ok(page) = Page::open_on(open(), &Default::default(), None, c) else {
            continue;
        };
        let mut page = page.with_book(files).with_codecs(crate::pictures::Codecs);
        if !json {
            say(&format!("# {}\n", bp.path));
        }
        for (target, line) in bp.links() {
            let cmd = match bp.command(target) {
                Ok(Some(c)) => c,
                Ok(None) => continue,
                Err(why) => {
                    failures.push(Failure {
                        page: bp.path.clone(),
                        line,
                        link: target.to_owned(),
                        why,
                    });
                    continue;
                }
            };
            let mut block = if cmd.verb == Verb::Ask {
                // an ask needs the agent: the link is shown, never run
                Block {
                    line: None,
                    command: cmd.to_line(),
                    rows: Vec::new(),
                    status: Status::Note("not run headless: it asks the agent".to_owned()),
                }
            } else {
                page.exec(&cmd)
            };
            block.line = Some(line);
            if let Status::Error { code, message, .. } = &block.status {
                // a verb the headless page does not do yet is a note, never a failure (as the shorthands are)
                if code == codes::NOT_BUILT {
                    block.status = Status::Note(message.clone());
                } else {
                    failures.push(Failure {
                        page: bp.path.clone(),
                        line,
                        link: cmd.to_line(),
                        why: format!("{code} {message}"),
                    });
                }
            }
            say(&if json {
                format!("{}\n", block_json(&block))
            } else {
                block_text(&block)
            });
        }
    }
    failures
}
