//! The native record (`c/record.c`): a run of the generated C writes a `wb-run-record` to `wb_options.record`
//! that the page's own replay accepts. Each test plays a script through a C driver that opens the run with a
//! sink to a file, then holds the record to three things: it reads as `RunRecord` and is what `wb-run`'s run of
//! the same inputs records (the oracle, the way `host.rs` and `ports.rs` use it), `wb_run::replay` finds it the
//! same, and a record with one input or one blob byte changed is refused with the instant or the hash named.
//! The CLI half (`wb bench play --replay` on tree, wasm and c) is in `record_cli.rs`'s tests below.

use crate::cc::{compilers, scratch};
use crate::fixtures::Fixture;
use crate::host::{DAY1, DAY1_NUMBER, DAY2, Headless, Out, cases, hex_arg};
use crate::ports::{Arg, Op, Oracle, build, compile_driver};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use wb_base::Value;
use wb_base::json::{canonical, parse};
use wb_run::{HashEvery, RunOptions, RunRecord, Seconds, StepHash, replay};

const DRIVER: &str = r#"
#include "@P@.c"
#include <stdio.h>
#include <stdlib.h>
typedef struct { char hash[65]; int64_t size; int id; uint8_t *data; } mb;
typedef struct { char *doc; size_t doc_len; int unreadable; mb blobs[32]; int nb; wb_host h; } mhost;

static mhost host;
static @P@_run *runs[1];
static int cur;
#define run runs[cur]
static unsigned char *buf;
static size_t bufsize = (size_t)1 << 24;
static FILE *rec;
static char recpath[1024];
static int sink_fails;
static int save_answer;
static char save_why[256];
static char *cursor;
static const char *tok(void) { char *t = strtok(cursor, " \n"); cursor = NULL; return t ? t : "0"; }
static char textbuf[16][1 << 17];
static int textn;
static __attribute__((unused)) const char *text_arg(void) {
  const char *t = tok();
  char *out = textbuf[textn++ % 16];
  size_t n = 0;
  if (t[0] == '-' && t[1] == 0) { out[0] = 0; return out; }
  for (; t[0] && t[1]; t += 2) { char h[3] = {t[0], t[1], 0}; out[n++] = (char)strtol(h, NULL, 16); }
  out[n] = 0;
  return out;
}
static mb *find(const char *hash) {
  int i;
  for (i = 0; i < host.nb; i++) if (strcmp(host.blobs[i].hash, hash) == 0) return &host.blobs[i];
  return NULL;
}
static int64_t cb_size(void *ctx, const char *hash) { mb *b = find(hash); (void)ctx; return b ? b->size : -1; }
static int cb_read(void *ctx, const char *hash, int64_t from, uint8_t *to, size_t n) {
  mb *b = find(hash); size_t i; (void)ctx;
  if (!b || from < 0 || from + (int64_t)n > b->size) return 1;
  for (i = 0; i < n; i++) to[i] = b->data[from + (int64_t)i];
  return 0;
}
static wb_Blob blobtmp;
static __attribute__((unused)) const wb_Blob *blob_arg(void) {
  int id = atoi(tok()), i;
  memset(&blobtmp, 0, sizeof blobtmp);
  for (i = 0; i < host.nb; i++)
    if (host.blobs[i].id == id) { blobtmp.size = host.blobs[i].size; snprintf(blobtmp.hash, sizeof blobtmp.hash, "%s", host.blobs[i].hash); }
  return &blobtmp;
}
static int cb_store_read(void *ctx, const char *program, wb_text *json) {
  (void)ctx; (void)program;
  if (host.unreadable) return 1;
  json->utf8 = host.doc ? host.doc : ""; json->len = host.doc_len;
  return 0;
}
static int cb_store_write(void *ctx, const char *program, const char *json, size_t len) {
  (void)ctx; (void)program;
  free(host.doc); host.doc = malloc(len + 1); memcpy(host.doc, json, len); host.doc[len] = 0; host.doc_len = len;
  return 0;
}
static wb_outcome cb_save(void *ctx, const char *name, const char *media, const uint8_t *bytes, size_t len,
                          char *why, size_t cap) {
  (void)ctx; (void)name; (void)media; (void)bytes; (void)len;
  if (save_answer == WB_FAILED) snprintf(why, cap, "%s", save_why);
  return (wb_outcome)save_answer;
}
static void cb_note(void *ctx, const char *code, const char *message) { (void)ctx; printf("note %s %s\n", code, message); }
static int cb_sink(void *ctx, const char *t, size_t n) {
  (void)ctx;
  if (sink_fails) return 1;
  return fwrite(t, 1, n, rec) == n ? 0 : 1;
}

