//! Who answers asks in a place (bench/HOST.md `[host.ask]`).

use wb_base::parse;
use wb_host::ask::AnsweredBy;
use wb_host::asker::{Reply, model_asker};
use wb_host::{Place, Stopped};

#[test]
fn an_artifact_alone_has_an_asker_of_its_own() {
    assert!(model_asker(Place::Artifact).is_some());
    assert!(model_asker(Place::Page).is_none());
    assert!(model_asker(Place::Headless).is_none());
}

#[test]
fn sample_refuses_only_a_model_that_must_not_fall_back_and_answers_by_the_tier() {
    let asker = model_asker(Place::Artifact).expect("sample");
    let request =
        |to: &str| parse(&format!(r#"{{"to":{to},"messages":[{{"from":"user","text":"hi"}}]}}"#)).expect("JSON");
    let plain = request(r#"{"tier":"fast","search":false}"#);
    let falls = request(r#"{"tier":"fast","search":false,"prefer":"near","fallback":"tier"}"#);
    let only = request(r#"{"tier":"fast","search":false,"prefer":"near","fallback":"refuse"}"#);
    assert_eq!(asker.refused(&plain), None);
    assert_eq!(asker.refused(&falls), None);
    assert_eq!(asker.refused(&only), Some(Stopped::NotOffered));
    assert_eq!(asker.call(&falls, false), asker.call(&plain, false));
    let Reply::Answered(answer) = asker.read(&falls, r#"{"result":{"text":"yo"}}"#) else {
        panic!("answered");
    };
    assert_eq!((answer.by, answer.model.as_str()), (AnsweredBy::Tier, ""));
}
