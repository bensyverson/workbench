//! The title a view's tab shows: the view's own `///` title, else its name made readable, and the part's name added when
//! two tabs would read the same. The pane's name stays its id (the tab's tooltip).

/// The separator between a title and the part it is of.
const PART_SEP: &str = " \u{b7} ";

pub use wb_ui::controls_multi::readable;

/// The title of the view `name` whose declared label is `label`: the label when the author wrote one, else the name made
/// readable (a view with no `///` title is labeled with its own name).
pub fn title_of(label: &str, name: &str) -> String {
    if label.is_empty() || label == name {
        readable(name)
    } else {
        label.to_owned()
    }
}

/// `titles` (each with the part it belongs to, if any) with the part's name added to every title that another shares.
pub fn told_apart(titles: Vec<(String, Option<String>)>) -> Vec<String> {
    let shared = |t: &str| titles.iter().filter(|(o, _)| o == t).count() > 1;
    titles
        .iter()
        .map(|(t, part)| match part {
            Some(p) if shared(t) => format!("{t}{PART_SEP}{p}"),
            _ => t.clone(),
        })
        .collect()
}