int main(int argc, char **argv) {
  static char line[1 << 19];
  wb_options o;
  if (argc > 1) bufsize = (size_t)atol(argv[1]);
  host.h.ctx = &host;
  host.h.blob_size = cb_size; host.h.blob_read = cb_read;
  host.h.store_read = cb_store_read; host.h.store_write = cb_store_write;
  while (fgets(line, sizeof line, stdin)) {
    wb_status s;
    char cmd[32];
    cursor = line;
    if (!strtok(cursor, " \n")) continue;
    snprintf(cmd, sizeof cmd, "%s", line);
    cursor = NULL;
    if (!strcmp(cmd, "REC")) { snprintf(recpath, sizeof recpath, "%s", tok()); }
    else if (!strcmp(cmd, "FAIL")) { sink_fails = 1; }
    else if (!strcmp(cmd, "SAVE")) { /* without this the host's `save` is NULL */
      save_answer = atoi(tok()); snprintf(save_why, sizeof save_why, "%s", text_arg()); host.h.save = cb_save;
    }
    else if (!strcmp(cmd, "MEM")) { printf("mem %u\n", (unsigned)((bs_run *)run)->x.mem_len); }
    else if (!strcmp(cmd, "NOSTORE")) { host.unreadable = 1; }
    else if (!strcmp(cmd, "OPEN")) {
      memset(&o, 0, sizeof o);
      o.seed = (uint32_t)atol(tok());
      o.note = cb_note;
      if (recpath[0]) { rec = fopen(recpath, "wb"); o.record = cb_sink; }
      buf = malloc(bufsize + 3);
      s = @P@_open(buf + 3, bufsize, &host.h, &o, &run);
      printf("open %d\n", s);
    }
    else if (!strcmp(cmd, "STEP")) {
      wb_WallTime now; now.epochMs = strtoll(tok(), NULL, 10); now.offsetMinutes = (int32_t)atoi(tok());
      (void)now;
      s = @STEP@;
      printf("step %d\n", s);
    }
    else if (!strcmp(cmd, "TEXT")) { wb_text t; (void)t; s = @TEXT@; printf("text %d\n", s); }
    else if (!strcmp(cmd, "G")) {
      int k = atoi(tok());
      switch (k) {
@CASES@
      default: s = WB_BAD_CALL; break;
      }
      printf("give %d\n", s);
    }
    else if (!strcmp(cmd, "BLOB")) {
      mb *b = &host.blobs[host.nb++];
      const char *given, *t;
      size_t n = 0;
      b->id = atoi(tok()); b->size = strtoll(tok(), NULL, 10);
      given = tok();
      snprintf(b->hash, sizeof b->hash, "%s", given);
      t = tok();
      b->data = malloc((size_t)b->size + 1);
      for (; t[0] && t[1]; t += 2) { char h[3] = {t[0], t[1], 0}; b->data[n++] = (uint8_t)strtol(h, NULL, 16); }
    }
    else if (!strcmp(cmd, "STORE")) {
      const char *t = tok(); size_t n = 0; free(host.doc);
      host.doc = malloc(strlen(t) / 2 + 2);
      if (!(t[0] == '-' && t[1] == 0)) for (; t[0] && t[1]; t += 2) { char h[3] = {t[0], t[1], 0}; host.doc[n++] = (char)strtol(h, NULL, 16); }
      host.doc[n] = 0; host.doc_len = n;
    }
    else if (!strcmp(cmd, "TRAP")) { wb_trap t = @P@_trap(run); printf("trap %s\n", t.name); }
    else if (!strcmp(cmd, "CLOSE")) {
      printf("close %d\n", @P@_close(run));
      printf("live %u\n", (unsigned)bs_live((const bs_run *)run));
      if (rec) { fclose(rec); rec = NULL; }
      free(buf);
      recpath[0] = 0;
    }
  }
  return 0;
}
"#;

/// One program built with the record driver.
pub struct Rig {
    pub bin: PathBuf,
    pub gives: Vec<String>,
    pub dir: PathBuf,
}

pub const SAN: &[&str] = &["-O1", "-fsanitize=address,undefined", "-fno-sanitize-recover=undefined"];

/// Builds `fix` with the driver; `None` when the machine has no C compiler.
pub fn rig(fix: Fixture, gives: &[&str]) -> Option<Rig> {
    rig_with(fix, gives, SAN)
}

/// [`rig`] with the C flags `flags`.
pub fn rig_with(mut fix: Fixture, gives: &[&str], flags: &[&str]) -> Option<Rig> {
    let (_, exe) = compilers().into_iter().next().or_else(|| {
        eprintln!("skipping: no C compiler");
        None
    })?;
    let b = build(&mut fix);
    let p = b.prefix.clone();
    let has_wall =
        b.s.header
            .protos
            .iter()
            .any(|x| x.name == format!("{p}_step") && x.params.len() > 1);
    let step = if b.s.header.protos.iter().any(|x| x.name == format!("{p}_step")) {
        if has_wall {
            format!("{p}_step(run, now)")
        } else {
            format!("{p}_step(run)")
        }
    } else {
        "WB_BAD_CALL".to_string()
    };
    let text = if b.s.header.protos.iter().any(|x| x.name == format!("{p}_text")) {
        format!("{p}_text(run, &t)")
    } else {
        "WB_BAD_CALL".to_string()
    };
    let main = DRIVER
        .replace("@TEXT@", &text)
        .replace("@P@", &p)
        .replace("@CASES@", &cases(&b, gives))
        .replace("@STEP@", &step);
    let bin = compile_driver(&b, &main, &exe, flags);
    Some(Rig {
        bin,
        gives: gives.iter().map(|s| (*s).to_string()).collect(),
        dir: scratch("record"),
    })
}

impl Rig {
    /// Runs the script; the driver's output, with the records each `REC` named written under `self.dir`.
    pub fn play(&self, script: &str) -> Out {
        self.play_in(1 << 24, script)
    }

    /// [`Rig::play`] with a run whose buffer is `size` bytes.
    pub fn play_in(&self, size: usize, script: &str) -> Out {
        let mut child = Command::new(&self.bin)
            .arg(size.to_string())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawns");
        let mut stdin = child.stdin.take().expect("stdin");
        let text = script.to_string();
        let writer = std::thread::spawn(move || {
            let _ = stdin.write_all(text.as_bytes());
        });
        let out = child.wait_with_output().expect("runs");
        let _ = writer.join();
        assert!(
            out.status.success(),
            "the driver ended {:?}: {}\n{}",
            out.status,
            String::from_utf8_lossy(&out.stderr),
            String::from_utf8_lossy(&out.stdout)
        );
        Out(String::from_utf8(out.stdout).expect("utf-8"))
    }

    /// `G <k> <tokens>` for the give called `func`.
    pub fn give(&self, func: &str, args: &[&str]) -> String {
        let k = self.gives.iter().position(|g| g == func).expect("a give of this rig");
        format!("G {k} {}\n", args.join(" "))
    }

    /// A path for a record this test names.
    pub fn path(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }
}

/// The record a run wrote, read as the page reads one.
pub fn read(path: &Path) -> (String, RunRecord) {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let value = parse(&text).unwrap_or_else(|e| panic!("the record is not JSON: {e:?}\n{text}"));
    let rec = RunRecord::from_json(&value).unwrap_or_else(|e| panic!("the record does not read: {e}"));
    (text, rec)
}

