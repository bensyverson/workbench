//! A destination's `limit` (bench/HOST.md `[host.destination]`, `[host.limit]`): what the run's list covers, what a
//! place refuses, and the words a card names it by.

use wb_base::{Value, parse};
use wb_host::asker::{Reply, model_asker};
use wb_host::{Limit, holds_destination, request_problem, scope_texts, without_limit};
use wb_host::{Place, Stopped};

fn value(text: &str) -> Value {
    parse(text).expect("json")
}

fn api(limit: &str) -> Value {
    value(&format!(r#"{{"origin":"https://a.example","auth":"none"{limit}}}"#))
}

fn hour(n: u32) -> Value {
    api(&format!(r#","limit":{{"perHour":{n},"perDay":null}}"#))
}

fn model(limit: &str) -> Value {
    value(&format!(r#"{{"tier":"fast","search":false{limit}}}"#))
}

#[test]
fn a_destination_with_no_limit_field_is_one_with_no_limit() {
    for dest in [
        api(""),
        api(r#","limit":{}"#),
        api(r#","limit":{"perHour":null,"perDay":null}"#),
    ] {
        assert_eq!(Limit::of(&dest), Limit::default(), "{dest:?}");
        assert!(holds_destination(&[api("")], &dest), "{dest:?}");
        assert!(holds_destination(std::slice::from_ref(&dest), &api("")), "{dest:?}");
    }
}

#[test]
fn the_list_covers_a_tighter_limit_and_no_looser_one() {
    let list = [hour(20)];
    assert!(holds_destination(&list, &hour(20)));
    assert!(holds_destination(&list, &hour(3)));
    let both = api(r#","limit":{"perHour":20,"perDay":100}"#);
    assert!(holds_destination(&list, &both), "a limit added is tighter");
    assert!(!holds_destination(&list, &hour(21)), "raised");
    assert!(!holds_destination(&list, &api("")), "removed");
    assert!(
        !holds_destination(std::slice::from_ref(&both), &hour(20)),
        "the day's removed"
    );
    let swapped = api(r#","limit":{"perHour":null,"perDay":5}"#);
    assert!(!holds_destination(&list, &swapped), "the hour's removed, a day's added");
    assert!(holds_destination(&[api("")], &hour(1)));
}

#[test]
fn every_other_field_must_still_match_exactly() {
    let other = value(r#"{"origin":"https://b.example","auth":"none","limit":{"perHour":1,"perDay":null}}"#);
    assert!(!holds_destination(&[api("")], &other));
    let secret = value(r#"{"origin":"https://a.example","auth":{"bearer":{"key":{"name":"k"}}}}"#);
    assert!(!holds_destination(&[api("")], &secret));
    let best = value(r#"{"tier":"best","search":false,"limit":{"perHour":1,"perDay":null}}"#);
    assert!(!holds_destination(&[model("")], &best));
    assert!(holds_destination(
        &[model("")],
        &model(r#","limit":{"perHour":1,"perDay":null}"#)
    ));
}

#[test]
fn two_listed_limits_of_one_destination_each_cover() {
    assert!(holds_destination(&[hour(5), hour(50)], &hour(30)));
    assert!(!holds_destination(&[hour(5), hour(50)], &hour(51)));
}

#[test]
fn a_destination_without_its_limit_is_the_same_whatever_the_limit_was() {
    assert_eq!(without_limit(&hour(3)), without_limit(&api("")));
}

#[test]
fn a_fetch_whose_endpoint_limit_is_below_one_is_no_request() {
    for bad in [hour(0), api(r#","limit":{"perHour":null,"perDay":-1}"#)] {
        let request = Value::object([
            ("to", bad.clone()),
            ("path", Value::string("/")),
            ("method", Value::string("get")),
        ]);
        let why = request_problem(&request, &[api("")], 0).expect("refused");
        assert!(why.contains("a limit is at least 1"), "{why}");
    }
}

#[test]
fn an_ask_of_a_listed_model_under_a_tighter_limit_may_be_performed() {
    let request = |to: Value| {
        value(&format!(
            r#"{{"to":{},"messages":[{{"from":"user","text":"hi"}}]}}"#,
            wb_base::canonical(&to)
        ))
    };
    let tight = model(r#","limit":{"perHour":1,"perDay":null}"#);
    assert_eq!(wb_host::ask::problem(&request(tight.clone()), &[model("")]), None);
    assert!(wb_host::ask::problem(&request(model("")), &[tight]).is_some());
    let none = model(r#","limit":{"perHour":0,"perDay":null}"#);
    assert!(wb_host::ask::problem(&request(none), &[model("")]).is_some());
}

#[test]
fn the_words_of_a_destination_name_its_limits() {
    let texts: Vec<String> = scope_texts(&[
        api(r#","limit":{"perHour":20,"perDay":100}"#),
        model(r#","limit":{"perHour":20,"perDay":null}"#),
        value(r#"{"tier":"best","search":true,"limit":{"perHour":null,"perDay":5}}"#),
    ])
    .into_iter()
    .map(|(_, s)| s)
    .collect();
    assert_eq!(
        texts,
        [
            "https://a.example, at most 20 an hour and 100 a day",
            "best with search, at most 5 a day",
            "fast, at most 20 an hour",
        ]
    );
}

#[test]
fn sample_is_never_given_the_limit() {
    let request = value(
        r#"{"to":{"tier":"fast","search":false,"limit":{"perHour":7,"perDay":9}},"messages":[{"from":"user","text":"hi"}]}"#,
    );
    let asker = model_asker(Place::Artifact).expect("sample");
    let call = asker.call(&request, false);
    assert!(!call.contains("limit") && !call.contains("perHour"), "{call}");
}

#[test]
fn a_place_that_says_rate_limited_is_past_a_limit() {
    let request = value(r#"{"to":{"tier":"fast","search":false}}"#);
    let reply = model_asker(Place::Artifact)
        .expect("sample")
        .read(&request, r#"{"error":{"code":"rate_limited"}}"#);
    assert_eq!(reply, Reply::Refused(Stopped::Limited));
}
