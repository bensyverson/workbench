use wb_verbs::{Surface, Value, Verb, decode, parse_url, parse_url_with};

#[test]
fn a_url_is_the_scheme_a_verb_and_percent_decoded_arguments() {
    let c = parse_url("wb:set?param=fnumber&value=8", Surface::Link).unwrap();
    assert_eq!(c.verb, Verb::Set);
    assert_eq!(c.get("param"), Some("fnumber"));
    let c = parse_url(
        "wb:edit?file=a.bench&find=radius:%2083.6,&with=%22q%22%20%26%20%C3%A9",
        Surface::Link,
    )
    .unwrap();
    assert_eq!(c.get("find"), Some("radius: 83.6,"));
    assert_eq!(c.get("with"), Some("\"q\" & \u{e9}"));
    assert!(parse_url("WB:pause", Surface::Link).is_ok());
    assert!(parse_url("pause", Surface::Link).is_err());
}

#[test]
fn a_fence_reference_is_accepted_only_where_the_caller_allows_it() {
    let u = "wb:edit?file=a.bench&find=x&with=#grammar";
    let c = parse_url_with(u, Surface::Link, &["value", "find", "with"]).unwrap();
    assert_eq!(c.fence("with"), Some("grammar"));
    assert_eq!(c.get("with"), None);
    assert!(matches!(c.args[2].value, Value::Fence(_)));
    let c = parse_url_with("wb:edit?file=a.bench&find=x&with=%23grammar", Surface::Link, &["with"]).unwrap();
    assert_eq!(c.get("with"), Some("#grammar"));
    let e = parse_url_with("wb:open?name=#x", Surface::Link, &["value"]).unwrap_err();
    assert_eq!(e.code, "U013");
    assert!(e.message.contains("names a fence only for value="), "{}", e.message);
    assert!(e.message.contains("%23"), "{}", e.message);
    assert_eq!(parse_url(u, Surface::Link).unwrap_err().code, "U013");
}

#[test]
fn a_malformed_url_says_why() {
    for (t, why) in [
        ("wb:frobnicate", "unknown verb"),
        ("wb:set?param=a&path=b&value=1", "not both"),
        ("wb:set?value=1", "needs param= or path="),
        ("wb:open", "needs name="),
        ("wb:open?name=a&colour=b", "unknown argument"),
        ("wb:open?name=a&name=b", "twice"),
        ("wb:control?name=c", "one of value="),
        ("wb:control?name=c&index=1", "go together"),
        ("wb:open?name=%zz", "percent"),
        ("wb:open?name", "name=value"),
        ("wb:pause?x=1", "unknown argument"),
        ("wb:shot?file=a", "not a link verb"),
    ] {
        let e = parse_url(t, Surface::Link).unwrap_err();
        assert!(e.message.contains(why), "{t}: {}", e.message);
        assert!(!e.tip.is_empty(), "{t}");
    }
    assert_eq!(parse_url("wb:open?name=%zz", Surface::Link).unwrap_err().code, "U009");
}

#[test]
fn decoding_is_decode_uri_component() {
    assert_eq!(decode("a%20b+c%2Bd").unwrap(), "a b+c+d");
    assert_eq!(decode("%E2%82%AC").unwrap(), "\u{20ac}");
    assert!(decode("%E2%82").is_err(), "a cut sequence is malformed");
    assert!(decode("100%").is_err());
}

#[test]
fn a_url_prints_encoded_and_with_no_at() {
    let c = wb_verbs::Command::new(
        Verb::Edit,
        &[("file", "a.bench"), ("find", "a b&c=d#e%"), ("with", "\u{e9}")],
    )
    .unwrap();
    assert_eq!(c.to_url(), "wb:edit?file=a.bench&find=a%20b%26c%3Dd%23e%25&with=%C3%A9");
    assert_eq!(wb_verbs::Command::new(Verb::Pause, &[]).unwrap().to_url(), "wb:pause");
}