/// What the native record must be of the oracle's `want` (the page's own run of the same inputs, hashing at
/// every step): the same log, the same init hash, the same instants and inputs at every step, the same end and
/// stop; each hash it keeps is the oracle's at that instant; and it hashes at checkpoints (the first step, a
/// second apart, the last).
pub fn same_as_oracle(got: &RunRecord, want: &RunRecord) {
    // the same inputs; a JSON object's keys are in the order its writer had them, so they are compared as the
    // page saves them (`canonical`)
    assert_eq!(canonical(&got.log.to_json()), canonical(&want.log.to_json()), "the log");
    for (i, (g, w)) in got.hashes.iter().zip(&want.hashes).enumerate() {
        assert_eq!(g.inputs, w.inputs, "step {i}: the inputs it applied");
    }
    same_run(got, want);
}

/// [`same_as_oracle`] but for the log's entries (a Program with a union input logs a case as the port's value, where
/// the oracle was given the case as an input of its own: both read the same, and the hashes say so).
pub fn same_run(got: &RunRecord, want: &RunRecord) {
    assert_eq!(got.init, want.init, "the hash of init's state");
    assert_eq!(got.t, want.t, "where the run stood");
    assert_eq!(got.stopped, want.stopped, "where it stopped");
    assert_eq!(got.hash_every, HashEvery::Checkpoints);
    assert_eq!(got.pacing, want.pacing);
    assert_eq!(got.rebuild_inits, Some(vec![]), "no rebuild");
    assert_eq!(got.hashes.len(), want.hashes.len(), "one entry for each step");
    for (i, (g, w)) in got.hashes.iter().zip(&want.hashes).enumerate() {
        assert_eq!(g.t, w.t, "step {i}: its instant");
        if let Some(h) = g.hash {
            assert_eq!(Some(h), w.hash, "step {i} ({}): the state hash", g.t.text());
        }
    }
    let kept: Vec<&StepHash> = got.hashes.iter().filter(|h| h.hash.is_some()).collect();
    if let Some(first) = got.hashes.first() {
        assert!(first.hash.is_some(), "the first step is a checkpoint");
        assert!(
            got.hashes.last().is_some_and(|l| l.hash.is_some()) || got.stopped.is_some(),
            "the last step is hashed at close"
        );
    }
    let one = Seconds::new(1, 1).expect("one");
    for pair in kept.windows(2) {
        let [a, b] = pair else { continue };
        let apart = b.t.minus(a.t).expect("later");
        assert!(
            apart >= one || std::ptr::eq(*b, *kept.last().expect("one")),
            "hashes a second apart ({} then {})",
            a.t.text(),
            b.t.text()
        );
    }
}

/// The record replayed by the library: no divergence.
pub fn replays(fix: &Fixture, rec: &RunRecord) {
    let r = replay(fix.ck, rec, RunOptions::default()).unwrap_or_else(|e| panic!("the replay is refused: {e:?}"));
    assert!(r.diverged.is_none(), "the replay diverged: {:?}", r.diverged);
}

fn habits() -> Fixture {
    Fixture::example("habit-tracker", "habits.bench")
}

/// The two days of the habit tracker played through the rig: the two records' paths and the driver's output.
fn habits_two_days(rig: &Rig) -> (PathBuf, PathBuf, Out) {
    let (rec1, rec2) = (rig.path("habits-day1.json"), rig.path("habits-day2.json"));
    let step = |k: i64, base: i64| format!("STEP {} 0\n", base + k * 250);
    let mut script = format!("REC {}\nOPEN 0\n", rec1.display());
    script += &step(0, DAY1);
    script += &rig.give("give_draft", &[&hex_arg("Run")]);
    script += &rig.give("give_add", &[]);
    script += &step(1, DAY1);
    script += &rig.give("give_draft", &[&hex_arg("Read")]);
    script += &rig.give("give_add", &[]);
    script += &step(2, DAY1);
    script += &rig.give("give_check", &["1", &DAY1_NUMBER.to_string()]);
    script += &step(3, DAY1);
    script += &rig.give("give_check", &["2", &DAY1_NUMBER.to_string()]);
    for k in 4..8 {
        script += &step(k, DAY1);
    }
    script += "CLOSE\n";
    script += &format!("REC {}\nOPEN 0\n", rec2.display());
    script += &step(0, DAY2);
    script += &rig.give("give_check", &["1", &(DAY1_NUMBER + 1).to_string()]);
    script += &step(1, DAY2);
    script += &step(2, DAY2);
    script += "CLOSE\n";
    let out = rig.play(&script);
    assert!(out.statuses("step").iter().all(|s| *s == 0), "{}", out.0);
    (rec1, rec2, out)
}

