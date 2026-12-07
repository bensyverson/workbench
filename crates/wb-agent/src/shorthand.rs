//! A bare command line as shorthand for the one-line snippet that calls the same verb: `edit "find" "replace"` is
//! `return edit("find", "replace")`. Every word is a string: the verbs that take anything else are snippets only.

use crate::snippet::VERBS;

/// The words of a command line, with `"..."` and `'...'` quoting (`\` escapes inside double quotes); `None` for an
/// unfinished quote.
fn words(line: &str) -> Option<Vec<String>> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut have = false;
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                have = true;
                loop {
                    match chars.next()? {
                        '"' => break,
                        '\\' => match chars.next()? {
                            'n' => cur.push('\n'),
                            't' => cur.push('\t'),
                            other => cur.push(other),
                        },
                        other => cur.push(other),
                    }
                }
            }
            '\'' => {
                have = true;
                loop {
                    match chars.next()? {
                        '\'' => break,
                        other => cur.push(other),
                    }
                }
            }
            c if c.is_whitespace() => {
                if have {
                    out.push(std::mem::take(&mut cur));
                    have = false;
                }
            }
            c => {
                have = true;
                cur.push(c);
            }
        }
    }
    if have {
        out.push(cur);
    }
    Some(out)
}

/// `text` as a Bench string literal.
fn literal(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '{' => out.push_str("\\{"),
            '}' => out.push_str("\\}"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The snippet a bare command line stands for, or `None` when the input is a snippet: more than one line, a first word
/// that is no verb, a verb followed by `(`, or a verb that takes a list.
pub fn command_to_snippet(input: &str) -> Option<String> {
    let line = input.trim();
    if line.is_empty() || line.contains('\n') {
        return None;
    }
    let mut ws = words(line)?;
    if ws.first().map(String::as_str) == Some("wb") && line.starts_with("wb ") {
        ws.remove(0);
    }
    let verb = ws.first()?.clone();
    let (name, _) = VERBS.iter().find(|(n, _)| *n == verb)?;
    if *name == "editAll" {
        return None;
    }
    // `check(...)` or `check.count` is code, not a command
    let after = line.trim_start_matches("wb ").trim_start().strip_prefix(*name)?;
    if after.starts_with('(') || after.starts_with('.') {
        return None;
    }
    let args: Vec<String> = ws[1..].iter().map(|w| literal(w)).collect();
    Some(format!("return {name}({})", args.join(", ")))
}
