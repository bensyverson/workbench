//! The triage assistant (`examples/triage/`): a pasted message is sorted and a reply drafted by a model. Headless, its
//! response file stands in for the model.

use crate::run_fetch::{Dir, out};

const PROGRAM: &str = include_str!("../../../../examples/triage/triage.bench");
const ANSWERS: &str = include_str!("../../../../examples/triage/answers.json");
const SCRIPT: &str = include_str!("../../../../examples/triage/run.txt");

fn dir(name: &str) -> Dir {
    let d = Dir::new(&format!("triage-{name}"));
    d.put("triage.bench", PROGRAM);
    d.put("answers.json", ANSWERS);
    d
}

#[test]
fn the_script_sorts_a_message_and_shows_a_refusal_a_failure_and_an_unreadable_reply() {
    let d = dir("script");
    d.ok(&["bench", "check", "triage.bench"], "");
    let o = d.ok(&["run", "triage.bench", "--responses", "answers.json"], SCRIPT);
    assert!(o.contains("effect asks Ask(to: Model(tier: .balanced)"), "{o}");
}

#[test]
fn with_no_answer_the_ask_is_refused_and_says_so() {
    let d = dir("refused");
    let o = d.wb(
        &["run", "triage.bench"],
        "control name=write value=\"Where is my order?\"\ncontrol name=go\nexpect state=phase value=refused\n",
    );
    // nothing answers the ask, so the run says so and exits 1; every command before that ran
    assert!(out(&o).contains("3 ok, 0 failed"), "{}", out(&o));
}

#[test]
fn a_changed_message_clears_the_result_of_the_old_one() {
    let d = dir("changed");
    d.ok(
        &["run", "triage.bench", "--responses", "answers.json"],
        "control name=write value=\"I was charged twice\"\ncontrol name=go\nexpect state=phase value=sorted\n\
         control name=write value=\"Where is my order?\"\nexpect state=phase value=ready\n",
    );
}

#[test]
fn a_category_or_an_urgency_the_instructions_do_not_name_is_unreadable() {
    let d = dir("unknown");
    for (category, urgency, phase) in [
        ("bug", "low", "sorted"),
        ("banana", "low", "unreadable"),
        ("bug", "soon", "unreadable"),
    ] {
        let reply = format!(r#"{{\"category\": \"{category}\", \"urgency\": \"{urgency}\", \"reply\": \"Hello\"}}"#);
        d.ok(
            &["run", "triage.bench"],
            &format!(
                "respond to=asks outcome=done text=\"{reply}\"\ncontrol name=write value=\"It broke\"\n\
                 control name=go\nexpect state=phase value={phase}\n"
            ),
        );
    }
}

/// The first person to try the page took the draft for a summary (2026-12-22): each part of the result says what it is.
#[test]
fn each_part_of_the_result_is_labeled_and_a_message_that_needs_no_reply_says_so() {
    let d = dir("labels");
    let answer = |reply: &str| {
        format!(
            r#"respond to=asks outcome=done text="{{\"category\": \"other\", \"urgency\": \"low\", \"reply\": \"{reply}\"}}""#
        )
    };
    d.ok(
        &["run", "triage.bench"],
        &format!(
            "expect pane=desk has=\"one message\"\n{}\ncontrol name=write value=\"Our spring news\"\ncontrol name=go\n\
             expect state=phase value=sorted\nexpect pane=desk has=\"About: other\"\nexpect pane=desk has=\"Urgency: low\"\n\
             expect pane=desk has=\"No reply needed\"\n{}\ncontrol name=go\n\
             expect pane=desk has=\"Draft reply to the sender\"\nexpect pane=desk has=\"Thank you\"\nexpect pane=desk lacks=\"No reply needed\"\n",
            answer(""),
            answer("Thank you")
        ),
    );
}
