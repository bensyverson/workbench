//! The settings' `servers` (bench/HOST.md `[host.live-tools]`): read whole, and what a row binds.

use wb_host::mcp::ServerRow;
use wb_host::secrets::{PersonSettings, Secrets, bind_server, read_settings};

fn read(servers: &str) -> Result<PersonSettings, String> {
    read_settings(&format!(r#"{{"servers": {servers}}}"#))
}

fn row(entry: &str) -> ServerRow {
    let s = read(&format!(r#"{{"desk": {entry}}}"#)).expect("settings");
    s.servers["desk"].clone()
}

#[test]
fn a_row_is_a_command_with_its_variables_or_a_url_with_its_secret() {
    let ServerRow::Command { command, env } = row(r#"{"command": ["prog", "a b"], "env": ["KEY_1"]}"#) else {
        panic!("not a command");
    };
    assert_eq!(
        (command, env),
        (vec!["prog".into(), "a b".into()], vec!["KEY_1".to_string()])
    );
    let ServerRow::Url { url, origin, secret } = row(r#"{"url": "https://a.example/mcp/", "secret": "k"}"#) else {
        panic!("not a url");
    };
    // as written: a server may tell a trailing `/` apart
    assert_eq!(url, "https://a.example/mcp/");
    assert_eq!(origin, "https://a.example");
    assert_eq!(secret.as_deref(), Some("k"));
    assert!(matches!(row(r#"{"command": ["p"]}"#), ServerRow::Command { env, .. } if env.is_empty()));
    assert!(matches!(
        row(r#"{"url": "http://127.0.0.1:9"}"#),
        ServerRow::Url { secret: None, .. }
    ));
}

#[test]
fn a_row_that_does_not_read_refuses_the_file() {
    for (entry, says) in [
        (r#"{}"#, "`command` or `url`"),
        (
            r#"{"command": ["p"], "url": "https://a.example"}"#,
            "`command` or `url`",
        ),
        (r#"{"command": []}"#, "`command`"),
        (r#"{"command": [""]}"#, "`command`"),
        (r#"{"command": "p"}"#, "`command`"),
        (r#"{"command": ["p", 1]}"#, "`command`"),
        (r#"{"command": ["p"], "env": "K"}"#, "`env`"),
        (r#"{"command": ["p"], "env": ["A=b"]}"#, "`env`"),
        (r#"{"command": ["p"], "secret": "k"}"#, "`secret`"),
        (r#"{"url": "https://a.example", "env": []}"#, "`env`"),
        (r#"{"url": "http://a.example"}"#, "`url`"),
        (r#"{"url": "https://a.example/m?k=1"}"#, "`url`"),
        (r#"{"url": 1}"#, "`url`"),
        (r#"{"url": "https://a.example", "secret": "no name!"}"#, "`secret`"),
        (r#"{"command": ["p"], "cwd": "/"}"#, "`cwd`"),
        (r#""p""#, "object"),
    ] {
        let why = read(&format!(r#"{{"desk": {entry}}}"#)).expect_err(entry);
        assert!(why.contains("server `desk`") && why.contains(says), "{entry}: {why}");
    }
    for servers in ["[]", r#""x""#] {
        assert!(read(servers).expect_err(servers).contains("`servers`"), "{servers}");
    }
    for name in ["", " a", "a ", "a\\nb"] {
        let why = read(&format!(r#"{{"{name}": {{"command": ["p"]}}}}"#)).expect_err(name);
        assert!(why.contains("no name"), "{why}");
    }
    let why = read_settings(r#"{"server": {}}"#).expect_err("a key it does not know");
    assert!(why.contains("`server`") && why.contains("`servers`"), "{why}");
}

fn env(name: &str) -> Option<String> {
    match name {
        "K" => Some("value-of-k".to_string()),
        "OTHER" => Some("value-of-other".to_string()),
        "SHORT" => Some("short".to_string()),
        _ => None,
    }
}

#[test]
fn a_commands_variables_are_given_and_searched_for_and_sent_nowhere() {
    let settings = read(r#"{"desk": {"command": ["p"], "env": ["K", "OTHER"]}}"#).expect("settings");
    let (secrets, given) = bind_server(&settings.secrets, "desk", &settings.servers["desk"], &env).expect("bound");
    assert_eq!(
        given,
        [("K", "value-of-k"), ("OTHER", "value-of-other")].map(|(n, v)| (n.to_string(), v.to_string()))
    );
    assert!(secrets.found_in(b"said value-of-k") && secrets.found_in(b"value-of-other"));
    assert_eq!(secrets.value_for("K", ""), None);
    assert!(!format!("{secrets:?}").contains("value-of"));
    let mut all = Secrets::default();
    all.search_for("value-of-z".to_string());
    assert!(all.found_in(b"value-of-z"));
}

#[test]
fn what_does_not_bind_names_the_server_and_no_value() {
    for (file, says) in [
        (r#"{"servers": {"desk": {"command": ["p"], "env": ["NONE"]}}}"#, "NONE"),
        (
            r#"{"servers": {"desk": {"command": ["p"], "env": ["SHORT"]}}}"#,
            "SHORT",
        ),
        (
            r#"{"servers": {"desk": {"url": "https://a.example", "secret": "k"}}}"#,
            "`secrets`",
        ),
        (
            r#"{"secrets": {"k": {"origin": "https://b.example", "env": "K"}},
                "servers": {"desk": {"url": "https://a.example", "secret": "k"}}}"#,
            "another origin",
        ),
        (
            r#"{"secrets": {"k": {"origin": "https://a.example", "env": "NONE"}},
                "servers": {"desk": {"url": "https://a.example", "secret": "k"}}}"#,
            "NONE",
        ),
    ] {
        let s = read_settings(file).expect(file);
        let why = bind_server(&s.secrets, "desk", &s.servers["desk"], &env).expect_err(file);
        assert!(why.contains("`desk`") && why.contains(says), "{why}");
        assert!(!why.contains("short\"") && !why.contains("value-of"), "{why}");
    }
    let s = read_settings(
        r#"{"secrets": {"k": {"origin": "https://a.example", "env": "K"}},
            "servers": {"desk": {"url": "https://a.example/mcp", "secret": "k"}}}"#,
    )
    .expect("settings");
    let (secrets, given) = bind_server(&s.secrets, "desk", &s.servers["desk"], &env).expect("bound");
    assert_eq!(secrets.value_for("k", "https://a.example"), Some("value-of-k"));
    assert!(given.is_empty());
}

#[test]
fn a_key_pasted_where_a_servers_variable_goes_is_not_printed_back() {
    let s = read_settings(r#"{"servers": {"desk": {"command": ["p"], "env": ["K", "pasted_key_0123"]}}}"#);
    let s = s.expect("settings");
    let why = bind_server(&s.secrets, "desk", &s.servers["desk"], &env).expect_err("not set");
    assert!(why.contains("`desk`") && why.contains("entry 2"), "{why}");
    assert!(!why.contains("pasted_key"), "{why}");
}
