//! The title a view's tab shows: the view's own `///` title, else its name made readable, and the part's name added when
//! two tabs would read the same. The pane's name stays its id (the tab's tooltip).

/// The separator between a title and the part it is of.
const PART_SEP: &str = " \u{b7} ";

/// A name read as words: the leading dot of a page word dropped, `-` and `_` and a lower-to-upper step splitting words, the
/// first word capitalized and the others lowercase (an all-capitals word of two letters or more, an acronym, is kept).
pub fn readable(name: &str) -> String {
    let mut words: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut prev: Option<char> = None;
    for c in name.trim_start_matches('.').chars() {
        if c == '-' || c == '_' || c == '.' || c.is_whitespace() {
            if !cur.is_empty() {
                words.push(std::mem::take(&mut cur));
            }
        } else {
            if c.is_uppercase() && prev.is_some_and(char::is_lowercase) && !cur.is_empty() {
                words.push(std::mem::take(&mut cur));
            }
            cur.push(c);
        }
        prev = Some(c);
    }
    if !cur.is_empty() {
        words.push(cur);
    }
    let mut out = String::new();
    for (i, w) in words.iter().enumerate() {
        if i > 0 {
            out.push(' ');
        }
        let acronym = w.chars().count() > 1 && w.chars().all(char::is_uppercase);
        if acronym {
            out.push_str(w);
        } else if i == 0 {
            let mut cs = w.chars();
            if let Some(f) = cs.next() {
                out.extend(f.to_uppercase());
                out.push_str(&cs.as_str().to_lowercase());
            }
        } else {
            out.push_str(&w.to_lowercase());
        }
    }
    out
}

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
