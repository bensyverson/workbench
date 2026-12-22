//! The person's settings `models` (project/2026-12-22-model-providers-slice-design.md, "What the person's settings
//! say"), and the binding of a row's secret.

use wb_host::ask::is_model_name;
use wb_host::model::{Api, Row};
use wb_host::secrets::{PersonSettings, Secrets, bind_models, read_settings};

const KEY: &str = "k3y-V4LUE-0123456789";
const PASTED: &str = "sk-PASTED-0123456789";

fn read(models: &str) -> Result<PersonSettings, String> {
    read_settings(&format!(r#"{{"models": {models}}}"#))
}

fn row(json: &str) -> Row {
    read(&format!(r#"{{"best": {json}}}"#))
        .expect("settings")
        .models
        .remove("best")
        .expect("row")
}

#[test]
fn a_row_is_read_whole() {
    let s = read_settings(
        r#"{"secrets": {"a_key": {"origin": "https://h.example", "env": "V"}},
            "models": {
              "fast": {"api": "chat", "url": "http://localhost:8080/v1", "model": "org/name:7b"},
              "some-model": {"api": "messages", "url": "https://h.example/api/v1/", "secret": "a_key"}
            }}"#,
    )
    .expect("settings");
    assert_eq!(s.secrets.len(), 1);
    let local = &s.models["fast"];
    assert_eq!(
        (local.key.as_str(), local.api, local.url.as_str(), local.origin.as_str()),
        ("fast", Api::Chat, "http://localhost:8080/v1", "http://localhost:8080")
    );
    assert_eq!((local.model.as_str(), local.secret.as_deref()), ("org/name:7b", None));
    let hosted = &s.models["some-model"];
    // the key is the provider's name too, and the base is kept without its trailing `/`
    assert_eq!(hosted.model, "some-model");
    assert_eq!(
        (
            hosted.api,
            hosted.url.as_str(),
            hosted.origin.as_str(),
            hosted.secret.as_deref()
        ),
        (
            Api::Messages,
            "https://h.example/api/v1",
            "https://h.example",
            Some("a_key")
        )
    );
}

#[test]
fn settings_with_neither_key_or_one_of_them_read() {
    assert_eq!(read_settings("{}").expect("empty"), PersonSettings::default());
    assert!(read("{}").expect("no rows").models.is_empty());
    let s = read_settings(r#"{"secrets": {}}"#).expect("secrets alone");
    assert!(s.models.is_empty());
}

#[test]
fn a_models_name_is_1_to_200_visible_ascii_characters() {
    for good in ["a", "org/name:7b", &"x".repeat(200)] {
        assert!(is_model_name(good), "{good}");
    }
    for bad in ["", "a b", "é", "a\n", &"x".repeat(201)] {
        assert!(!is_model_name(bad), "{bad:?}");
    }
}

#[test]
fn every_row_that_breaks_a_rule_is_refused_naming_it_and_repeating_no_value() {
    let with = |key: &str, row: &str| format!(r#"{{"{key}": {row}}}"#);
    let good = r#""api": "chat", "url": "https://h.example/v1""#;
    let url = |u: &str| format!(r#"{{"api": "chat", "url": "{u}", "model": "m"}}"#);
    let mut bad: Vec<(String, &str)> = vec![
        ("[]".into(), "`models`"),
        (with("a b", &format!("{{{good}}}")), "no name"),
        (with(&"x".repeat(201), &format!("{{{good}}}")), "no name"),
        (with("mm", &format!(r#""{PASTED}""#)), "`mm`"),
        (with("mm", &format!(r#"{{{good}, "key": "{PASTED}"}}"#)), "`key`"),
        (with("mm", r#"{"url": "https://h.example/v1"}"#), "`api`"),
        (
            with(
                "mm",
                &format!(r#"{{"api": "{PASTED}", "url": "https://h.example/v1"}}"#),
            ),
            "`chat` or `messages`",
        ),
        (with("mm", r#"{"api": "chat"}"#), "`url`"),
        (with("mm", r#"{"api": "chat", "url": 7}"#), "`url`"),
        (with("mm", &format!(r#"{{{good}, "model": ""}}"#)), "`model`"),
        (with("mm", &format!(r#"{{{good}, "model": "{PASTED} x"}}"#)), "`model`"),
        (with("mm", &format!(r#"{{{good}, "model": 7}}"#)), "`model`"),
        (
            with("mm", &format!(r#"{{{good}, "secret": "{PASTED} x"}}"#)),
            "`secret`",
        ),
        (with("mm", &format!(r#"{{{good}, "secret": 7}}"#)), "`secret`"),
    ];
    for tier in ["fast", "balanced", "best"] {
        bad.push((with(tier, &format!("{{{good}}}")), "needs `model`"));
    }
    for wrong in [
        "h.example/v1",
        "http://h.example/v1",
        "https://H.example/v1",
        "https://h.example:443/v1",
        &format!("https://{PASTED}@h.example/v1"),
        &format!("https://h.example/v1?key={PASTED}"),
        &format!("https://h.example/v1#{PASTED}"),
        &format!("https://h.example/{PASTED} x"),
    ] {
        bad.push((with("mm", &url(wrong)), "`url`"));
    }
    for (models, says) in bad {
        let why = read(&models).expect_err(&models);
        assert!(why.contains(says), "{models}: {why}");
        assert!(!why.contains(PASTED), "{why}");
    }
    // a row is named where its key is a name
    let why = read(&with("mm", "{}")).expect_err("empty row");
    assert!(why.contains("`mm`"), "{why}");
}

#[test]
fn a_rows_secret_is_bound_to_its_urls_origin_alone() {
    let s = read_settings(
        r#"{"secrets": {"a_key": {"origin": "https://h.example", "env": "A_KEY"}},
            "models": {
              "fast": {"api": "chat", "url": "https://h.example/api/v1", "model": "m", "secret": "a_key"},
              "best": {"api": "chat", "url": "https://other.example/v1", "model": "m", "secret": "a_key"},
              "balanced": {"api": "chat", "url": "http://localhost:1/v1", "model": "m"},
              "mm": {"api": "chat", "url": "https://h.example/v1", "secret": "absent"}
            }}"#,
    )
    .expect("settings");
    let env = |_: &str| Some(KEY.to_string());
    let bound = |keys: &[&str]| {
        let rows: Vec<&Row> = keys.iter().map(|k| &s.models[*k]).collect();
        bind_models(&s.secrets, &rows, &env)
    };
    let ok = bound(&["fast", "balanced"]).expect("bound");
    assert_eq!(ok.value_for("a_key", "https://h.example"), Some(KEY));
    assert_eq!(ok.value_for("a_key", "https://other.example"), None);
    for (keys, parts) in [
        (["best"], ["`best`", "a_key", "https://other.example", "A_KEY"]),
        (["mm"], ["`mm`", "a_key", "https://h.example", "secrets"]),
    ] {
        let why = bound(&keys).expect_err("not bound");
        for part in parts {
            assert!(why.contains(part), "{part}: {why}");
        }
        assert!(!why.contains(KEY));
    }
    // it may be a key, pasted where its name goes
    assert!(!bound(&["mm"]).expect_err("not bound").contains("absent"));
    let why = bind_models(&s.secrets, &[&s.models["fast"]], &|_| None).expect_err("unset");
    assert!(why.contains("`fast`") && why.contains("A_KEY"), "{why}");
}

#[test]
fn what_two_bindings_hold_is_searched_for_together() {
    let s = read_settings(
        r#"{"secrets": {"a": {"origin": "https://a.example", "env": "A"}, "b": {"origin": "https://b.example", "env": "B"}},
            "models": {
              "fast": {"api": "chat", "url": "https://a.example/v1", "model": "m", "secret": "a"},
              "best": {"api": "chat", "url": "https://b.example/v1", "model": "m", "secret": "b"}
            }}"#,
    )
    .expect("settings");
    let env = |name: &str| Some(format!("value-of-{name}"));
    let mut all: Secrets = bind_models(&s.secrets, &[&s.models["fast"]], &env).expect("a");
    all.extend(bind_models(&s.secrets, &[&s.models["best"]], &env).expect("b"));
    assert!(all.found_in(b"..value-of-A..") && all.found_in(b"value-of-B"));
}

#[test]
fn a_row_reads_the_same_wherever_it_is_made() {
    let r = row(r#"{"api": "messages", "url": "http://[::1]:9/v1", "model": "m"}"#);
    assert_eq!((r.key.as_str(), r.origin.as_str()), ("best", "http://[::1]:9"));
}
