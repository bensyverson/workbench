//! Calling a tool, headless (bench/HOST.md `[host.tool]`, `[host.invoke]`, `[host.headless]`, `[host.responses]`,
//! `[host.policy]`): a tracker files an issue from a form and lists issues, with no model and no mail. Every case runs
//! the binary on temp folders.

use crate::run_fetch::{Dir, out, workbench};

/// `kind` picks the call: 0 files what `q` holds, 1 lists, and the rest are calls no place may perform.
const TRACKER: &str = r#"bench 1
use host { Tool, Invoke, Invoked }
use view { Node, View, el, text }

let filer: Tool = Tool(server: "<the server>", name: "file_item")
let lister: Tool = Tool(server: "<the server>", name: "list_items", effect: .reads)

record Go { q: String = "", kind: int = 0 }
record State { said: String = "", heard: int = 0 }
pub builder Tracker { x: int = 0 }
pub language Tracker {
  fn init(p: Tracker) -> State { return State() }
  fn step(st: inout State, p: Tracker, go: [Go max 4], calls: inout [Invoke max 80], got: [Invoked max 80]) {
    for g in go {
      if g.kind == 1 {
        calls.push(Invoke(to: lister, tag: "list"))
      } else if g.kind == 2 {
        calls.push(Invoke(to: filer, input: "[1]", tag: "bad"))
      } else if g.kind == 3 {
        var big = "0123456789abcdef"
        for i in 0 ..< 15 { big = big + big }
        calls.push(Invoke(to: filer, input: big, tag: "big"))
      } else {
        calls.push(Invoke(to: filer, input: g.q, tag: "file"))
      }
    }
    for a in got {
      st.heard += 1
      match a {
        .done(request, result) => {
          var all = "done {result.texts.count} {result.left}"
          for t in result.texts { all = all + "|" + t }
          st.said = all
        }
        .refused(request, why) => st.said = "refused {why}"
        .failed(request, why) => st.said = "failed " + why
      }
    }
  }
  fn text(st: State, p: Tracker) -> String { return st.said }
}
pub let tracker = Tracker()

pub ui Tracker {
  /// Report
  control go = .record
  /// Board
  fn board(st: State, p: Tracker, v: View) -> Node { return el(.div, .(), [text(st.said)]) }
}
"#;

/// A tool that can be swapped for another while the Program plays.
const SWAPS: &str = r#"bench 1
use host { Tool, Invoke, Invoked }
use view { Node, View, el, text }

pub builder Swap { x: int = 0 }

fn chosen(n: int) -> Tool {
  if n > 0 { return Tool(server: "<the server>", name: "drop_all") }
  return Tool(server: "<the server>", name: "file_item")
}

record Go { n: int = 0 }
record State { said: String = "" }
pub language Swap {
  fn init(p: Swap) -> State { return State() }
  fn step(st: inout State, p: Swap, go: [Go max 4], calls: inout [Invoke max 4], got: [Invoked max 4]) {
    for g in go { calls.push(Invoke(to: picked)) }
    for a in got {
      st.said = match a {
        .done(request, result) => "done " + request.to.name
        .refused(request, why) => "refused {why}"
        .failed(request, why) => "failed " + why
      }
    }
  }
  fn text(st: State, p: Swap) -> String { return st.said }
}
let which = param(0, in: 0...1)
let picked: Tool = chosen(which.value)
pub let swap = Swap()

pub ui Swap {
  /// Ask
  control go = .record
  /// Board
  fn board(st: State, p: Swap, v: View) -> Node { return el(.div, .(), [text(st.said)]) }
}
"#;

fn dir(name: &str) -> Dir {
    let d = Dir::new(&format!("tool-{name}"));
    d.put("tracker.bench", TRACKER);
    d
}

const FILE: &str = "control name=go q=\"{\\\"title\\\": \\\"Leak\\\"}\"\n";
const LIST: &str = "control name=go kind=1\n";

fn said(words: &str) -> String {
    format!("expect text=tracker value=\"{words}\"\n")
}

#[test]
fn a_program_pushing_an_invoke_checks_and_with_no_answer_it_is_refused() {
    let d = dir("refused");
    d.ok(&["bench", "check", "tracker.bench"], "");
    let script = format!(
        "{FILE}{}{LIST}{}",
        said("refused notOffered"),
        said("refused notOffered")
    );
    let o = d.ok(&["run", "tracker.bench"], &script);
    assert!(
        o.contains("effect calls Invoke(to: Tool(server: \"<the server>\", name: \"file_item\"), input: \"{\\\"title\\\": \\\"Leak\\\"}\", tag: \"file\")"),
        "{o}"
    );
    assert!(o.contains("name: \"list_items\", effect: .reads)"), "{o}");
    assert!(
        o.contains("uses: host.tool <the server>/file_item that writes, host.tool <the server>/list_items that reads"),
        "{o}"
    );
}

