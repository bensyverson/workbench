//! `wb play` and `wb bench play` perform no request (bench/HOST.md `[host.headless]`): a run that pushed one says so
//! and names `wb run`, and a run that pushed none says nothing.

use std::path::PathBuf;
use std::process::{Command, Output};
use wb_package::hash_bytes;

const WB: &str = env!("CARGO_BIN_EXE_wb");
const NOTE: &str = "note: not performed here: ";

/// Pushes one request of `$kind` at its second tick when `x` is 1, none when 0.
const ASKS: &str = r#"bench 1
use view { Node, View, el, text }
use host { Endpoint, Fetch, Fetched, Save, Saved, Encode, Encoded, Picture, get }

let api: Endpoint = Endpoint(origin: "https://a.example")

record State { n: int = 0 }
pub builder Day { x: int in 0...1 = 1 }
pub language Day {
  fn clock(p: Day) -> Clock { return .tick(seconds: 0.1) }
  fn init(p: Day) -> State { return State() }
  fn step(st: inout State, p: Day, fetches: inout [Fetch max 1], a: [Fetched max 1], saves: inout [Save max 1], b: [Saved max 1], encodes: inout [Encode max 1], c: [Encoded max 1]) {
    st.n += 1
    if st.n == 2 && p.x == 1 {
      PUSH
    }
  }
}
pub let day = Day()
"#;

const PUSHES: [(&str, &str); 3] = [
    ("`Fetch` on `fetches`", "fetches.push(api.get(\"/\", \"\"))"),
    (
        "`Save` on `saves`",
        "saves.push(Save(name: \"a.txt\", media: \"text/plain\", bytes: \"x\".utf8))",
    ),
    (
        "`Encode` on `encodes`",
        "encodes.push(Encode(picture: Picture(width: 1, height: 1, rgba: Bytes(count: 4))))",
    ),
];

struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Dir {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("wb-play-requests-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        Dir(dir)
    }

    fn put(&self, name: &str, text: &str) {
        let path = self.0.join(name);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        std::fs::write(path, text).expect("write");
    }

    #[track_caller]
    fn wb(&self, args: &[&str]) -> Output {
        let o = Command::new(WB)
            .args(args)
            .current_dir(&self.0)
            .output()
            .expect("run wb");
        assert_eq!(o.status.code(), Some(0), "{args:?}\n{}{}", stdout(&o), stderr(&o));
        o
    }
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

fn notes(text: &str) -> Vec<&str> {
    text.lines().filter(|l| l.starts_with(NOTE)).collect()
}

#[test]
fn bench_play_says_which_requests_it_did_not_perform() {
    let d = Dir::new("bench");
    for (what, push) in PUSHES {
        d.put("day.bench", &ASKS.replace("PUSH", push));
        let args = ["bench", "play", "day.bench", "--program", "day", "--until", "0.3"];
        let o = d.wb(&args);
        let said = stdout(&o);
        assert_eq!(notes(&said).len(), 1, "{said}");
        let line = notes(&said)[0];
        assert!(line.contains(what) && line.contains("`wb run day.bench`"), "{line}");
        assert_eq!(line.contains("simulat"), what.contains("Fetch"), "{line}");
        // --json keeps its one line of JSON: the note is beside it
        let o = d.wb(&[&args[..], &["--json"]].concat());
        assert_eq!(stdout(&o).lines().count(), 1, "{}", stdout(&o));
        assert_eq!(notes(&stderr(&o)).len(), 1, "{}", stderr(&o));
    }
}

#[test]
fn a_play_that_pushed_nothing_and_a_replay_say_nothing() {
    let d = Dir::new("quiet");
    d.put(
        "day.bench",
        &ASKS.replace("PUSH", PUSHES[0].1).replace("= 1 }", "= 0 }"),
    );
    let o = d.wb(&["bench", "play", "day.bench", "--program", "day", "--until", "0.3"]);
    assert!(notes(&stdout(&o)).is_empty() && stderr(&o).is_empty(), "{}", stdout(&o));
    d.put("day.bench", &ASKS.replace("PUSH", PUSHES[0].1));
    d.wb(&[
        "bench",
        "play",
        "day.bench",
        "--program",
        "day",
        "--until",
        "0.3",
        "--record",
        "r.json",
    ]);
    let o = d.wb(&["bench", "play", "day.bench", "--replay", "r.json"]);
    assert!(notes(&stdout(&o)).is_empty() && stderr(&o).is_empty(), "{}", stdout(&o));
}

#[test]
fn play_says_which_parts_requests_it_did_not_perform() {
    let d = Dir::new("parts");
    let module = ASKS
        .replace("PUSH", PUSHES[0].1)
        .replace("pub let day = Day()\n", "")
        .replace("pub builder", "export builder")
        + "pub ui Day {\n  /// Board\n  fn board(st: State, p: Day, v: View) -> Node { return el(.div, .(), [text(\"{st.n}\")]) }\n}\n";
    d.put("packages/days/day.bench", &module);
    d.put(
        "packages/days/wb-package.json",
        &format!(
            "{{\"name\": \"days\", \"version\": \"1.0.0\", \"modules\": [\"day.bench\"], \"files\": {{\"day.bench\": \"{}\"}}}}",
            hash_bytes(module.as_bytes())
        ),
    );
    d.put(
        "bench.bench",
        "bench 1\nuse workbench { Workbench }\nuse days { Day }\nlet one = Day()\nlet two = Day()\n\
         pub let w = Workbench()\n  .part(one)\n  .part(two)\n  .show(one.view.board)\n",
    );
    let o = d.wb(&["play", "bench.bench", "--until", "0.3"]);
    let said = stdout(&o);
    assert_eq!(notes(&said).len(), 1, "{said}");
    let line = notes(&said)[0];
    assert!(
        line.contains("`Fetch` on `one.fetches`, `two.fetches`") && line.contains("`wb run bench.bench`"),
        "{line}"
    );
    let o = d.wb(&["play", "bench.bench", "--until", "0.3", "--json"]);
    assert_eq!(notes(&stderr(&o)).len(), 1, "{}", stderr(&o));
}
