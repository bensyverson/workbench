//! Where the settings are, and that a named file must be there.

use std::ffi::OsString;
use std::path::PathBuf;
use wb_live::{load, load_settings, settings_path};

fn env(pairs: &'static [(&str, &str)]) -> impl Fn(&str) -> Option<OsString> {
    move |name| pairs.iter().find(|(n, _)| *n == name).map(|(_, v)| OsString::from(v))
}

#[test]
fn the_file_is_under_the_config_folder() {
    let at = |e| settings_path(&e);
    let xdg = at(env(&[("XDG_CONFIG_HOME", "/c"), ("HOME", "/h")]));
    assert_eq!(xdg, Some(PathBuf::from("/c/wb/settings.json")));
    for vars in [&[("HOME", "/h")][..], &[("XDG_CONFIG_HOME", ""), ("HOME", "/h")]] {
        assert_eq!(
            settings_path(&env(vars)),
            Some(PathBuf::from("/h/.config/wb/settings.json"))
        );
    }
    // a relative folder would be the one the run is in, which is not the person's
    let rel = at(env(&[("XDG_CONFIG_HOME", "c"), ("HOME", "/h")]));
    assert_eq!(rel, Some(PathBuf::from("/h/.config/wb/settings.json")));
    assert_eq!(at(env(&[("HOME", "h")])), None);
    assert_eq!(at(env(&[])), None);
}

#[test]
fn a_default_file_that_is_not_there_holds_nothing_and_a_named_one_is_an_error() {
    let dir = std::env::temp_dir().join(format!("wb-live-settings-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("wb")).expect("folder");
    let none = |name: &str| (name == "XDG_CONFIG_HOME").then(|| dir.clone().into_os_string());
    assert!(load(None, &none).expect("no file").is_empty());
    assert!(load(Some(&dir.join("not-there.json")), &none).is_err());
    let text = r#"{"secrets": {"a": {"origin": "https://a.example", "env": "V"}}}"#;
    std::fs::write(dir.join("wb/settings.json"), text).expect("write");
    assert_eq!(load(None, &none).expect("read").len(), 1);
    std::fs::write(dir.join("wb/settings.json"), r#"{"other": 1}"#).expect("write");
    let why = load(None, &none).expect_err("unknown key");
    assert!(why.contains("settings.json") && why.contains("other"), "{why}");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn one_file_holds_the_secrets_and_the_models() {
    let dir = std::env::temp_dir().join(format!("wb-live-models-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("folder");
    let at = dir.join("s.json");
    let text = r#"{"secrets": {"a": {"origin": "https://a.example", "env": "V"}},
        "models": {"fast": {"api": "chat", "url": "https://a.example/v1", "model": "m-1", "secret": "a"}}}"#;
    std::fs::write(&at, text).expect("write");
    let none = |_: &str| None;
    let got = load_settings(Some(&at), &none).expect("read");
    assert_eq!((got.secrets.len(), got.models.len()), (1, 1));
    assert_eq!(load(Some(&at), &none).expect("read"), got.secrets);
    let _ = std::fs::remove_dir_all(dir);
}
