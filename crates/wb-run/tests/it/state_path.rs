//! `state_at`: the key path `wb run`'s `expect state=` reads at — `<field>`, `<record>.<field>`, `<list>[<i>]` — over the
//! state as JSON.

use wb_base::Value;
use wb_run::state_at;

fn j(text: &str) -> Value {
    wb_base::parse(text).expect("the JSON")
}

fn at(state: &Value, path: &str) -> String {
    state_at(state, path)
        .map(|v| wb_base::canonical(&v))
        .unwrap_or_else(|| "none".into())
}

#[test]
fn a_key_path_reads_a_field_a_record_field_or_a_list_item() {
    let state = j(r#"{"n": 7, "last": {"by": 3, "on": true}, "seen": [1, 2, 3], "t": "hi"}"#);
    assert_eq!(at(&state, "n"), "7");
    assert_eq!(at(&state, "last.by"), "3");
    assert_eq!(at(&state, "last.on"), "true");
    assert_eq!(at(&state, "seen[1]"), "2");
    assert_eq!(at(&state, "t"), "\"hi\"");
}

#[test]
fn a_path_that_is_not_there_reads_nothing() {
    let state = j(r#"{"n": 7, "seen": [1, 2, 3]}"#);
    for path in [
        "",
        "nope",
        "n.deeper",
        "seen[9]",
        "seen[x]",
        "seen[",
        "[0]",
        "n[0]",
        "seen[1.5]",
        "seen[-1]",
    ] {
        assert!(state_at(&state, path).is_none(), "`{path}` should read nothing");
    }
}
