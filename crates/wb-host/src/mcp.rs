//! MCP itself, as an `Invoke` speaks it, whichever client makes the call: the arguments a tool is sent, what a tool's
//! listing says of it, and how a tool's result is read. What a server says is outside data, so nothing in it is trusted
//! to have the shape it should. The Claude artifact's own part is `mcp_artifact`.

use wb_base::{Value, canonical, parse};

/// The most texts a result holds (`ToolResult.texts`).
pub const MOST_TEXTS: usize = 64;

/// The most bytes of text a tool may answer.
pub const MOST_TEXT_BYTES: usize = 1 << 20;

/// The most characters of the words for a tool that failed.
pub const MOST_WHY: usize = 2_000;

/// What a tool answered (`ToolResult` as the log writes it): its texts, and how many things are not among them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answered {
    pub texts: Vec<String>,
    pub left: usize,
}

/// What a tool's result comes to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ToolSaid {
    Answered(Answered),
    /// The tool's own error, in words.
    Failed(String),
    /// More than [`MOST_TEXT_BYTES`] of text.
    TooLarge,
}

/// What a tool's listing says of whether it only reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hint {
    ReadsOnly,
    SaysOtherwise,
    Silent,
}

/// The object an `Invoke`'s `input` holds: what is sent, and what the dialog shows. `None` where it is no object or has
/// a number JSON cannot write.
pub fn input(request: &Value) -> Option<Value> {
    let input = parse(request.get("input")?.as_str()?).ok()?;
    (matches!(input, Value::Object(_)) && finite(&input)).then_some(input)
}

/// Whether every number of `v` is one JSON has: the core's reader takes `NaN` and `Infinity`.
fn finite(v: &Value) -> bool {
    match v {
        Value::Number(n) => n.is_finite(),
        Value::Array(a) => a.iter().all(finite),
        Value::Object(o) => o.values().all(finite),
        _ => true,
    }
}

/// What a tool as a server lists it says: `readOnlyHint` counts only as a JSON boolean.
pub fn hint(tool: &Value) -> Hint {
    match tool.get("annotations").and_then(|a| a.get("readOnlyHint")) {
        Some(Value::Bool(true)) => Hint::ReadsOnly,
        Some(Value::Bool(false)) => Hint::SaysOtherwise,
        _ => Hint::Silent,
    }
}

/// The words for a tool that failed with `message`.
pub fn tool_failed(message: Option<&str>) -> String {
    let why = format!("the tool failed: {}", message.unwrap_or("it did not say why"));
    why.chars().take(MOST_WHY).collect()
}

fn text_of(block: &Value) -> Option<&str> {
    let is_text = block.get("type").and_then(Value::as_str) == Some("text");
    block.get("text").and_then(Value::as_str).filter(|_| is_text)
}

