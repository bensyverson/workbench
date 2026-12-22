//! Reasoning that a server leaves in a reply's text, between tags (bench/HOST.md `[host.live-models]`).

const THINK: &str = "<think>";
const THOUGHT: &str = "</think>";

/// What follows the first line that is `</think>` alone, where nothing before it opens a block: its `<think>` was in
/// the prompt. A block opens where the text starts or alone on a line: within a line the tag is only named.
fn past_lone_close(text: &str) -> Option<&str> {
    let mut opened = text.trim_start().starts_with(THINK);
    let mut end = 0;
    for line in text.split_inclusive('\n') {
        end += line.len();
        match line.trim() {
            THOUGHT => return (!opened).then(|| text[end..].trim_start()),
            THINK => opened = true,
            _ => {}
        }
    }
    None
}

/// `text` without the reasoning it is led with: each block that closes, and one that never does where the reply was
/// `cut_short`. Else that one is the answer naming the tag, as is any tag where the reasoning `came_apart`.
pub(super) fn leading_blocks(text: &str, came_apart: bool, cut_short: bool) -> &str {
    let mut rest = text;
    while let Some(inside) = rest.trim_start().strip_prefix(THINK) {
        match inside.split_once(THOUGHT) {
            Some((_, after)) => rest = after.trim_start(),
            None if cut_short && !came_apart => return "",
            None => break,
        }
    }
    rest
}

/// [`leading_blocks`] for a format whose servers may open the block in the prompt, so that the text holds only its
/// close: where nothing came apart, all up to that line goes too.
pub(super) fn past_thinking(text: &str, came_apart: bool, cut_short: bool) -> &str {
    let rest = match came_apart {
        true => text,
        false => past_lone_close(text).unwrap_or(text),
    };
    leading_blocks(rest, came_apart, cut_short)
}