/// Two days of the habit tracker (a store between them, the clock a day apart): each day's record is the
/// page's record of the same run, down to the `host.store` and `host.date` entries.
#[test]
fn the_habit_trackers_two_days_are_the_pages_records_and_replay() {
    let fix = habits();
    let Some(rig) = rig(habits(), &["give_draft", "give_add", "give_check"]) else {
        return;
    };
    let (rec1, rec2, out) = habits_two_days(&rig);
    assert!(out.notes().is_empty(), "no note: {:?}", out.notes());

    let mut day1 = Headless::open(&fix, DAY1, Some(&Value::object::<&str>([])));
    day1.step(&[]);
    day1.step(&[("draft", r#"{"value":"Run"}"#), ("add", "{}")]);
    day1.step(&[("draft", r#"{"value":"Read"}"#), ("add", "{}")]);
    day1.step(&[("check", &format!(r#"{{"id":1,"day":{DAY1_NUMBER}}}"#))]);
    day1.step(&[("check", &format!(r#"{{"id":2,"day":{DAY1_NUMBER}}}"#))]);
    for _ in 5..8 {
        day1.step(&[]);
    }
    let mut day2 = Headless::open(&fix, DAY2, Some(&day1.doc));
    day2.step(&[]);
    day2.step(&[("check", &format!(r#"{{"id":1,"day":{}}}"#, DAY1_NUMBER + 1))]);
    day2.step(&[]);

    let (text1, got1) = read(&rec1);
    let (text2, got2) = read(&rec2);
    same_as_oracle(&got1, &day1.run.record());
    same_as_oracle(&got2, &day2.run.record());
    // the store's entry is first and at 0; day 1 found nothing kept, day 2 what day 1 wrote
    for (got, kept_some) in [(&got1, false), (&got2, true)] {
        let first = &got.log.inputs[0];
        assert_eq!((first.name.as_str(), first.t), ("host.store", Seconds::ZERO));
        let v = first.json_value();
        let kept = v.get("kept").expect("kept");
        assert_eq!(
            matches!(kept, Value::Object(o) if !o.is_empty()),
            kept_some,
            "{}",
            canonical(&v)
        );
        assert!(
            got.log.inputs.iter().any(|i| i.name == "host.date"),
            "the clock is logged once, at the start"
        );
        assert_eq!(
            got.log.inputs.iter().filter(|i| i.name == "host.date").count(),
            1,
            "and not again: the C clock never drifts here"
        );
    }
    // the record is the page's record of the run once re-written: the same canonical text but for what is
    // sparse (the hashes it did not keep) and what the native record leaves out (`params`)
    let canon = |t: &str| canonical(&parse(t).expect("json"));
    let again = got1.to_text();
    assert_eq!(
        canon(&text1),
        canon(&again),
        "the record reads and writes back as it is"
    );
    replays(&fix, &got1);
    replays(&fix, &got2);
    let _ = text2;
}

/// `epidemic` has no step: its record is `init`'s hash and nothing else, and it replays.
#[test]
fn a_program_with_no_step_records_its_init_and_replays() {
    let fix = Fixture::example("epidemic", "epidemic.bench");
    let Some(rig) = rig(Fixture::example("epidemic", "epidemic.bench"), &[]) else {
        return;
    };
    let path = rig.path("epidemic.json");
    let out = rig.play(&format!("REC {}\nOPEN 7\nCLOSE\n", path.display()));
    assert_eq!(out.statuses("open"), [0], "{}", out.0);
    let (_, got) = read(&path);
    let oracle = Oracle::new(&fix, 7);
    let want = oracle.run.record();
    same_as_oracle(&got, &want);
    assert!(got.hashes.is_empty() && got.log.inputs.is_empty());
    assert_eq!(got.log.seed, 7);
    replays(&fix, &got);
}

/// A numeric Program on a tick clock (no text, no ports but `Rng` and `Time`): the record has a hash at the
/// first step, at each second, and at the end, and the seed is in it.
const WALK: &str = r#"
record State { n: int = 0, x: f64 = 0.0, hist: [int max 64] = [] }
pub builder Walk { drift: f64 = 0.5 }
pub language Walk {
  fn clock(p: Walk) -> Clock { return .tick(seconds: 0.25) }
  fn init(p: Walk) -> State { return State() }
  fn step(st: inout State, p: Walk, t: Time, rng: inout Rng) {
    st.n += 1
    st.x += p.drift * t.dt + rng.next() - 0.5
    if st.hist.count < 60 { st.hist.push(st.n) }
  }
}
pub let walk = Walk()
"#;

#[test]
fn a_numeric_program_on_a_tick_clock_hashes_at_its_checkpoints_and_replays() {
    let fix = Fixture::source("walk", WALK);
    let Some(rig) = rig(Fixture::source("walk", WALK), &[]) else {
        return;
    };
    let path = rig.path("walk.json");
    let mut script = format!("REC {}\nOPEN 42\n", path.display());
    for _ in 0..14 {
        script += "STEP 0 0\n";
    }
    script += "TRAP\nCLOSE\n";
    let out = rig.play(&script);
    assert!(out.statuses("step").iter().all(|s| *s == 0), "{}", out.0);
    let mut oracle = Oracle::new(&fix, 42);
    for _ in 0..14 {
        oracle.step();
    }
    let (_, got) = read(&path);
    same_as_oracle(&got, &oracle.run.record());
    let hashed: Vec<String> = got
        .hashes
        .iter()
        .filter(|h| h.hash.is_some())
        .map(|h| h.t.text())
        .collect();
    assert_eq!(
        hashed,
        ["0/1", "1/1", "2/1", "3/1", "13/4"],
        "the first step, each second, the end"
    );
    assert_eq!(got.t.text(), "13/4");
    assert_eq!(got.log.seed, 42);
    replays(&fix, &got);
}

/// A demand-clock Program of events, a union with its own limits, a value input and a `last` input: every
/// input is logged at the instant of the step that takes it, in the page's JSON, and the log replays.
#[test]
fn a_demand_programs_events_values_and_unions_are_logged_where_the_step_takes_them() {
    let fix = Fixture::source("slice", crate::ports::SLICE);
    let gives = [
        "give_tap",
        "set_lens",
        "give_cmd_go",
        "give_cmd_stop",
        "give_cmd_bump",
        "give_look",
    ];
    let Some(rig) = rig(Fixture::source("slice", crate::ports::SLICE), &gives) else {
        return;
    };
    let ops: Vec<Op> = vec![
        Op::give(
            "give_tap",
            "tap",
            &["x", "kind", "n", "note"],
            vec![Arg::F(0.25), Arg::E(2, "c"), Arg::I(3), Arg::S("hi".into())],
        ),
        Op::set("set_lens", "lens", &[], vec![Arg::F(2.5)]),
        Op::Step,
        Op::give(
            "give_cmd_go",
            "go",
            &["x", "label"],
            vec![Arg::F(0.5), Arg::S("far".into())],
        ),
        Op::give(
            "give_cmd_go",
            "go",
            &["x", "label"],
            vec![Arg::F(0.75), Arg::S("near".into())],
        ),
        Op::give("give_cmd_stop", "stop", &[], vec![]),
        Op::give("give_cmd_bump", "bump", &["by"], vec![Arg::I(9)]),
        Op::Step,
        Op::Step,
        Op::give(
            "give_tap",
            "tap",
            &["x", "kind", "n", "note"],
            vec![Arg::F(1.0), Arg::E(0, "a"), Arg::I(1), Arg::S("".into())],
        ),
        Op::give(
            "give_look",
            "look",
            &["x", "kind", "n", "note"],
            vec![Arg::F(0.125), Arg::E(1, "b"), Arg::I(0), Arg::S("z".into())],
        ),
        Op::set("set_lens", "lens", &[], vec![Arg::F(2.5)]),
        Op::Step,
        Op::set("set_lens", "lens", &[], vec![Arg::F(0.75)]),
        Op::Step,
    ];
    let path = rig.path("slice.json");
    let mut script = format!("REC {}\nOPEN 3\n", path.display());
    let mut oracle = Oracle::new(&fix, 3);
    for op in &ops {
        match op {
            Op::Give { func, args, .. } | Op::Set { func, args, .. } => {
                let toks: Vec<String> = args.iter().map(arg_token).collect();
                let refs: Vec<&str> = toks.iter().map(String::as_str).collect();
                script += &rig.give(func, &refs);
                oracle.input(op).expect("the oracle takes it");
            }
            Op::Step => {
                script += "STEP 0 0\n";
                if oracle.due() {
                    oracle.step();
                }
            }
            Op::Adjust { .. } | Op::Raw { .. } => unreachable!(),
        }
    }
    script += "CLOSE\n";
    let out = rig.play(&script);
    assert!(out.statuses("give").iter().all(|s| *s == 0), "{}", out.0);
    let (_, got) = read(&path);
    same_run(&got, &oracle.run.record());
    assert!(got.log.inputs.iter().any(|i| i.name == "tap"), "an event");
    assert!(got.log.inputs.iter().any(|i| i.name == "lens"), "a value");
    assert!(got.log.inputs.iter().any(|i| i.name == "look"), "a last input");
    assert_eq!(
        got.log.inputs.iter().filter(|i| i.name == "lens").count(),
        2,
        "a value is logged when it differs from what the last step read: 2.5 (the first), not 2.5 again, then 0.75"
    );
    replays(&fix, &got);
}

fn arg_token(a: &Arg) -> String {
    match a {
        Arg::F(x) => format!("{x:?}"),
        Arg::I(i) => i.to_string(),
        Arg::B(b) => u8::from(*b).to_string(),
        Arg::S(s) if s.is_empty() => "-".to_string(),
        Arg::S(s) => s.bytes().map(|b| format!("{b:02x}")).collect(),
        Arg::E(i, _) => i.to_string(),
        Arg::Raw(b) => b.iter().map(|b| format!("{b:02x}")).collect(),
    }
}

/// A Program that traps at its fourth step: the record says where it stopped, keeps the steps before it, and
/// replays to the same stop.
const TRAPS: &str = r#"
record State { n: int = 0, q: int = 0 }
pub builder Traps {}
pub language Traps {
  fn clock(p: Traps) -> Clock { return .tick(seconds: 0.5) }
  fn init(p: Traps) -> State { return State() }
  fn step(st: inout State, p: Traps, t: Time) {
    st.n += 1
    st.q = 100 / (4 - st.n)
  }
}
pub let traps = Traps()
"#;

#[test]
fn a_run_that_trapped_records_where_it_stopped_and_replays_to_the_same_stop() {
    let fix = Fixture::source("traps", TRAPS);
    let Some(rig) = rig(Fixture::source("traps", TRAPS), &[]) else {
        return;
    };
    let path = rig.path("traps.json");
    let mut script = format!("REC {}\nOPEN 0\n", path.display());
    for _ in 0..4 {
        script += "STEP 0 0\n";
    }
    script += "TRAP\nCLOSE\n";
    let out = rig.play(&script);
    assert_eq!(out.statuses("step"), [0, 0, 0, 2], "{}", out.0);
    let (_, got) = read(&path);
    let mut oracle = Oracle::new(&fix, 0);
    for _ in 0..3 {
        oracle.step();
    }
    assert!(oracle.step_res().is_err(), "the oracle traps at the fourth step too");
    let want = oracle.run.record();
    assert_eq!(got.stopped, want.stopped, "where it stopped");
    assert_eq!(got.stopped.map(|t| t.text()).as_deref(), Some("3/2"));
    assert_eq!(got.hashes.len(), 3, "the three steps that ran");
    assert_eq!(got.t, want.t);
    replays(&fix, &got);
}

/// A Program whose `text` traps once it has stepped twice.
const TEXT_TRAPS: &str = r#"
record State { n: int = 0 }
pub builder Traps {}
pub language Traps {
  fn clock(p: Traps) -> Clock { return .tick(seconds: 0.5) }
  fn init(p: Traps) -> State { return State() }
  fn step(st: inout State, p: Traps) { st.n += 1 }
  fn text(st: State, p: Traps) -> String { return "{100 / (2 - st.n)}" }
}
pub let traps = Traps()
"#;

/// `text` reads the state and is no part of the run: the headless run that asks for it and traps records no stop,
/// and neither does the C run: a replay never asks for the text, so a record that said it stopped would not replay.
/// The C run is over after it, so its record ends at the last step, and replays.
#[test]
fn a_trap_in_text_is_no_stop_in_the_record_as_in_the_headless_run() {
    let fix = Fixture::source("traps", TEXT_TRAPS);
    let Some(rig) = rig(Fixture::source("traps", TEXT_TRAPS), &[]) else {
        return;
    };
    let path = rig.path("text-traps.json");
    let script = format!(
        "REC {}\nOPEN 0\nSTEP 0 0\nSTEP 0 0\nTEXT\nTRAP\nSTEP 0 0\nCLOSE\n",
        path.display()
    );
    let out = rig.play(&script);
    assert_eq!(out.statuses("text"), [2], "{}", out.0);
    assert_eq!(out.statuses("step")[..2], [0, 0], "{}", out.0);
    assert!(out.0.contains("trap division-by-zero"), "{}", out.0);
    let (_, got) = read(&path);
    let mut oracle = Oracle::new(&fix, 0);
    // not `Oracle::step`, whose view asks for the text: the two instants, then one text
    let half = Seconds::new(1, 2).expect("time");
    oracle.run.run_until(half).expect("two steps");
    assert!(oracle.run.text().is_err(), "the oracle's text traps too");
    let want = oracle.run.record();
    assert_eq!(want.stopped, None, "the headless run is not stopped by it");
    same_as_oracle(&got, &want);
    replays(&fix, &got);
}

// ---- a picked file: the blob is in the record, by hash, as base64 ----

/// 3,000 rows of four columns: about 100 KB, so one slice of the explorer's reading and several of its filter.
fn csv_3000() -> String {
    let mut text = String::from("id,name,qty,note\n");
    for i in 0..3000 {
        let note = if i % 5 == 0 { "\"a, b\"" } else { "plain" };
        text += &format!("{i},item {},{},{note}\n", i * 7 % 1013, (i * 31) % 97);
    }
    text
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The explorer, given a 3,000-row file, played to the record in `name`; the record's text and the page's own
/// record of the same run.
fn explorer_record(name: &str) -> Option<(Rig, PathBuf, String, String, RunRecord)> {
    let fix = Fixture::example("csv-explorer", "program.bench");
    let rig = rig(Fixture::example("csv-explorer", "program.bench"), &["give_source"])?;
    let text = csv_3000();
    let (hash, size) = bench_rt::blob::put(text.clone().into_bytes());
    let path = rig.path(name);
    let mut script = format!(
        "REC {}\nOPEN 0\nBLOB 1 {size} {hash} {}\n",
        path.display(),
        hex(text.as_bytes())
    );
    script += "STEP 0 0\n";
    script += &rig.give("give_source", &[&hex_arg("rows.csv"), "-", "1"]);
    for _ in 0..12 {
        script += "STEP 0 0\n";
    }
    script += "CLOSE\n";
    let out = rig.play(&script);
    assert!(out.statuses("step").iter().all(|s| *s == 0), "{}", out.0);
    assert_eq!(out.statuses("give"), [0], "{}", out.0);
    let mut oracle = Headless::open(&fix, DAY1, None);
    oracle.step(&[]);
    // the blob's size is an i64, which the kit's JSON writes as digits in a string (`bench_rt::json`); the page's own
    // file pick writes it as a number (wb-core's `files.rs`), which reads the same: see the test of that below
    let file = format!(r#"{{"name":"rows.csv","media":"text/csv","blob":{{"size":"{size}","hash":"{hash}"}}}}"#);
    oracle.step(&[("source", &file)]);
    for _ in 1..12 {
        oracle.step(&[]);
    }
    let want = oracle.run.record();
    let (rec_text, got) = read(&path);
    same_as_oracle(&got, &want);
    Some((rig, path, rec_text, want.to_text(), got))
}

/// The explorer is given a 3,000-row file: the record carries the file as a blob (`blobs`: hash to base64) and
/// names it in the log by `{size, hash}`; the page's record of the same run is the same, and it replays.
#[test]
fn the_csv_explorers_picked_file_is_in_the_record_as_a_blob_and_replays() {
    let Some((_, _, native_text, page, got)) = explorer_record("explorer.json") else {
        return;
    };
    let (native, page) = (parse(&native_text).expect("json"), parse(&page).expect("json"));
    let blobs = native.get("blobs").expect("the native record has the blob");
    assert_eq!(
        canonical(blobs),
        canonical(page.get("blobs").expect("the page's record has it")),
        "the blobs: hash to base64"
    );
    assert!(matches!(blobs, Value::Object(o) if o.len() == 1), "the one file");
    let fix = Fixture::example("csv-explorer", "program.bench");
    replays(&fix, &got);
    // the page writes the size as a number: the same record, written that way, replays too
    let key = "\"size\":\"";
    let at = native_text.find(key).expect("a size");
    let (from, to) = (
        at + key.len(),
        at + key.len() + native_text[at + key.len()..].find('"').expect("closes"),
    );
    let page_text = format!(
        "{}\"size\":{}{}",
        &native_text[..at],
        &native_text[from..to],
        &native_text[to + 1..]
    );
    let page_form = RunRecord::from_json(&parse(&page_text).expect("json"));
    replays(&fix, &page_form.expect("a size as a number reads"));
}

// ---- a record that was changed is refused ----

/// `text` with the first `from` written as `to`; the edit must change it.
fn edited(text: &str, from: &str, to: &str) -> String {
    assert!(text.contains(from), "the record has `{from}`");
    text.replacen(from, to, 1)
}

/// One byte of the file changed in the record: the record does not read, and says which blob does not match its
/// hash (the page's `RunRecord::from_json`, which the page, `wb play --replay` and the replay entry all use).
#[test]
fn a_record_with_one_blob_byte_changed_is_refused_with_the_blobs_hash_named() {
    let Some((_, _, text, _, _)) = explorer_record("explorer-tamper.json") else {
        return;
    };
    let value = parse(&text).expect("json");
    let Some(Value::Object(blobs)) = value.get("blobs") else {
        panic!("no blobs in {text}")
    };
    let (hash, b64) = blobs
        .iter()
        .next()
        .map(|(h, b)| (h.clone(), b.as_str().expect("text").to_string()))
        .expect("one");
    // the first digit of the base64 is the top six bits of the file's first byte: `i` (the file starts `id,`) to `j`
    let changed = edited(
        &text,
        &format!("\"{hash}\":\"{}", &b64[..4]),
        &format!("\"{hash}\":\"{}", b64[..4].replacen('a', "b", 1).replacen('i', "j", 1)),
    );
    assert_ne!(changed, text);
    let why = RunRecord::from_json(&parse(&changed).expect("still JSON")).expect_err("a changed blob is refused");
    assert!(why.contains(&hash), "names the blob: {why}");
    assert!(why.contains("do not match its hash"), "and the mismatch: {why}");
    // and the record as it was reads
    assert!(RunRecord::from_json(&value).is_ok());
}

/// One input's value changed: the record reads (it is well formed) and the replay diverges, naming the first
/// differing interval, which ends at a step that kept a hash.
#[test]
fn a_record_with_one_input_changed_diverges_on_replay_naming_the_instant() {
    let fix = habits();
    let Some(rig) = rig(habits(), &["give_draft", "give_add", "give_check"]) else {
        return;
    };
    let path = rig.path("habits-tamper.json");
    let step = |k: i64| format!("STEP {} 0\n", DAY1 + k * 250);
    let mut script = format!("REC {}\nOPEN 0\n", path.display());
    script += &step(0);
    script += &rig.give("give_draft", &[&hex_arg("Run")]);
    script += &rig.give("give_add", &[]);
    script += &step(1);
    script += &rig.give("give_check", &["1", &DAY1_NUMBER.to_string()]);
    for k in 2..8 {
        script += &step(k);
    }
    script += "CLOSE\n";
    let out = rig.play(&script);
    assert!(out.statuses("step").iter().all(|s| *s == 0), "{}", out.0);
    let (text, got) = read(&path);
    replays(&fix, &got);
    // a habit named otherwise: the state differs from the step that takes it on
    let changed = edited(&text, "\"value\":\"Run\"", "\"value\":\"Rub\"");
    let rec = RunRecord::from_json(&parse(&changed).expect("json")).expect("a well formed record");
    let r = replay(fix.ck, &rec, RunOptions::default()).expect("replays");
    let why = r.diverged.expect("the replay diverges");
    assert!(why.message.contains("differ"), "{}", why.message);
    assert!(
        why.message.contains("1/1") || why.message.contains("7/4") || why.message.contains("0/1"),
        "names an instant: {}",
        why.message
    );
    // one of the record's own hashes changed: the same, at that step
    let first_hash = got.hashes.iter().filter_map(|h| h.hash).nth(1).expect("a second hash");
    let flipped = edited(&text, &wb_run::hex(&first_hash), &"0".repeat(64));
    let rec = RunRecord::from_json(&parse(&flipped).expect("json")).expect("reads");
    let r = replay(fix.ck, &rec, RunOptions::default()).expect("replays");
    assert!(r.diverged.is_some(), "a changed hash diverges");
}

// ---- `wb bench play --replay` on every engine ----

/// The `wb` binary, built (or found built) once for the run of the tests: the page's own verb is the judge of a
/// record, so the tests ask it. `None` when it will not build.
pub fn wb_bin() -> Option<&'static Path> {
    use std::sync::OnceLock;
    static BIN: OnceLock<Option<PathBuf>> = OnceLock::new();
    BIN.get_or_init(|| {
        let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
        let out = Command::new(cargo)
            .args(["build", "-p", "wb-cli", "--message-format=json"])
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .stderr(Stdio::null())
            .output()
            .ok()?;
        String::from_utf8_lossy(&out.stdout).lines().find_map(|l| {
            let v = parse(l).ok()?;
            let exe = v.get("executable")?.as_str()?;
            (v.get("target")?.get("name")?.as_str() == Some("wb")).then(|| PathBuf::from(exe))
        })
    })
    .as_deref()
}

/// `wb bench play <file> --replay <record> --engine <engine>`: its exit code and its words.
pub fn cli_replay(file: &Path, record: &Path, engine: &str) -> (i32, String) {
    let wb = wb_bin().expect("the wb binary builds");
    let out = Command::new(wb)
        .args(["bench", "play"])
        .arg(file)
        .arg("--replay")
        .arg(record)
        .args(["--engine", engine])
        .output()
        .expect("runs wb");
    (
        out.status.code().unwrap_or(-1),
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

fn example_file(dir: &str, file: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(dir)
        .join(file)
}

/// A source written to a file of its own, as `wb` reads it.
pub fn written(rig: &Rig, name: &str, source: &str) -> PathBuf {
    let path = rig.path(name);
    std::fs::write(&path, format!("bench 1\n{source}\n")).expect("write");
    path
}

/// The native records of the explorer (a picked 3,000-row file), the habit tracker (two days), the numeric tick
/// Program and `epidemic` replay with exit 0 under `wb bench play --replay` on the tree, wasm and c engines,
/// and a record with one blob byte changed is refused by the verb, naming the blob.
#[test]
#[ignore = "prerelease"]
fn native_records_replay_with_exit_0_under_wb_play_on_tree_wasm_and_c() {
    if wb_bin().is_none() {
        panic!("the wb binary does not build, so no record can be judged by it");
    }
    let Some((_, explorer, explorer_text, _, _)) = explorer_record("explorer-cli.json") else {
        return;
    };
    let rig_h = rig(habits(), &["give_draft", "give_add", "give_check"]).expect("a compiler");
    let (day1, day2, _) = habits_two_days(&rig_h);
    let rig_w = rig(Fixture::source("walk", WALK), &[]).expect("a compiler");
    let walk = rig_w.path("walk-cli.json");
    let mut script = format!("REC {}\nOPEN 42\n", walk.display());
    for _ in 0..14 {
        script += "STEP 0 0\n";
    }
    script += "CLOSE\n";
    rig_w.play(&script);
    let rig_e = rig(Fixture::example("epidemic", "epidemic.bench"), &[]).expect("a compiler");
    let epidemic = rig_e.path("epidemic-cli.json");
    rig_e.play(&format!("REC {}\nOPEN 7\nCLOSE\n", epidemic.display()));
    let walk_file = written(&rig_w, "walk.bench", WALK);

    let cases = [
        (
            "the explorer's file",
            example_file("csv-explorer", "program.bench"),
            explorer.clone(),
        ),
        ("habits, day 1", example_file("habit-tracker", "habits.bench"), day1),
        ("habits, day 2", example_file("habit-tracker", "habits.bench"), day2),
        ("a numeric tick Program", walk_file, walk),
        ("epidemic", example_file("epidemic", "epidemic.bench"), epidemic),
    ];
    for engine in ["tree", "wasm", "c"] {
        for (what, file, record) in &cases {
            let (code, said) = cli_replay(file, record, engine);
            assert_eq!(code, 0, "{what} on {engine}:\n{said}");
            assert!(said.contains("same state hashes"), "{what} on {engine}: {said}");
        }
    }

    // one byte of the file changed: refused, naming the blob's hash, whatever the engine
    let value = parse(&explorer_text).expect("json");
    let Some(Value::Object(blobs)) = value.get("blobs") else {
        panic!("blobs")
    };
    let (hash, b64) = blobs.iter().next().expect("a blob");
    let b64 = b64.as_str().expect("text");
    let first = if b64.starts_with('a') { "b" } else { "a" };
    let changed = explorer_text.replacen(&b64[..4], &format!("{first}{}", &b64[1..4]), 1);
    let tampered = explorer.with_file_name("explorer-cli-tampered.json");
    std::fs::write(&tampered, changed).expect("write");
    for engine in ["tree", "wasm", "c"] {
        let (code, said) = cli_replay(&example_file("csv-explorer", "program.bench"), &tampered, engine);
        assert_ne!(code, 0, "{engine}: {said}");
        assert!(said.contains(hash.as_str()), "{engine} names the blob: {said}");
    }
}

// ---- the verb layer the page's core links ----

/// What the page core hands the `wb` verbs: the one open document and the packages, and (the page reads no files,
/// so this host serves the one a test names) a record. `wb-core`'s `run.rs` calls `wb_commands::run_cli` with such a
/// host for every `wb` command the page runs.
struct PageHost {
    name: String,
    text: String,
    record: (String, Vec<u8>),
    sources: bench_check::MemorySources,
}

impl bench_check::SourceProvider for PageHost {
    fn file(&self, _path: &str) -> Option<String> {
        None
    }
    fn package(&self, _name: &str) -> Option<String> {
        None
    }
    fn package_paths(&self, name: &str) -> Option<Vec<String>> {
        self.sources.package_paths(name)
    }
    fn package_file(&self, name: &str, path: &str) -> Option<String> {
        self.sources.package_file(name, path)
    }
    fn data_file(&self, package: Option<&str>, path: &str) -> Option<&[u8]> {
        self.sources.data_file(package, path)
    }
    fn data_glob(&self, package: Option<&str>, pattern: &str) -> Option<Vec<String>> {
        self.sources.data_glob(package, pattern)
    }
}

impl wb_commands::Host for PageHost {
    fn read_entry(&self, path: &str) -> Result<String, String> {
        (path == self.name)
            .then(|| self.text.clone())
            .ok_or_else(|| "no such document".into())
    }
    fn read_bytes(&self, path: &str) -> Result<Vec<u8>, String> {
        (path == self.record.0)
            .then(|| self.record.1.clone())
            .ok_or_else(|| "the page reads no files".into())
    }
    fn write_file(&self, _path: &str, _bytes: &[u8]) -> Result<(), String> {
        Err("the page writes no files".into())
    }
}

/// The native record is replayed by the command the page core runs for `wb bench play --replay`
/// (`wb_commands::run_cli`, over a host that holds one document the way the page's does): exit 0, `same state
/// hashes`; a record with a hash changed is exit 1 naming the interval. This is the nearest the page core has to
/// a replay entry: `wb-wasm` exports `live_record` to write the page's own record and a recovery replay of a log
/// (`live_replay`), and no call that loads a record, so a record is not replayed by the compiled core itself (the
/// README, "The record").
#[test]
fn the_verb_layer_the_page_core_links_replays_a_native_record_as_wb_does() {
    let Some(rig) = rig(Fixture::source("walk", WALK), &[]) else {
        return;
    };
    let path = rig.path("walk-page.json");
    let mut script = format!("REC {}\nOPEN 9\n", path.display());
    for _ in 0..10 {
        script += "STEP 0 0\n";
    }
    script += "CLOSE\n";
    rig.play(&script);
    let record = std::fs::read(&path).expect("the record");
    let host = |bytes: Vec<u8>| PageHost {
        name: "main.bench".into(),
        text: format!("bench 1\n{WALK}\n"),
        record: ("walk.json".into(), bytes),
        sources: bench_check::MemorySources::new(),
    };
    let args: Vec<String> = ["bench", "play", "main.bench", "--replay", "walk.json"]
        .iter()
        .map(|s| (*s).to_string())
        .collect();
    let out = wb_commands::run_cli(&args, &host(record.clone()));
    assert_eq!(out.exit, wb_commands::Exit::Ok, "{out:?}");
    assert!(out.stdout.contains("same state hashes"), "{}", out.stdout);
    // the end hash changed: not the same run
    let (_, got) = read(&path);
    let last = wb_run::hex(&got.hashes.last().and_then(|h| h.hash).expect("an end hash"));
    let text = String::from_utf8(record).expect("utf-8");
    let flipped = text.replacen(&last, &"f".repeat(64), 1);
    let out = wb_commands::run_cli(&args, &host(flipped.into_bytes()));
    assert_eq!(out.exit, wb_commands::Exit::No, "{out:?}");
    assert!(out.stderr.contains("N005") && out.stderr.contains("9/4"), "{out:?}");
}

// ---- what the record refuses and what it survives ----

/// A sink that refuses ends the record, once and through `note`; the run goes on and closes.
#[test]
fn a_sink_that_refuses_ends_the_record_and_not_the_run() {
    let Some(rig) = rig(Fixture::source("walk", WALK), &[]) else {
        return;
    };
    let path = rig.path("refused.json");
    let mut script = format!("REC {}\nFAIL\nOPEN 1\n", path.display());
    for _ in 0..6 {
        script += "STEP 0 0\n";
    }
    script += "CLOSE\n";
    let out = rig.play(&script);
    assert_eq!(out.statuses("open"), [0], "{}", out.0);
    assert_eq!(out.statuses("step"), [0; 6], "the run goes on: {}", out.0);
    assert_eq!(out.statuses("close"), [0]);
    let said: Vec<_> = out.notes().into_iter().filter(|(c, _)| c == "record").collect();
    assert_eq!(said.len(), 1, "said once: {}", out.0);
    assert!(said[0].1.contains("incomplete"), "{}", out.0);
}