/// A tool's result: its structured content as one JSON text where it gives any, else each text block in order. What is
/// neither is counted in `left`, as are texts past [`MOST_TEXTS`]. `None` where it does not read.
pub fn result(result: &Value) -> Option<ToolSaid> {
    let blocks = result.get("content").and_then(Value::as_array);
    let structured = result.get("structuredContent").filter(|s| **s != Value::Null);
    if blocks.is_none() && structured.is_none() {
        return None;
    }
    let blocks = blocks.unwrap_or_default();
    if matches!(result.get("isError"), Some(Value::Bool(true))) {
        return Some(ToolSaid::Failed(tool_failed(blocks.iter().find_map(text_of))));
    }
    let texts: Vec<String> = match structured {
        Some(s) => vec![canonical(s)],
        None => blocks.iter().filter_map(text_of).map(str::to_owned).collect(),
    };
    if texts.iter().map(String::len).sum::<usize>() > MOST_TEXT_BYTES {
        return Some(ToolSaid::TooLarge);
    }
    // beside structured content, a text block says the same again
    let not_text = blocks.iter().filter(|b| text_of(b).is_none()).count();
    let left = not_text + texts.len().saturating_sub(MOST_TEXTS);
    let texts = texts.into_iter().take(MOST_TEXTS).collect();
    Some(ToolSaid::Answered(Answered { texts, left }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value(json: &str) -> Value {
        parse(json).expect("JSON")
    }

    fn holding(input: &str) -> Value {
        Value::object([("input", Value::string(input))])
    }

    #[test]
    fn the_input_is_the_parsed_object_written_again() {
        let sent = input(&holding("{ \"b\" : 1.0, \"a\": \"x\\u0041\" }")).expect("an object");
        assert_eq!(canonical(&sent), r#"{"a":"xA","b":1}"#);
        assert!(input(&holding(r#"{"a": null}"#)).is_some());
    }

    #[test]
    fn what_is_no_object_json_can_write_is_no_input() {
        for bad in [
            "",
            "1",
            "[]",
            "\"{}\"",
            "{",
            "{} x",
            r#"{"a": NaN}"#,
            r#"{"a": [{"b": -Infinity}]}"#,
            r#"{"a": 1e999}"#,
        ] {
            assert_eq!(input(&holding(bad)), None, "{bad}");
        }
        assert_eq!(input(&value("{}")), None);
        assert_eq!(input(&value(r#"{"input": {}}"#)), None);
    }

    fn annotated(annotations: &str) -> Hint {
        hint(&value(&format!(r#"{{"name": "n", "annotations": {annotations}}}"#)))
    }

    #[test]
    fn only_the_json_value_true_proves_a_read() {
        assert_eq!(annotated(r#"{"readOnlyHint": true}"#), Hint::ReadsOnly);
        assert_eq!(annotated(r#"{"readOnlyHint": false}"#), Hint::SaysOtherwise);
        for unsaid in [
            r#"{"readOnlyHint": "true"}"#,
            r#"{"readOnlyHint": 1}"#,
            r#"{"destructiveHint": false}"#,
            "{}",
            "null",
            "true",
        ] {
            assert_eq!(annotated(unsaid), Hint::Silent, "{unsaid}");
        }
        assert_eq!(hint(&value(r#"{"name": "n"}"#)), Hint::Silent);
        assert_eq!(hint(&Value::Null), Hint::Silent);
    }

    fn answered(json: &str) -> Answered {
        match result(&value(json)) {
            Some(ToolSaid::Answered(a)) => a,
            other => panic!("not answered: {other:?}"),
        }
    }

    #[test]
    fn the_texts_are_each_text_block_in_order_and_the_rest_are_counted() {
        let a = answered(
            r#"{"content": [{"type": "text", "text": "a"}, {"type": "image", "data": "x"}, {"type": "text", "text": "b"},
                {"type": "text", "text": 1}, null], "payload": "a"}"#,
        );
        assert_eq!(
            a,
            Answered {
                texts: vec!["a".into(), "b".into()],
                left: 3
            }
        );
        assert_eq!(
            answered(r#"{"content": []}"#),
            Answered {
                texts: Vec::new(),
                left: 0
            }
        );
    }

    #[test]
    fn structured_content_is_one_json_text_in_the_text_blocks_place() {
        let a = answered(
            r#"{"content": [{"type": "text", "text": "a"}, {"type": "image"}], "structuredContent": {"b": [1], "a": null}}"#,
        );
        assert_eq!(
            a,
            Answered {
                texts: vec![r#"{"a":null,"b":[1]}"#.into()],
                left: 1
            }
        );
        assert_eq!(answered(r#"{"structuredContent": [2]}"#).texts, ["[2]"]);
        let null = answered(r#"{"content": [{"type": "text", "text": "a"}], "structuredContent": null}"#);
        assert_eq!(null.texts, ["a"]);
    }

    #[test]
    fn what_has_no_content_does_not_read() {
        for bad in [
            "null",
            "\"ok\"",
            "[]",
            "{}",
            r#"{"content": "text"}"#,
            r#"{"payload": "text"}"#,
        ] {
            assert_eq!(result(&value(bad)), None, "{bad}");
        }
    }

    #[test]
    fn a_result_that_says_it_is_an_error_is_the_tool_failing() {
        let said = result(&value(
            r#"{"content": [{"type": "text", "text": "no such box"}], "isError": true}"#,
        ));
        assert_eq!(said, Some(ToolSaid::Failed("the tool failed: no such box".into())));
        let bare = result(&value(r#"{"content": [], "isError": true}"#));
        assert_eq!(
            bare,
            Some(ToolSaid::Failed("the tool failed: it did not say why".into()))
        );
        assert_eq!(answered(r#"{"content": [], "isError": "true"}"#).left, 0);
    }

    #[test]
    fn a_failure_is_cut_at_the_most_characters() {
        let why = tool_failed(Some(&"\u{e9}".repeat(3_000)));
        assert_eq!(why.chars().count(), MOST_WHY);
        assert!(why.starts_with("the tool failed: \u{e9}"));
        assert_eq!(tool_failed(Some("m")), "the tool failed: m");
        assert_eq!(tool_failed(None), "the tool failed: it did not say why");
    }

    fn blocks(n: usize, text: &str) -> Value {
        let block = format!(r#"{{"type": "text", "text": "{text}"}}"#);
        value(&format!(r#"{{"content": [{}]}}"#, vec![block; n].join(",")))
    }

    #[test]
    fn texts_past_the_most_are_counted_in_left() {
        let Some(ToolSaid::Answered(a)) = result(&blocks(MOST_TEXTS + 3, "x")) else {
            panic!("not answered");
        };
        assert_eq!((a.texts.len(), a.left), (MOST_TEXTS, 3));
    }

    #[test]
    fn more_text_than_a_mebibyte_is_too_large_however_it_comes() {
        let most = "x".repeat(MOST_TEXT_BYTES);
        assert!(matches!(result(&blocks(1, &most)), Some(ToolSaid::Answered(_))));
        for over in [
            blocks(2, &most[..MOST_TEXT_BYTES / 2 + 1]),
            blocks(MOST_TEXTS + 1, &most[..MOST_TEXT_BYTES / MOST_TEXTS]),
            value(&format!(r#"{{"structuredContent": "{most}"}}"#)),
        ] {
            assert_eq!(result(&over), Some(ToolSaid::TooLarge));
        }
    }
}