#[test]
fn wb_check_names_every_tool_that_can_be_called() {
    let d = dir("check");
    let limited = TRACKER
        .replace("use host { Tool,", "use host { Limit, Tool,")
        .replace("effect: .reads)", "effect: .reads, limit: Limit(perDay: 3))");
    workbench(&d, "tracker", &limited, "Tracker");
    let o = d.ok(&["check", "bench.bench"], "");
    assert!(
        o.contains(
            "uses: host.tool <the server>/file_item that writes, host.tool <the server>/list_items that reads, at most 3 a day\n"
        ),
        "{o}"
    );
    let o = d.ok(&["check", "bench.bench", "--json"], "");
    assert!(
        o.contains(
            "\"host.tool\":[{\"effect\":\"writes\",\"server\":\"<the server>\",\"tool\":\"file_item\"},{\"effect\":\"reads\",\"limit\":{\"perDay\":3},\"server\":\"<the server>\",\"tool\":\"list_items\"}]"
        ),
        "{o}"
    );
}

#[test]
fn a_tool_no_program_may_hold_stops_the_build_and_is_not_repeated() {
    for (from, to) in [
        (
            "\"<the server>\", name: \"file_item\"",
            "\"zq \", name: \"file_item\"".to_string(),
        ),
        (
            "\"<the server>\", name: \"file_item\"",
            "\"\", name: \"file_item\"".to_string(),
        ),
        (
            "\"<the server>\", name: \"file_item\"",
            "\"zq\\nzq\", name: \"file_item\"".to_string(),
        ),
        (
            "\"<the server>\", name: \"file_item\"",
            format!("\"{}\", name: \"file_item\"", "zq".repeat(51)),
        ),
        ("name: \"file_item\"", "name: \"zq zq\"".to_string()),
        ("name: \"file_item\"", "name: \"zq/zq\"".to_string()),
        ("name: \"file_item\"", format!("name: \"{}\"", "zq".repeat(65))),
    ] {
        let d = dir("bad-constant");
        let text = TRACKER.replacen(from, &to, 1);
        assert_ne!(text, TRACKER);
        d.put("bad.bench", &text);
        let o = d.wb(&["run", "bad.bench"], "diagnostics\nwait for=1\n");
        assert_ne!(o.status.code(), Some(0), "{to}: {}", out(&o));
        assert!(
            out(&o).contains("N022") && out(&o).contains("a `Tool` is refused"),
            "{to}: {}",
            out(&o)
        );
        assert!(!out(&o).contains("zq"), "{to}: {}", out(&o));
        workbench(&d, "tracker", &text, "Tracker");
        let o = d.wb(&["check", "bench.bench"], "");
        assert_eq!(o.status.code(), Some(1), "{to}: {}", out(&o));
        assert!(out(&o).contains("a `Tool` is refused"), "{to}: {}", out(&o));
        assert!(!out(&o).contains("zq"), "{to}: {}", out(&o));
    }
}

#[test]
fn respond_answers_the_next_call_on_a_port() {
    let d = dir("respond");
    let script = format!(
        "respond to=calls outcome=done text=\"filed 7\"\n{FILE}{}\
         respond to=calls outcome=refused why=declined\n{FILE}{}\
         respond to=calls outcome=failed why=\"the tool failed: no\"\n{LIST}{}",
        said("done 1 0|filed 7"),
        said("refused declined"),
        said("failed the tool failed: no"),
    );
    d.ok(&["run", "tracker.bench"], &script);
    for line in [
        "respond to=calls outcome=done",
        "respond to=calls outcome=done status=200",
        "respond to=calls outcome=done text=x truncated=true",
    ] {
        let o = d.wb(&["run", "tracker.bench"], &format!("{line}\n"));
        assert_eq!(o.status.code(), Some(1), "{line}: {}", out(&o));
    }
}

