//! Asking a model, headless (bench/HOST.md `[host.model]`, `[host.ask]`, `[host.headless]`, `[host.responses]`): an
//! `Ask` is refused unless `respond` or a response file answers it, and a record replays on both engines. Every case
//! runs the binary on temp folders.

use crate::run_fetch::{Dir, out, workbench};

/// An assistant that asks twice: the second ask carries the first answer. `kind` picks a request no place may perform.
const HELPER: &str = r#"bench 1
use host { Model, Tier, Ask, Answered, Message }
use view { Node, View, el, text }

let ai: Model = Model()
let deep: Model = Model(tier: .best, search: true)

record Go { q: String = "", kind: int = 0 }
record State { history: [Message max 32] = [], turns: int = 0, said: String = "" }
pub builder Helper { x: int = 0 }
pub language Helper {
  fn init(p: Helper) -> State { return State() }
  fn step(st: inout State, p: Helper, go: [Go max 4], asks: inout [Ask max 4], got: [Answered max 4]) {
    for g in go {
      if g.kind == 1 {
        asks.push(Ask(to: ai, messages: []))
      } else if g.kind == 2 {
        asks.push(Ask(to: ai, messages: [.(from: .user, text: "a"), .(from: .assistant, text: "b")]))
      } else if g.kind == 3 {
        var big = "0123456789abcdef"
        for i in 0 ..< 15 { big = big + big }
        asks.push(Ask(to: ai, messages: [.(from: .user, text: big)]))
      } else if g.kind == 4 {
        asks.push(Ask(to: deep, messages: [.(from: .user, text: g.q)], tag: "deep"))
      } else {
        st.history.push(Message(from: .user, text: g.q))
        asks.push(Ask(to: ai, system: "Be brief.", messages: st.history, tag: "chat"))
      }
    }
    for a in got {
      match a {
        .done(request, answer) => {
          st.said = "done {answer.tier} {answer.truncated} " + answer.text
          st.turns += 1
          if st.turns == 1 && request.tag == "chat" {
            st.history.push(Message(from: .assistant, text: answer.text))
            st.history.push(Message(from: .user, text: "Say more."))
            asks.push(Ask(to: ai, system: "Be brief.", messages: st.history, tag: "chat"))
          }
        }
        .refused(request, why) => st.said = "refused {why}"
        .failed(request, why) => st.said = "failed " + why
      }
    }
  }
  fn text(st: State, p: Helper) -> String { return st.said }
}
pub let helper = Helper()

pub ui Helper {
  /// Ask
  control go = .record
  /// Board
  fn board(st: State, p: Helper, v: View) -> Node { return el(.div, .(), [text(st.said)]) }
}
"#;

/// A document classifier: one ask a document, a JSON label back.
const SORTER: &str = r#"bench 1
use host { Model, Ask, Answered }
use json { parse, Json }
use view { Node, View, el, text }

let ai: Model = Model(tier: .fast)

record Doc { id: String = "", body: String = "" }
record State { said: String = "" }
pub builder Sorter { x: int = 0 }
pub language Sorter {
  fn init(p: Sorter) -> State { return State() }
  fn step(st: inout State, p: Sorter, doc: [Doc max 4], asks: inout [Ask max 4], got: [Answered max 4]) {
    for d in doc {
      asks.push(Ask(to: ai, system: "Label it.", messages: [.(from: .user, text: d.body)], format: .json, tag: d.id))
    }
    for a in got {
      match a {
        .done(request, answer) => st.said = st.said + "|" + request.tag + "=" + answer.text
        .refused(request, why) => st.said = st.said + "|refused {why}"
        .failed(request, why) => st.said = st.said + "|failed " + why
      }
    }
  }
  fn text(st: State, p: Sorter) -> String { return st.said }
}
pub let sorter = Sorter()

pub ui Sorter {
  /// Sort
  control doc = .record
  /// Board
  fn board(st: State, p: Sorter, v: View) -> Node { return el(.div, .(), [text(st.said)]) }
}
"#;

