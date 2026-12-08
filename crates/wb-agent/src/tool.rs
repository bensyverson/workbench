//! The agent's one tool, as the page hands it to `sample`, and what a result may hold.

/// The tool's name.
pub const TOOL_NAME: &str = "wb";

/// The most a tool result may take, as the bytes of its JSON string: well under `sample`'s 32 KB, and re-read each round.
pub const MAX_RESULT_BYTES: usize = 16 * 1024;

const DESCRIPTION: &str = "Runs a Bench snippet in the workbench page: the body of a function that returns a String, in which the functions \
`source()`, `report()`, `check()`, `show()`, `build()`, `play(until)`, `run(lines)`, `apply()`, `edit()` and `editAll()` are the workbench's own \
commands, and the open file's own records and functions are in scope. Answers with the String the snippet returns. A bare command line (`check`, `edit \"find\" \"replace\"`) is accepted as shorthand.";

/// `text` as a JSON string literal.
fn json_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The tool as `sample` takes it: `{ name, description, inputSchema }`, one text input `code`. The page hands this to
/// `claude.use("sample")` and forwards each call's input to the core.
pub fn tool_json() -> String {
    format!(
        "{{\"name\":{},\"description\":{},\"inputSchema\":{{\"type\":\"object\",\"properties\":{{\"code\":{{\"type\":\"string\",\"description\":{}}}}},\"required\":[\"code\"]}}}}",
        json_string(TOOL_NAME),
        json_string(DESCRIPTION),
        json_string("a Bench snippet: the body of a function that returns a String, or one command line"),
    )
}

/// The bytes `text` takes as a JSON string.
fn json_bytes(text: &str) -> usize {
    2 + text
        .chars()
        .map(|c| match c {
            '"' | '\\' | '\n' | '\r' | '\t' => 2,
            c if (c as u32) < 0x20 => 6,
            c => c.len_utf8(),
        })
        .sum::<usize>()
}

/// `text`, or its start and how to get less, within [`MAX_RESULT_BYTES`].
pub fn cut(text: &str) -> String {
    if json_bytes(text) <= MAX_RESULT_BYTES {
        return text.to_string();
    }
    let total = text.chars().count();
    let note = |kept: usize| {
        format!("\n... cut: {kept} of {total} characters. Return less: pick fields, slice the string, or search it.")
    };
    let start = |n: usize| text.chars().take(n).collect::<String>();
    let (mut low, mut high) = (0usize, total.min(MAX_RESULT_BYTES));
    while low < high {
        let mid = (low + high).div_ceil(2);
        if json_bytes(&(start(mid) + &note(mid))) <= MAX_RESULT_BYTES {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    start(low) + &note(low)
}
