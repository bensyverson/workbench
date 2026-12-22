//! The mail desk (`examples/mail-desk/`): one tool that reads and one that writes. Headless, its response file stands in
//! for the mail server.

use crate::run_fetch::Dir;

const PROGRAM: &str = include_str!("../../../../examples/mail-desk/mail-desk.bench");
const ANSWERS: &str = include_str!("../../../../examples/mail-desk/answers.json");
const SCRIPT: &str = include_str!("../../../../examples/mail-desk/run.txt");

fn dir(name: &str) -> Dir {
    let d = Dir::new(&format!("mail-desk-{name}"));
    d.put("mail-desk.bench", PROGRAM);
    d.put("answers.json", ANSWERS);
    d
}

#[test]
fn the_script_searches_sends_and_shows_a_no_an_unknown_end_and_an_unreadable_answer() {
    let d = dir("script");
    d.ok(&["bench", "check", "mail-desk.bench"], "");
    d.ok(&["run", "mail-desk.bench", "--responses", "answers.json"], SCRIPT);
}

/// A failed send may have been done: the page says so, and never that it was not sent.
#[test]
fn a_send_whose_end_is_not_known_says_to_look_before_trying_again() {
    let d = dir("unsure");
    d.ok(
        &["run", "mail-desk.bench"],
        "respond to=calls outcome=failed why=interrupted\ncontrol name=to value=\"me@example.com\"\ncontrol name=mail\n\
         expect pane=desk has=\"It may have been sent\"\n",
    );
}

#[test]
fn a_search_that_finds_nothing_says_so() {
    let d = dir("nothing");
    d.ok(
        &["run", "mail-desk.bench"],
        "respond to=calls outcome=done text=\"{}\"\ncontrol name=search\nexpect pane=desk has=\"Nothing found\"\n",
    );
}