/// A Program whose model can be made better while it plays.
const UPGRADES: &str = r#"bench 1
use host { Model, Tier, Ask, Answered }
use view { Node, View, el, text }

pub builder Grow { x: int = 0 }

fn chosen(n: int) -> Model {
  if n > 0 { return Model(tier: .best, search: true) }
  return Model(tier: .fast)
}

record Go { n: int = 0 }
record State { said: String = "" }
pub language Grow {
  fn init(p: Grow) -> State { return State() }
  fn step(st: inout State, p: Grow, go: [Go max 4], asks: inout [Ask max 4], got: [Answered max 4]) {
    for g in go { asks.push(Ask(to: ai, messages: [.(from: .user, text: "hi")])) }
    for a in got {
      st.said = match a {
        .done(request, answer) => "done " + answer.text
        .refused(request, why) => "refused {why}"
        .failed(request, why) => "failed " + why
      }
    }
  }
  fn text(st: State, p: Grow) -> String { return st.said }
}
let deep = param(0, in: 0...1)
let ai: Model = chosen(deep.value)
pub let grow = Grow()

pub ui Grow {
  /// Ask
  control go = .record
  /// Board
  fn board(st: State, p: Grow, v: View) -> Node { return el(.div, .(), [text(st.said)]) }
}
"#;

fn dir(name: &str) -> Dir {
    let d = Dir::new(&format!("ask-{name}"));
    d.put("helper.bench", HELPER);
    d.put("sorter.bench", SORTER);
    d
}

const TWO_TURNS: &str = r#"[
  {"request": "ask", "tier": "balanced", "contains": "Say more.", "outcome": "done", "text": "Because of the tilt.", "truncated": true},
  {"request": "ask", "contains": "Why winter?", "tag": "chat", "outcome": "done", "text": "Less sun."}
]"#;

const TURNS: &str =
    "control name=go q=\"Why winter?\"\nexpect text=helper value=\"done balanced true Because of the tilt.\"\n";

#[test]
fn a_program_pushing_an_ask_checks_and_with_no_answer_it_is_refused() {
    let d = dir("refused");
    d.ok(&["bench", "check", "helper.bench"], "");
    let o = d.ok(
        &["run", "helper.bench"],
        "control name=go q=hi\nexpect text=helper value=\"refused notOffered\"\n",
    );
    assert!(
        o.contains("effect asks Ask(to: Model(tier: .balanced), system: \"Be brief.\""),
        "{o}"
    );
}

#[test]
fn wb_check_names_every_model_that_can_be_asked() {
    let d = dir("check");
    workbench(&d, "helper", HELPER, "Helper");
    let o = d.ok(&["check", "bench.bench"], "");
    assert!(
        o.contains("uses: host.model balanced, host.model best with search\n"),
        "{o}"
    );
    let o = d.ok(&["check", "bench.bench", "--json"], "");
    assert!(
        o.contains("\"host.model\":[{\"search\":false,\"tier\":\"balanced\"},{\"search\":true,\"tier\":\"best\"}]"),
        "{o}"
    );
}

#[test]
fn a_two_turn_loop_from_canned_answers_replays_on_both_engines_and_is_a_response_file() {
    let d = dir("loop");
    d.put("turns.json", TWO_TURNS);
    let script = format!("{TURNS}record file=rec.json\n");
    let o = d.ok(&["run", "helper.bench", "--responses", "turns.json"], &script);
    // the second ask carries the first answer
    assert!(o.contains(".assistant: \"Less sun.\""), "{o}");
    d.ok(&["bench", "play", "helper.bench", "--replay", "rec.json"], "");
    d.ok(
        &["bench", "play", "helper.bench", "--replay", "rec.json", "--engine", "c"],
        "",
    );
    d.ok(
        &[
            "bench",
            "play",
            "helper.bench",
            "--replay",
            "rec.json",
            "--engine",
            "wasm",
        ],
        "",
    );
    d.ok(
        &["run", "helper.bench", "--responses", "turns.json", "--engine", "c"],
        &script.replace("rec.json", "c.json"),
    );
    d.ok(&["bench", "play", "helper.bench", "--replay", "c.json"], "");
    d.ok(&["run", "helper.bench", "--responses", "rec.json"], TURNS);
}