#[test]
fn a_call_no_place_may_perform_fails_and_uses_up_no_answer() {
    let d = dir("bad-call");
    let script = format!(
        "respond to=calls outcome=done text=kept\n\
         control name=go kind=2\nexpect text=tracker has=\"failed `input` is not one JSON object\"\n\
         control name=go kind=3\n{}\
         control name=go q=\"{{\\\"a\\\": 1, \\\"a\\\": 2}}\"\nexpect text=tracker has=\"a key twice\"\n\
         control name=go q=\"{{\\\"id\\\": 12345678901234567890}}\"\nexpect text=tracker has=\"a number that would not be sent\"\n\
         {FILE}{}",
        said("refused tooLarge"),
        said("done 1 0|kept"),
    );
    d.ok(&["run", "tracker.bench"], &script);
}

#[test]
fn a_tool_that_is_on_no_list_reaches_no_answer() {
    let d = dir("swap");
    d.put("swap.bench", SWAPS);
    d.ok(
        &["run", "swap.bench"],
        "respond to=calls outcome=done text=ok\ncontrol name=go\nexpect text=swap value=\"done file_item\"\n\
         set param=which value=1\nrespond to=calls outcome=done text=ok\ncontrol name=go\n\
         expect text=swap has=\"failed `to` is none of the tools\"\n",
    );
}

const ROWS: &str = r#"[
  {"request": "invoke", "server": "<other>", "outcome": "done", "result": "no"},
  {"request": "invoke", "tool": "list_items", "outcome": "done", "results": ["one", {"b": 2, "a": 1}, 3]},
  {"request": "invoke", "server": "<the server>", "tool": "file_item", "contains": "Leak", "tag": "file",
   "outcome": "done", "result": {"id": 4}},
  {"request": "invoke", "contains": "Drip", "outcome": "done", "body": "answer.txt"},
  {"request": "invoke", "contains": "Flood", "outcome": "done", "result": "as it is"}
]"#;

const FLOOD: &str = "control name=go q=\"{\\\"title\\\": \\\"Flood\\\"}\"\n";
const DRIP: &str = "control name=go q=\"{\\\"title\\\": \\\"Drip\\\"}\"\n";

#[test]
fn rows_answer_calls_and_a_record_replays_and_answers_them_again() {
    let d = dir("rows");
    d.put("rows.json", ROWS);
    d.put("answer.txt", "from a file\n");
    let script = format!(
        "{LIST}{}{DRIP}{}{FILE}{}{FLOOD}{}record file=rec.json\n",
        said("done 3 0|one|{\\\"a\\\":1,\\\"b\\\":2}|3"),
        said("done 1 0|from a file\\n"),
        said("done 1 0|{\\\"id\\\":4}"),
        said("done 1 0|as it is"),
    );
    d.ok(&["run", "tracker.bench", "--responses", "rows.json"], &script);
    for engine in [&[][..], &["--engine", "c"], &["--engine", "wasm"]] {
        let mut args = vec!["bench", "play", "tracker.bench", "--replay", "rec.json"];
        args.extend(engine);
        d.ok(&args, "");
    }
    d.ok(
        &["run", "tracker.bench", "--responses", "rec.json"],
        &script.replace("rec.json", "again.json"),
    );
    d.ok(
        &["run", "tracker.bench", "--responses", "rows.json", "--engine", "c"],
        &script.replace("rec.json", "c.json"),
    );
    d.ok(&["bench", "play", "tracker.bench", "--replay", "c.json"], "");
    // a default left out of a recorded request is the same request
    let mut record = d.read("rec.json");
    for cut in ["\"effect\":\"writes\",", ",\"tag\":\"list\"", "\"input\":\"{}\","] {
        assert!(record.contains(cut), "{cut}: {record}");
    }
    record = record
        .replace("\"effect\":\"writes\",", "")
        .replace("\"input\":\"{}\",", "");
    d.put("cut.json", &record);
    d.ok(
        &["run", "tracker.bench", "--responses", "cut.json"],
        &script.replace("rec.json", "d.json"),
    );
}

#[test]
fn a_result_keeps_64_texts_and_says_how_many_are_left() {
    let d = dir("many");
    let many: Vec<String> = (0..70).map(|i| format!("\"{i}\"")).collect();
    d.put(
        "rows.json",
        &format!(
            r#"[{{"request": "invoke", "outcome": "done", "results": [{}]}}]"#,
            many.join(",")
        ),
    );
    d.ok(
        &["run", "tracker.bench", "--responses", "rows.json"],
        &format!("{LIST}expect text=tracker has=\"done 64 6|0|1|\"\nexpect text=tracker lacks=\"|64\"\n"),
    );
}

