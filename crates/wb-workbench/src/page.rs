//! S405 (`[wb.page-text]`): a part with no `text` placed in the page tree, and a part or a generated
//! view placed twice. A part left out of the tree is not refused.

use crate::cx::Cx;
use crate::value::Cell;

fn walk(c: &Cell, placed: &mut Vec<String>, twice: &mut Vec<String>) {
    let mut place = |name: String| {
        if placed.contains(&name) {
            if !twice.contains(&name) {
                twice.push(name);
            }
        } else {
            placed.push(name);
        }
    };
    match c {
        Cell::Part(p) => place(format!("part `{p}`")),
        Cell::View(v) => place(format!("view `.{v}`")),
        Cell::Row(xs) | Cell::Column(xs) => xs.iter().for_each(|(_, x)| walk(x, placed, twice)),
        Cell::Tabs(xs) => xs.iter().for_each(|x| walk(x, placed, twice)),
    }
}

pub fn check(cx: &mut Cx) {
    let Some((cell, site)) = cx.wb.show.clone() else { return };
    let (mut placed, mut twice) = (Vec::new(), Vec::new());
    walk(&cell, &mut placed, &mut twice);
    let mute: Vec<String> = cx
        .parts
        .iter()
        .filter(|p| !p.language.hooks.iter().any(|h| h.name == "text"))
        .map(|p| format!("part `{}`", p.name))
        .collect();
    for key in mute {
        if placed.contains(&key) {
            let message = format!("{key} has no `text` hook, so its cell would show nothing");
            cx.error(
                site,
                "S405",
                message,
                "leave it out of the tree, or ask its package for a `text` hook",
            );
        }
    }
    for what in twice {
        cx.error(
            site,
            "S405",
            format!("{what} is placed twice in the page tree"),
            "place it once",
        );
    }
}