#[test]
fn respond_answers_the_next_ask_on_a_port() {
    let d = dir("respond");
    d.ok(
        &["run", "helper.bench"],
        "respond to=asks outcome=done text=\"one\"\nrespond to=asks outcome=done text=\"two\" truncated=true\n\
         control name=go q=hi\nexpect text=helper value=\"done balanced true two\"\n\
         respond to=asks outcome=refused why=declined\ncontrol name=go q=hi\n\
         expect text=helper value=\"refused declined\"\n\
         respond to=asks outcome=failed why=\"rate_limited\"\ncontrol name=go q=hi\n\
         expect text=helper value=\"failed rate_limited\"\n\
         respond to=asks outcome=done text=deep\ncontrol name=go q=hi kind=4\n\
         expect text=helper value=\"done best false deep\"\n",
    );
}

#[test]
fn respond_takes_an_answer_for_an_ask_and_a_response_for_a_fetch_and_neither_for_the_other() {
    let d = dir("respond-mixed");
    for (file, line) in [
        ("helper.bench", "respond to=asks outcome=done"),
        ("helper.bench", "respond to=asks outcome=done status=200"),
        ("helper.bench", "respond to=asks outcome=done text=x body=eur.txt"),
        ("rates.bench", "respond to=asks outcome=done text=x"),
        ("rates.bench", "respond to=asks outcome=done truncated=true"),
    ] {
        let o = d.wb(&["run", file], &format!("{line}\n"));
        assert_eq!(o.status.code(), Some(1), "{line}: {}", out(&o));
    }
}