#[test]
fn a_row_that_does_not_read_is_refused_before_anything_runs() {
    let d = dir("badrow");
    d.put("there.txt", "x");
    for bad in [
        r#"{"request": "invoke", "outcome": "done"}"#,
        r#"{"request": "invoke", "outcome": "done", "text": "x"}"#,
        r#"{"request": "invoke", "outcome": "done", "result": 1, "body": "there.txt"}"#,
        r#"{"request": "invoke", "outcome": "done", "results": "x"}"#,
        r#"{"request": "invoke", "outcome": "done", "body": "gone.txt"}"#,
        r#"{"request": "invoke", "name": "x", "outcome": "done", "result": 1}"#,
        r#"{"request": "invoke", "outcome": "failed"}"#,
        r#"{"request": "fetch", "server": "x", "outcome": "done", "status": 200}"#,
    ] {
        d.put("bad.json", &format!("[{bad}]"));
        let o = d.wb(&["run", "tracker.bench", "--responses", "bad.json"], "");
        assert_eq!(o.status.code(), Some(4), "{bad}: {}", out(&o));
    }
}

#[test]
fn a_write_the_policy_does_not_allow_is_declined_and_a_read_is_not_judged() {
    let d = dir("policy");
    d.put("rows.json", r#"[{"request": "invoke", "tool": "file_item", "outcome": "done", "result": "row"}, {"request": "invoke", "tool": "list_items", "outcome": "done", "result": "listed"}]"#);
    for (name, row) in [
        ("none", ""),
        (
            "other-tool",
            r#"{"request": "invoke", "server": "<the server>", "tool": "list_items"}"#,
        ),
        (
            "other-server",
            r#"{"request": "invoke", "server": "<other>", "tool": "file_item"}"#,
        ),
        ("a-fetch", r#"{"request": "fetch", "to": "https://a.example"}"#),
    ] {
        d.put("policy.json", &format!(r#"{{"allow": [{row}]}}"#));
        let script = format!(
            "respond to=calls outcome=done text=queued\n{FILE}{}{LIST}{}",
            said("refused declined"),
            said("done 1 0|queued")
        );
        let o = d.ok(
            &[
                "run",
                "tracker.bench",
                "--responses",
                "rows.json",
                "--policy",
                "policy.json",
            ],
            &script,
        );
        assert!(o.contains("the policy allows no Invoke(to: Tool("), "{name}: {o}");
    }
    d.put(
        "policy.json",
        r#"{"allow": [{"request": "invoke", "server": "<the server>", "tool": "file_item"}]}"#,
    );
    d.ok(
        &[
            "run",
            "tracker.bench",
            "--responses",
            "rows.json",
            "--policy",
            "policy.json",
        ],
        &format!("{FILE}{}{LIST}{}", said("done 1 0|row"), said("done 1 0|listed")),
    );
    for bad in [
        r#"{"request": "invoke", "server": "<the server>"}"#,
        r#"{"request": "invoke", "tool": "file_item"}"#,
        r#"{"request": "invoke", "server": "s", "tool": "t", "contains": "x"}"#,
        r#"{"request": "fetch", "to": "https://a.example", "tool": "t"}"#,
    ] {
        d.put("policy.json", &format!(r#"{{"allow": [{bad}]}}"#));
        let o = d.wb(&["run", "tracker.bench", "--policy", "policy.json"], "");
        assert_eq!(o.status.code(), Some(4), "{bad}: {}", out(&o));
    }
}

#[test]
fn a_denied_tool_refuses_whatever_the_file_answers() {
    let d = dir("deny");
    d.put(
        "rows.json",
        r#"[{"request": "invoke", "outcome": "done", "result": "row"}]"#,
    );
    d.ok(
        &[
            "run",
            "tracker.bench",
            "--responses",
            "rows.json",
            "--deny",
            "host.tool",
        ],
        &format!(
            "{LIST}{}{FILE}{}",
            said("refused notOffered"),
            said("refused notOffered")
        ),
    );
}

#[test]
fn wb_bundle_declares_each_server_and_tool_once() {
    let d = dir("bundle");
    let two = TRACKER.replace(
        "let lister: Tool",
        "let again: Tool = Tool(server: \"<the server>\", name: \"file_item\", effect: .reads)\nlet far: Tool = Tool(server: \"<a \\\"2nd\\\" one>\", name: \"ping\")\nlet lister: Tool",
    );
    d.put("two.bench", &two);
    d.put("core.wasm", "\u{0}asm");
    let o = d.ok(
        &["bundle", "two.bench", "--wasm", "core.wasm", "--out", "page.html"],
        "",
    );
    assert!(
        o.contains(
            "artifact declaration: {\"downloads\": true, \"sample\": {}, \"mcp\": {\"servers\": [{\"server\": \"<a \\\"2nd\\\" one>\", \"tools\": [\"ping\"]}, {\"server\": \"<the server>\", \"tools\": [\"file_item\", \"list_items\"]}]}}\n"
        ),
        "{o}"
    );
    let plain = d.ok(
        &["bundle", "rates.bench", "--wasm", "core.wasm", "--out", "plain.html"],
        "",
    );
    assert!(!plain.contains("mcp"), "{plain}");
}

#[test]
fn a_call_past_its_limit_is_refused_and_one_from_a_workbench_file_is_answered() {
    let d = dir("limit");
    let limited = TRACKER
        .replace("use host { Tool,", "use host { Limit, Tool,")
        .replace("name: \"file_item\")", "name: \"file_item\", limit: Limit(perHour: 1))");
    d.put("limited.bench", &limited);
    d.ok(
        &["run", "limited.bench"],
        &format!(
            "respond to=calls outcome=done text=one\n{FILE}{}{FILE}{}",
            said("done 1 0|one"),
            said("refused limited")
        ),
    );
    workbench(&d, "starter", STARTER, "Starter");
    let o = d.ok(
        &["run", "bench.bench"],
        "respond to=one.calls outcome=done text=ok\nexpect text=one value=\"done ok\"\n",
    );
    assert!(o.contains("effect one.calls Invoke("), "{o}");
}

/// Calls a tool as its run starts.
const STARTER: &str = r#"bench 1
use host { Tool, Invoke, Invoked, Started }
use view { Node, View, el, text }

let filer: Tool = Tool(server: "<the server>", name: "file_item")

record State { said: String = "" }
pub builder Starter { x: int = 0 }
pub language Starter {
  fn init(p: Starter) -> State { return State() }
  fn step(st: inout State, p: Starter, s: [Started max 1], calls: inout [Invoke max 1], got: [Invoked max 4]) {
    for x in s { calls.push(Invoke(to: filer)) }
    for a in got {
      match a {
        .done(request, result) => { for t in result.texts { st.said = "done " + t } }
        .refused(request, why) => st.said = "refused {why}"
        .failed(request, why) => st.said = "failed " + why
      }
    }
  }
  fn text(st: State, p: Starter) -> String { return st.said }
}
pub let starter = Starter()

pub ui Starter {
  /// Board
  fn board(st: State, p: Starter, v: View) -> Node { return el(.div, .(), [text(st.said)]) }
}
"#;

#[test]
fn a_write_waits_for_the_kept_values_and_then_goes() {
    let d = dir("store");
    let keeps = TRACKER
        .replace(
            "said: String = \"\", heard",
            "persist made: int = 0, said: String = \"\", heard",
        )
        .replace("    for g in go {\n", "    for g in go {\n      st.made += 1\n");
    d.put("keeps.bench", &keeps);
    d.put(
        "rows.json",
        r#"[{"request": "invoke", "outcome": "done", "result": "filed"}]"#,
    );
    let o = d.ok(
        &["run", "keeps.bench", "--responses", "rows.json", "--store", "kept.json"],
        &format!("{FILE}{}", said("done 1 0|filed")),
    );
    let (kept, answered) = (o.find("store made = 1"), o.find("input got .done"));
    assert!(kept.is_some() && kept < answered, "{o}");
}

#[test]
fn a_server_s_hidden_characters_are_written_out_by_check_and_escaped_in_the_declaration() {
    let d = dir("hidden");
    let named = TRACKER.replace("<the server>", "Ma\u{202e}il");
    d.put("hidden.bench", &named);
    workbench(&d, "tracker", &named, "Tracker");
    d.put("core.wasm", "\u{0}asm");
    let shown = d.ok(&["check", "bench.bench"], "");
    assert!(
        shown.contains("host.tool Ma\u{27e8}U+202E\u{27e9}il/file_item that writes"),
        "{shown}"
    );
    assert!(!shown.contains('\u{202e}'), "{shown}");
    let json = d.ok(&["check", "bench.bench", "--json"], "");
    assert!(json.contains("Ma\u{202e}il"), "{json}");
    let bundled = d.ok(
        &["bundle", "hidden.bench", "--wasm", "core.wasm", "--out", "page.html"],
        "",
    );
    assert!(bundled.contains("\"server\": \"Ma\\u202eil\""), "{bundled}");
    assert!(!bundled.contains('\u{202e}'), "{bundled}");
}