#[test]
fn a_request_no_place_may_perform_fails_or_is_too_large_and_no_row_answers_it() {
    let d = dir("bad");
    d.put("any.json", r#"[{"request": "ask", "outcome": "done", "text": "yes"}]"#);
    d.ok(
        &["run", "helper.bench", "--responses", "any.json"],
        "control name=go kind=1\nexpect text=helper value=\"failed an ask has no messages: push at least one, the last from `.user`\"\n\
         control name=go kind=2\nexpect text=helper value=\"failed the last message of an ask is from `.user`\"\n\
         control name=go kind=3\nexpect text=helper value=\"refused tooLarge\"\n\
         control name=go kind=4 q=x\nexpect text=helper value=\"done best false yes\"\n",
    );
}

#[test]
fn a_row_for_an_ask_answers_no_fetch_and_a_row_for_a_fetch_no_ask() {
    let d = dir("mixed");
    d.put("asks.json", r#"[{"request": "ask", "outcome": "done", "text": "yes"}]"#);
    d.put(
        "fetches.json",
        r#"[{"request": "fetch", "outcome": "done", "status": 200}]"#,
    );
    let o = d.wb(
        &["run", "rates.bench", "--responses", "asks.json"],
        "control name=go code=eur\n",
    );
    assert_eq!(o.status.code(), Some(1), "{}", out(&o));
    assert!(
        out(&o).contains("no row of the response file answers Fetch("),
        "{}",
        out(&o)
    );
    let o = d.wb(
        &["run", "helper.bench", "--responses", "fetches.json"],
        "control name=go q=hi\n",
    );
    assert_eq!(o.status.code(), Some(1), "{}", out(&o));
    assert!(
        out(&o).contains("no row of the response file answers Ask("),
        "{}",
        out(&o)
    );
}

#[test]
fn a_row_matches_by_tier_words_and_tag_and_is_used_once() {
    let d = dir("match");
    for row in [r#""tier": "fast""#, r#""contains": "nowhere""#, r#""tag": "other""#] {
        d.put(
            "m.json",
            &format!(r#"[{{"request": "ask", {row}, "outcome": "done", "text": "no"}}]"#),
        );
        let o = d.wb(
            &["run", "helper.bench", "--responses", "m.json"],
            "control name=go q=hi\n",
        );
        assert_eq!(o.status.code(), Some(1), "{row}: {}", out(&o));
    }
    // words in `system` match too
    d.put(
        "m.json",
        r#"[{"request": "ask", "contains": "Be brief", "outcome": "done", "text": "ok"}]"#,
    );
    let o = d.wb(
        &["run", "helper.bench", "--responses", "m.json"],
        "control name=go q=hi\n",
    );
    // one row: the second turn finds none
    assert_eq!(o.status.code(), Some(1), "{}", out(&o));
    assert!(out(&o).contains("answer: Answer(text: \"ok\""), "{}", out(&o));
}

#[test]
fn an_ask_row_that_does_not_read_is_refused_before_anything_runs() {
    let d = dir("badrow");
    for bad in [
        r#"{"request": "ask", "outcome": "done"}"#,
        r#"{"request": "ask", "outcome": "done", "text": "x", "status": 200}"#,
        r#"{"request": "ask", "outcome": "done", "text": "x", "truncated": "yes"}"#,
        r#"{"request": "ask", "tier": "huge", "outcome": "done", "text": "x"}"#,
        r#"{"request": "ask", "to": "https://a.example", "outcome": "done", "text": "x"}"#,
        r#"{"request": "fetch", "contains": "x", "outcome": "done", "status": 200}"#,
    ] {
        d.put("bad.json", &format!("[{bad}]"));
        let o = d.wb(&["run", "helper.bench", "--responses", "bad.json"], "");
        assert_eq!(o.status.code(), Some(4), "{bad}: {}", out(&o));
    }
}

#[test]
fn a_classifier_reads_a_json_label_out_of_each_reply() {
    let d = dir("sort");
    d.put(
        "labels.json",
        r#"[
  {"request": "ask", "tag": "a", "outcome": "done", "text": "Sure:\n```json\n{\"label\":\"bill\"}\n```"},
  {"request": "ask", "tag": "b", "outcome": "done", "text": "no idea"}
]"#,
    );
    d.ok(
        &["run", "sorter.bench", "--responses", "labels.json"],
        "control name=doc id=a body=rent\ncontrol name=doc id=b body=hello\n\
         expect text=sorter value=\"|a={\\\"label\\\":\\\"bill\\\"}|b=no idea\"\n",
    );
}

#[test]
fn a_model_the_run_did_not_open_with_is_not_asked_even_after_the_param_changes() {
    let d = dir("upgrade");
    d.put("grow.bench", UPGRADES);
    d.ok(&["bench", "check", "grow.bench"], "");
    d.ok(
        &["run", "grow.bench"],
        "respond to=asks outcome=done text=ok\ncontrol name=go\nexpect text=grow value=\"done ok\"\n\
         set param=deep value=1\nrespond to=asks outcome=done text=ok\ncontrol name=go\n\
         expect text=grow has=\"failed `to` is none of the models\"\n",
    );
}

#[test]
fn a_denied_model_refuses_whatever_the_file_answers() {
    let d = dir("deny");
    d.put("turns.json", TWO_TURNS);
    d.ok(
        &[
            "run",
            "helper.bench",
            "--responses",
            "turns.json",
            "--deny",
            "host.model",
        ],
        "control name=go q=\"Why winter?\"\nexpect text=helper value=\"refused notOffered\"\n",
    );
}

#[test]
fn a_record_that_leaves_out_a_default_field_of_a_request_answers_the_same_request() {
    let d = dir("cut");
    let fetch = "control name=go code=eur\n";
    d.ok(
        &["run", "rates.bench", "--responses", "answers.json"],
        &format!("{fetch}record file=fetch.json\n"),
    );
    let ask = "respond to=asks outcome=done text=hello\ncontrol name=go q=hi kind=4\n";
    d.ok(&["run", "helper.bench"], &format!("{ask}record file=ask.json\n"));
    for (from, to, cuts, file, script, said) in [
        (
            "fetch.json",
            "fetch-cut.json",
            &["\"method\":\"get\",", "\"headers\":[],", ",\"want\":[]"][..],
            "rates.bench",
            "control name=go code=eur\nexpect text=rates value=\"done 200 1.07\"\n",
            "body",
        ),
        (
            "ask.json",
            "ask-cut.json",
            &["\"system\":\"\",", "\"format\":\"text\","][..],
            "helper.bench",
            "control name=go q=hi kind=4\nexpect text=helper value=\"done best false hello\"\n",
            "messages",
        ),
    ] {
        let mut record = d.read(from);
        assert!(record.contains(said), "{record}");
        for cut in cuts {
            assert!(record.contains(cut), "{cut}: {record}");
            record = record.replace(cut, "");
        }
        d.put(to, &record);
        d.ok(&["run", file, "--responses", to], script);
    }
}

/// Each answer to a first ask brings one more: a long queue that does end.
#[test]
fn a_long_queue_whose_answers_each_ask_once_more_drains() {
    let d = dir("stages");
    let twice = r#"bench 1
use host { Model, Ask, Answered }
use view { Node, View, el, text }

let ai: Model = Model()

record Go { n: int = 0 }
record State { done: int = 0 }
pub builder Twice { x: int = 0 }
pub language Twice {
  fn init(p: Twice) -> State { return State() }
  fn step(st: inout State, p: Twice, go: [Go max 4], asks: inout [Ask max 800], got: [Answered max 800]) {
    for g in go {
      for i in 0 ..< g.n { asks.push(Ask(to: ai, messages: [.(from: .user, text: "doc {i}")], tag: "first")) }
    }
    for a in got {
      match a {
        .done(request, answer) => {
          st.done += 1
          if request.tag == "first" { asks.push(Ask(to: ai, messages: request.messages, tag: "check")) }
        }
        .refused(request, why) => {}
        .failed(request, why) => {}
      }
    }
  }
  fn text(st: State, p: Twice) -> String { return "{st.done}" }
}
pub let twice = Twice()

pub ui Twice {
  /// Sort
  control go = .record
  /// Board
  fn board(st: State, p: Twice, v: View) -> Node { return el(.div, .(), [text("{st.done}")]) }
}
"#;
    d.put("twice.bench", twice);
    let row = r#"{"request": "ask", "outcome": "done", "text": "ok"}"#;
    d.put("rows.json", &format!("[{}]", vec![row; 1400].join(",")));
    let o = d.ok(
        &["run", "twice.bench", "--responses", "rows.json"],
        "control name=go n=700\n",
    );
    assert_eq!(o.matches("input got .done").count(), 1400);
}

/// The shape the guide gives for a chat that outgrows `messages`: drop the oldest before each push.
#[test]
fn a_chat_past_the_most_messages_drops_its_oldest_and_goes_on() {
    let d = dir("long-chat");
    let chat = HELPER
        .replace(
            "st.history.push(Message(from: .user, text: g.q))",
            "for i in 0 ..< 40 {\n          if st.history.count == 32 { st.history.removeFirst() }\n          \
             st.history.push(Message(from: .assistant, text: \"old {i}\"))\n        }\n        \
             if st.history.count == 32 { st.history.removeFirst() }\n        \
             st.history.push(Message(from: .user, text: g.q))",
        )
        .replace("if st.turns == 1 &&", "if st.turns == 0 &&");
    d.put("chat.bench", &chat);
    d.ok(
        &["run", "chat.bench"],
        "respond to=asks outcome=done text=ok\ncontrol name=go q=hi\n\
         expect text=helper value=\"done balanced false ok\"\n",
    );
}
