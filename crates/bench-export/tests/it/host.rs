//! Host calls in the C run (`src/host.rs`, the host half of `c/session.c`): the wall clock a step reads, the
//! kept (`persist`) values, a file's blob, the accept rule, the caps and `Save`, all through the run's own
//! `wb_host` table, held to `wb-run` (what `wb run --store --now` runs) and to `wb-ui`'s accept rule as oracles.
//!
//! The driver is a C program over the generated unit and an in-memory host table of its own (a store, some
//! blobs, a save log) that reads one command a line from stdin: it can hold two runs at once, each with its
//! own table, and says every status, note, store call and save as it goes.

use crate::cc::{compile, compilers};
use crate::fixtures::Fixture;
use crate::ports::{Built, build, compile_driver};
use std::io::Write;
use std::process::{Command, Stdio};
use wb_base::Value;
use wb_base::json::{canonical, parse};
use wb_run::{Input, Outcome, Run, RunOptions, Seconds, WallReading};

/// 2026-12-12T12:00:00Z, in milliseconds: its local day in zone UTC is 20799.
pub const DAY1: i64 = 1_797_076_800_000;
/// The next day at the same hour (day 20800).
pub const DAY2: i64 = DAY1 + 86_400_000;
pub const DAY1_NUMBER: i64 = 20799;

const DRIVER: &str = r#"
#define _DEFAULT_SOURCE 1
#define WB_TEST_HOOKS 1
#include "@P@.c"
#include <stdio.h>
#include <stdlib.h>
#include "hash.h"
#include <sys/resource.h>
@DESC@
typedef struct { char hash[65]; int64_t size; int id; uint8_t *data; } mb;
typedef struct {
  char *doc; size_t doc_len;
  int unreadable, reads, writes, refuse_write;
  mb blobs[32]; int nb;
  int save_mode;
  int has_blob_size, has_blob_read, has_store_read, has_store_write, has_save, has_host;
  wb_host h;
} mhost;

static mhost hosts[2];
static @P@_run *runs[2];
static unsigned char *bufs[2];
static int cur;
static size_t bufsize = (size_t)1 << 22;
static int zeroed;

static void hex(const uint8_t *b, size_t n) { size_t i; for (i = 0; i < n; i++) printf("%02x", b[i]); }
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

static mb *find(mhost *m, const char *hash) {
  int i;
  for (i = 0; i < m->nb; i++) if (strcmp(m->blobs[i].hash, hash) == 0) return &m->blobs[i];
  return NULL;
}
static int64_t cb_size(void *ctx, const char *hash) { mb *b = find((mhost *)ctx, hash); return b ? b->size : -1; }
static int cb_read(void *ctx, const char *hash, int64_t from, uint8_t *to, size_t n) {
  mb *b = find((mhost *)ctx, hash); size_t i;
  if (!b || from < 0 || from + (int64_t)n > b->size) return 1;
  for (i = 0; i < n; i++) to[i] = b->data ? b->data[from + (int64_t)i] : (uint8_t)((b->id * 31 + from + (int64_t)i) & 0xff);
  return 0;
}
static int cb_store_read(void *ctx, const char *program, wb_text *json) {
  mhost *m = (mhost *)ctx; (void)program;
  m->reads++;
  if (m->unreadable) return 1;
  json->utf8 = m->doc ? m->doc : ""; json->len = m->doc_len;
  return 0;
}
static int cb_store_write(void *ctx, const char *program, const char *json, size_t len) {
  mhost *m = (mhost *)ctx; (void)program;
  m->writes++;
  if (m->refuse_write) return 1;
  free(m->doc); m->doc = malloc(len + 1); memcpy(m->doc, json, len); m->doc[len] = 0; m->doc_len = len;
  return 0;
}
static wb_outcome cb_save(void *ctx, const char *name, const char *media, const uint8_t *bytes, size_t len, char *why, size_t cap) {
  mhost *m = (mhost *)ctx; size_t i; unsigned long sum = 0;
  for (i = 0; i < len; i++) sum = sum * 31 + bytes[i];
  printf("save %s %s %zu %lu\n", name, media, len, sum);
  if (m->save_mode == 4) { snprintf(why, cap, "the disk is full"); return WB_FAILED; }
  return m->save_mode == 0 ? WB_DONE : m->save_mode == 1 ? WB_NOT_OFFERED : m->save_mode == 2 ? WB_DECLINED : WB_TOO_LARGE;
}
static void cb_note(void *ctx, const char *code, const char *message) { (void)ctx; printf("note %s %s\n", code, message); }

static const wb_host *table(mhost *m) {
  if (!m->has_host) return NULL;
  m->h.ctx = m;
  m->h.blob_size = m->has_blob_size ? cb_size : NULL;
  m->h.blob_read = m->has_blob_read ? cb_read : NULL;
  m->h.store_read = m->has_store_read ? cb_store_read : NULL;
  m->h.store_write = m->has_store_write ? cb_store_write : NULL;
  m->h.save = m->has_save ? cb_save : NULL;
  return &m->h;
}

static wb_Blob blob_of(int id) {
  wb_Blob b; mb *m = NULL; int i;
  memset(&b, 0, sizeof b);
  for (i = 0; i < hosts[cur].nb; i++) if (hosts[cur].blobs[i].id == id) m = &hosts[cur].blobs[i];
  if (m) { b.size = m->size; snprintf(b.hash, sizeof b.hash, "%s", m->hash); }
  else { b.size = 1; snprintf(b.hash, sizeof b.hash, "%064x", 0xdeadu); }
  return b;
}
static wb_Blob blobtmp;
static __attribute__((unused)) const wb_Blob *blob_arg(void) { blobtmp = blob_of(atoi(tok())); return &blobtmp; }

static void report(void) {
  uint8_t out[32]; bh_frame frames[256];
  @P@_run *run = runs[cur];
  int r;
  if (!run) return;
  r = bh_state_hash(&st_desc, run->bs.x.mem, run->bs.x.mem_len, bs_@P@_prog.state_home, frames, 256, out);
  printf("H "); if (r) printf("E%d", r); else hex(out, 32);
  printf(" L %u\n", @P@_test_live(run));
}

int main(int argc, char **argv) {
  static char line[1 << 19];
  wb_options o;
  int i;
  if (argc > 1) bufsize = (size_t)atol(argv[1]);
  for (i = 0; i < 2; i++) {
    hosts[i].has_blob_size = hosts[i].has_blob_read = hosts[i].has_store_read = hosts[i].has_store_write = hosts[i].has_save = hosts[i].has_host = 1;
  }
  memset(&o, 0, sizeof o);
  o.note = cb_note;
  while (fgets(line, sizeof line, stdin)) {
    wb_status s;
    cursor = line;
    if (!strtok(cursor, " \n")) continue;
    {
      char cmd[32]; snprintf(cmd, sizeof cmd, "%s", line);
      cursor = NULL;
      if (!strcmp(cmd, "USE")) { cur = atoi(tok()); }
      else if (!strcmp(cmd, "OPEN")) {
        size_t size = bufsize;
        o.buffer_zeroed = zeroed;
        bufs[cur] = zeroed ? calloc(size + 3, 1) : malloc(size + 3);
        s = @P@_open(bufs[cur] + 3, size, table(&hosts[cur]), &o, &runs[cur]);
        printf("open %d\n", s);
        report();
      }
      else if (!strcmp(cmd, "STEP")) {
        wb_WallTime now; now.epochMs = strtoll(tok(), NULL, 10); now.offsetMinutes = (int32_t)atoi(tok());
        (void)now;
        s = @STEP@;
        printf("step %d\n", s);
        report();
      }
      else if (!strcmp(cmd, "G")) {
        int k = atoi(tok());
        switch (k) {
@CASES@
        default: s = WB_BAD_CALL; break;
        }
        printf("give %d\n", s);
      }
      else if (!strcmp(cmd, "BLOB")) {
        mhost *m = &hosts[cur]; mb *b = &m->blobs[m->nb++];
        const char *given;
        b->id = atoi(tok()); b->size = strtoll(tok(), NULL, 10);
        snprintf(b->hash, sizeof b->hash, "%064x", (unsigned)(b->id + 1));
        given = tok();
        if (strlen(given) == 64) snprintf(b->hash, sizeof b->hash, "%s", given);
        b->data = NULL;
        {
          const char *t = tok();
          if (strlen(t) > 1 && !(t[0] == '0' && t[1] == 0)) {
            size_t n = 0; b->data = malloc(strlen(t) / 2 + 1);
            for (; t[0] && t[1]; t += 2) { char h[3] = {t[0], t[1], 0}; b->data[n++] = (uint8_t)strtol(h, NULL, 16); }
          }
        }
      }
      else if (!strcmp(cmd, "STORE")) {
        const char *t = tok(); size_t n = 0; free(hosts[cur].doc);
        hosts[cur].doc = malloc(strlen(t) / 2 + 2);
        if (!(t[0] == '-' && t[1] == 0)) for (; t[0] && t[1]; t += 2) { char h[3] = {t[0], t[1], 0}; hosts[cur].doc[n++] = (char)strtol(h, NULL, 16); }
        hosts[cur].doc[n] = 0; hosts[cur].doc_len = n;
      }
      else if (!strcmp(cmd, "ZERO")) zeroed = 1; /* the next opens promise a zero buffer (calloc'd) */
      else if (!strcmp(cmd, "RSS")) { /* the process's peak resident size, in bytes */
        struct rusage ru; getrusage(RUSAGE_SELF, &ru);
#ifdef __APPLE__
        printf("rss %lu\n", (unsigned long)ru.ru_maxrss);
#else
        printf("rss %lu\n", (unsigned long)ru.ru_maxrss * 1024ul);
#endif
      }
      else if (!strcmp(cmd, "TEXT")) { wb_text t; @TEXT@ }
      else if (!strcmp(cmd, "UNREADABLE")) hosts[cur].unreadable = 1;
      else if (!strcmp(cmd, "REFUSE")) hosts[cur].refuse_write = 1;
      else if (!strcmp(cmd, "NULL")) {
        const char *w = tok();
        mhost *m = &hosts[cur];
        if (!strcmp(w, "blob_size")) m->has_blob_size = 0;
        else if (!strcmp(w, "blob_read")) m->has_blob_read = 0;
        else if (!strcmp(w, "store_read")) m->has_store_read = 0;
        else if (!strcmp(w, "store_write")) m->has_store_write = 0;
        else if (!strcmp(w, "save")) m->has_save = 0;
        else if (!strcmp(w, "host")) m->has_host = 0;
      }
      else if (!strcmp(cmd, "SAVEMODE")) hosts[cur].save_mode = atoi(tok());
      else if (!strcmp(cmd, "DUMP")) {
        printf("doc "); if (hosts[cur].doc) hex((const uint8_t *)hosts[cur].doc, hosts[cur].doc_len); else printf("-");
        printf("\ncounts %d %d\n", hosts[cur].reads, hosts[cur].writes);
      }
      else if (!strcmp(cmd, "R")) report();
      else if (!strcmp(cmd, "CLOSE")) { printf("close %d\n", @P@_close(runs[cur])); }
    }
  }
  return 0;
}
"#;

/// One program built with the driver.
pub struct Rig {
    pub fix: Fixture,
    pub bin: std::path::PathBuf,
    pub gives: Vec<String>,
}

pub fn state_desc(fix: &Fixture) -> String {
    let lang = wb_run::language_of(fix.ck, &fix.eval, &fix.program).expect("language");
    let (sess, ir) = fix.open();
    let (_, ty, _) = sess.memory();
    bench_export::desc::describe(fix.ck, lang.state_ty.expect("state"), &ir.types, ty)
        .expect("descriptor")
        .to_c("st")
}

/// The driver's `G` cases: the gives and sets the header declares, by the order of `gives`.
pub fn cases(b: &Built, gives: &[&str]) -> String {
    let p = &b.prefix;
    let mut out = String::new();
    for (k, func) in gives.iter().enumerate() {
        let name = format!("{p}_{func}");
        let proto =
            b.s.header
                .protos
                .iter()
                .find(|x| x.name == name)
                .unwrap_or_else(|| panic!("no {name}"));
        let mut args = String::new();
        for a in &proto.params[1..] {
            let conv = match a.ty.as_str() {
                "double" | "float" => format!("({})strtod(tok(), NULL)", a.ty),
                "bool" => "(bool)atoi(tok())".to_string(),
                "const char *" => "text_arg()".to_string(),
                "const wb_Blob *" => "blob_arg()".to_string(),
                t if t.starts_with("int") || t.starts_with("uint") => format!("({t})strtoll(tok(), NULL, 10)"),
                t => format!("({t})atoi(tok())"),
            };
            args.push_str(&format!(", {conv}"));
        }
        out.push_str(&format!("        case {k}: s = {name}(runs[cur]{args}); break;\n"));
    }
    out
}

/// Builds `fix` with the driver; `None` when the machine has no C compiler.
pub fn rig(mut fix: Fixture, gives: &[&str], flags: &[&str]) -> Option<Rig> {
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
            format!("{p}_step(runs[cur], now)")
        } else {
            format!("{p}_step(runs[cur])")
        }
    } else {
        "WB_BAD_CALL".to_string()
    };
    let text = if b.s.header.protos.iter().any(|x| x.name == format!("{p}_text")) {
        format!(
            "s = {p}_text(runs[cur], &t); if (s != WB_OK) printf(\"text %d\\n\", s); else {{ printf(\"T \"); hex((const uint8_t *)t.utf8, t.len); printf(\"\\n\"); }}"
        )
    } else {
        "(void)t;".to_string()
    };
    let main = DRIVER
        .replace("@P@", &p)
        .replace("@DESC@", &state_desc(&fix))
        .replace("@CASES@", &cases(&b, gives))
        .replace("@TEXT@", &text)
        .replace("@STEP@", &step);
    let bin = compile_driver(&b, &main, &exe, flags);
    Some(Rig {
        fix,
        bin,
        gives: gives.iter().map(|s| (*s).to_string()).collect(),
    })
}

impl Rig {
    /// Runs the script; the driver's whole output.
    pub fn play(&self, script: &str) -> Out {
        self.play_in(1 << 22, script)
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
        // written from a thread: the driver may fill its output pipe (a 64 KiB document dumped as hex) before it has
        // read the rest of the script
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
        let k = self
            .gives
            .iter()
            .position(|g| g == func)
            .unwrap_or_else(|| panic!("{func} is not a give of this rig"));
        format!("G {k} {}\n", args.join(" "))
    }
}

/// A driver's output.
pub struct Out(pub String);

impl Out {
    /// The statuses of `kind` lines (`open`, `step`, `give`, `close`), in order.
    pub fn statuses(&self, kind: &str) -> Vec<u32> {
        let key = format!("{kind} ");
        self.0
            .lines()
            .filter_map(|l| l.strip_prefix(&key))
            .map(|n| n.parse().expect("status"))
            .collect()
    }

    /// The state hashes of the reports, in order.
    pub fn hashes(&self) -> Vec<String> {
        self.0
            .lines()
            .filter_map(|l| l.strip_prefix("H "))
            .map(|l| l.split_once(" L ").expect("H line").0.to_string())
            .collect()
    }

    /// The notes the run said: `(code, message)`.
    pub fn notes(&self) -> Vec<(String, String)> {
        self.0
            .lines()
            .filter_map(|l| l.strip_prefix("note "))
            .map(|l| {
                let (c, m) = l.split_once(' ').unwrap_or((l, ""));
                (c.to_string(), m.to_string())
            })
            .collect()
    }

    /// The store documents `DUMP` printed, as text (`None` for none).
    pub fn docs(&self) -> Vec<Option<String>> {
        self.0
            .lines()
            .filter_map(|l| l.strip_prefix("doc "))
            .map(|h| {
                (h != "-").then(|| {
                    let bytes: Vec<u8> = (0..h.len() / 2)
                        .map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).expect("hex"))
                        .collect();
                    String::from_utf8(bytes).expect("utf-8")
                })
            })
            .collect()
    }

    /// `(reads, writes)` of each `DUMP`.
    pub fn counts(&self) -> Vec<(u32, u32)> {
        self.0
            .lines()
            .filter_map(|l| l.strip_prefix("counts "))
            .map(|l| {
                let (r, w) = l.split_once(' ').expect("counts");
                (r.parse().expect("reads"), w.parse().expect("writes"))
            })
            .collect()
    }

    /// The saves the host table was asked for: `(name, media, length, sum)`.
    pub fn saves(&self) -> Vec<(String, String, usize, u64)> {
        self.0
            .lines()
            .filter_map(|l| l.strip_prefix("save "))
            .map(|l| {
                let f: Vec<&str> = l.split(' ').collect();
                (
                    f[0].to_string(),
                    f[1].to_string(),
                    f[2].parse().expect("len"),
                    f[3].parse().expect("sum"),
                )
            })
            .collect()
    }
}

/// Text as the driver's argument: hex, or `-` for none.
pub fn hex_arg(s: &str) -> String {
    if s.is_empty() {
        "-".to_string()
    } else {
        s.bytes().map(|b| format!("{b:02x}")).collect()
    }
}

// ---- the oracle: wb-run's run of the Program, as `wb run --store --now` plays it ----

/// A run of the Program the way the headless verb makes one: the store read before the first instant, the
/// clock simulated from the `--now` reading, the kept values asked for after each step.
pub struct Headless {
    pub run: Run<'static>,
    /// Steps taken so far; the next instant is `steps * period`.
    pub steps: i64,
    period: Seconds,
    now: i64,
    /// Whole milliseconds of the last instant that stepped.
    prev_ms: i64,
    pub doc: Value,
    pub notes: Vec<String>,
    /// What the host answers a `Save` with.
    pub save: wb_run::Outcome,
    /// The requests the steps pushed, as `(name, media, bytes' length)`.
    pub saved: Vec<(String, String, usize)>,
}

impl Headless {
    /// `now_ms` is the clock at T = 0 (`--now`); `doc` the store's object for the Program (`None`: the store was not
    /// read).
    pub fn open(fix: &Fixture, now_ms: i64, doc: Option<&Value>) -> Headless {
        let mut run = Run::start(fix.ck, &fix.program, RunOptions::default()).expect("the oracle starts");
        let period = run.clock().period().expect("a tick clock");
        let mut notes = Vec::new();
        if let Some(doc) = doc {
            run.restore_kept(doc).expect("restores");
            notes.extend(run.notes().iter().map(|n| format!("{} {}", n.code, n.message)));
        }
        Headless {
            run,
            steps: 0,
            period,
            now: now_ms,
            prev_ms: 0,
            save: wb_run::Outcome::Done,
            saved: Vec::new(),
            doc: doc.cloned().unwrap_or_else(|| Value::object::<&str>([])),
            notes,
        }
    }

    /// The instant the next step makes, and the clock at it.
    fn at(&self) -> (Seconds, i64) {
        let t = self.period.times(self.steps).expect("time");
        let ms = t.floor_div(Seconds::MILLI);
        (t, self.now + ms)
    }

    /// Runs the next instant with `inputs` (name, JSON text) given at it; the state hash after it.
    pub fn step(&mut self, inputs: &[(&str, &str)]) -> String {
        let (_, clock) = self.at();
        self.step_at(clock, 0, inputs)
    }

    /// [`step`](Self::step) with the caller's clock reading `epoch_ms` and zone `offset` at this instant. The run's own
    /// T is the last instant's when the host looks at the clock, so the reading it is told is the clock as it stood
    /// then (a step ago), which is what the C run compares at the new instant's T.
    pub fn step_at(&mut self, epoch_ms: i64, offset: i32, inputs: &[(&str, &str)]) -> String {
        let (t, _) = self.at();
        let ms = t.floor_div(Seconds::MILLI);
        self.run
            .observe_wall(WallReading {
                epoch_ms: epoch_ms - (ms - self.prev_ms),
                offset_minutes: offset,
            })
            .expect("clock");
        self.prev_ms = ms;
        for (name, json) in inputs {
            self.run
                .input(Input::event(t, name, parse(json).expect("json")))
                .unwrap_or_else(|e| panic!("{name}: {e:?}"));
        }
        self.run.run_until(t).expect("steps");
        self.steps += 1;
        for asked in self.run.take_requests() {
            let field = |n: &str| asked.request.get(n).and_then(Value::as_str).unwrap_or("").to_string();
            self.saved.push((
                field("name"),
                field("media"),
                asked.bytes(&["bytes"]).map_or(0, |b| b.len()),
            ));
            let _ = self.run.answer(&asked, &self.save);
        }
        if let Some(kept) = self.run.take_kept() {
            let Value::Object(fields) = kept else {
                panic!("kept values are an object")
            };
            let mut merged = match &self.doc {
                Value::Object(o) => o.iter().map(|(k, v)| (k.clone(), v.clone())).collect::<Vec<_>>(),
                _ => Vec::new(),
            };
            for (k, v) in fields.iter() {
                merged.retain(|(n, _)| n != k);
                merged.push((k.clone(), v.clone()));
            }
            self.doc = Value::object(merged.iter().map(|(k, v)| (k.as_str(), v.clone())));
        }
        wb_run::hex(&self.run.hashes().last().expect("a step").hash.expect("a hash"))
    }
}

fn run_clock(rig: &Rig, k: i64, base: i64) -> i64 {
    // the habit tracker ticks every quarter second
    let _ = rig;
    base + k * 250
}

pub fn habits() -> Fixture {
    Fixture::example("habit-tracker", "habits.bench")
}

/// habit-tracker through generated C with a clock that is a fixed reading plus the run's own time, against the
/// headless run with `--now` and `--store`, over two simulated days.
#[test]
fn habit_tracker_over_two_days_equals_the_headless_run_with_a_store_and_a_now() {
    let fix = habits();
    let Some(rig) = rig(
        habits(),
        &["give_draft", "give_add", "give_check"],
        &["-O1", "-fsanitize=address,undefined", "-fno-sanitize-recover=undefined"],
    ) else {
        return;
    };
    let draft = |s: &str| rig.give("give_draft", &[&hex_arg(s)]);
    let add = || rig.give("give_add", &[]);
    let check = |id: i64, day: i64| rig.give("give_check", &[&id.to_string(), &day.to_string()]);
    let step = |k: i64, base: i64| format!("STEP {} 0\n", run_clock(&rig, k, base));

    // day 1: the first open finds an empty store; the Program is given two habits and two checks
    let mut script = String::from("OPEN\n");
    script += &step(0, DAY1);
    script += &draft("Run");
    script += &add();
    script += &step(1, DAY1);
    script += &draft("Read");
    script += &add();
    script += &step(2, DAY1);
    script += &check(1, DAY1_NUMBER);
    script += &step(3, DAY1);
    script += &check(2, DAY1_NUMBER);
    script += &step(4, DAY1);
    script += "DUMP\nCLOSE\n";
    // day 2: a second open of the same store, a day later
    script += "OPEN\n";
    script += &step(0, DAY2);
    script += &check(1, DAY1_NUMBER + 1);
    script += &step(1, DAY2);
    script += &step(2, DAY2);
    script += "DUMP\nCLOSE\n";
    let out = rig.play(&script);
    assert!(out.statuses("open").iter().all(|s| *s == 0), "{}", out.0);
    assert!(
        out.statuses("step").iter().all(|s| *s == 0),
        "every step kept: {}",
        out.0
    );
    assert_eq!(out.statuses("give"), [0; 7], "{}", out.0);

    // the oracle: the same two days with a store object between them
    let mut hashes = Vec::new();
    let mut day1 = Headless::open(&fix, DAY1, Some(&Value::object::<&str>([])));
    hashes.push(day1.step(&[]));
    hashes.push(day1.step(&[("draft", r#"{"value":"Run"}"#), ("add", "{}")]));
    hashes.push(day1.step(&[("draft", r#"{"value":"Read"}"#), ("add", "{}")]));
    hashes.push(day1.step(&[("check", &format!(r#"{{"id":1,"day":{DAY1_NUMBER}}}"#))]));
    hashes.push(day1.step(&[("check", &format!(r#"{{"id":2,"day":{DAY1_NUMBER}}}"#))]));
    let mut day2 = Headless::open(&fix, DAY2, Some(&day1.doc));
    hashes.push(day2.step(&[]));
    hashes.push(day2.step(&[("check", &format!(r#"{{"id":1,"day":{}}}"#, DAY1_NUMBER + 1))]));
    hashes.push(day2.step(&[]));

    // the C run's reports: the open's, then each step's, in order (the open of day 2 is a report too)
    let c = out.hashes();
    let steps: Vec<&String> = c
        .iter()
        .enumerate()
        .filter(|(i, _)| ![0, 6].contains(i))
        .map(|(_, h)| h)
        .collect();
    assert_eq!(steps.len(), hashes.len(), "{c:?}");
    for (i, (got, want)) in steps.iter().zip(&hashes).enumerate() {
        assert_eq!(*got, want, "step {i} of the two days");
    }
    // the first open's store was written and is what the oracle keeps; the second open read it
    let docs = out.docs();
    let kept = docs[0].as_deref().expect("a store after day 1");
    assert_eq!(
        canonical(&parse(kept).expect("json")),
        canonical(&day1.doc),
        "the store after day 1 is the headless store file"
    );
    assert_ne!(kept, "{}", "habits were kept");
    assert_eq!(
        canonical(&parse(docs[1].as_deref().expect("a store after day 2")).expect("json")),
        canonical(&day2.doc),
        "and after day 2"
    );
    // the second open found the first's values: its report before any step is the day-1 state, not `init`'s
    assert_ne!(c[6], c[0], "the second open did not start from init's state: {c:?}");
    let (reads, writes) = out.counts()[1];
    assert!(
        reads >= 2 && writes >= 1,
        "each open read the store once ({reads}, {writes})"
    );
}

/// A notes Program of its own (not a game, not an example): kept notes and a count, a `.file` Control that
/// takes images, text and Markdown, the wall clock, and `Save` with its outcome.
pub const NOTES: &str = r#"
use host { File, Save, Saved, WallTime, localDay }
use view { Node, View, text }

record Note { text: String = "" }
record Clear {}
record Export { name: String = "notes.txt" }

record State {
  persist notes: [String max 100] = [],
  persist total: int = 0,
  day: int = 0,
  picked: int = 0,
  size: i64 = 0,
  name: String = "",
  media: String = "",
  saved: int = 0,
  declined: int = 0,
  tooLarge: int = 0,
  failed: String = "",
}

pub builder Notes {}

pub language Notes {
  fn clock(p: Notes) -> Clock { return .tick(seconds: 1) }
  fn init(p: Notes) -> State { return State() }
  fn step(st: inout State, p: Notes, now: WallTime, note: [Note max 4], clear: [Clear max 1], export: [Export max 1], source: [File last 1], saves: inout [Save max 1], saved: [Saved max 1]) {
    st.day = int(localDay(now))
    for n in note {
      st.notes.push(n.text)
      st.total += 1
    }
    for _ in clear {
      st.notes = []
    }
    for f in source {
      st.picked += 1
      st.size = f.blob.size
      st.name = f.name
      st.media = f.media
    }
    for e in export {
      saves.push(Save(name: e.name, media: "text/plain", bytes: Bytes([104, 105])))
    }
    for s in saved {
      match s {
        .done(request) => { st.saved += 1 }
        .refused(request, why) => {
          if why == .tooLarge {
            st.tooLarge += 1
          } else {
            st.declined += 1
          }
        }
        .failed(request, why) => { st.failed = why }
      }
    }
  }
}

pub ui Notes {
  page = .pane(view: shown)

  /// Pick a file
  control source = .file(accept: ["image/*", "text/plain", ".md"])

  /// The notes
  fn shown(st: State, p: Notes, v: View) -> Node {
    return text("notes")
  }
}

pub let notes = Notes()
"#;

pub fn notes() -> Fixture {
    Fixture::source("notes", NOTES)
}

#[test]
fn the_notes_program_builds_and_opens() {
    let Some(rig) = rig(notes(), &["give_note", "give_source", "give_export"], &["-O1"]) else {
        return;
    };
    let out = rig.play("OPEN\nSTEP 1797076800000 0\n");
    assert_eq!(out.statuses("open"), [0], "{}", out.0);
}

// ---------------------------------------------------------------------------------------------------------------

pub const SAN: &[&str] = &["-O1", "-fsanitize=address,undefined", "-fno-sanitize-recover=undefined"];

pub const E0: i64 = 1_767_268_800_000;

/// The wall clock's own Program (the shape of wb-run's `wall_clock` test): every step keeps what it read.
pub const WALL: &str = r#"
use host { WallTime, localMs }
record State { seen: [i64 max 64] = [], offset: int = 0, steps: int = 0 }
pub builder B { x: int = 0 }
pub language B {
  fn clock(p: B) -> Clock { return .tick(seconds: 1.0) }
  fn init(p: B) -> State { return State() }
  fn step(st: inout State, p: B, w: WallTime) {
    st.seen.push(localMs(w))
    st.offset = w.offsetMinutes
    st.steps += 1
  }
}
pub let b = B()
"#;

/// `[host.date-log]`: the clock the caller reads is logged once, and again only when it is more than a second off
/// what the log implies or its zone moves; a reading that is close changes nothing a step sees.
#[test]
fn the_wall_clock_is_logged_once_and_again_only_on_drift_or_a_new_zone() {
    let Some(rig) = rig(Fixture::source("wall", WALL), &[], SAN) else {
        return;
    };
    // (the caller's clock at step k, T = k seconds; its zone)
    let readings: [(i64, i32); 9] = [
        (E0, 0),                      // the first reading is logged
        (E0 + 1000 + 300, 0),         // 300 ms fast: nothing
        (E0 + 2000 - 900, 0),         // 900 ms slow: nothing
        (E0 + 3000 + 1200, 0),        // 1.2 s fast: logged again
        (E0 + 1200 + 4000 + 500, 0),  // 500 ms from the new clock: nothing
        (E0 + 1200 + 5000 + 500, 60), // a new zone: logged again
        (E0 - 3_600_000 + 6000, 60),  // an hour back: logged again
        (E0 - 3_600_000 + 7000, 60),
        (E0 - 3_600_000 + 8000 + 1000, 60), // exactly a second: not drift
    ];
    let mut script = String::from("OPEN\n");
    for (epoch, offset) in readings {
        script += &format!("STEP {epoch} {offset}\n");
    }
    let out = rig.play(&script);
    assert!(out.statuses("step").iter().all(|s| *s == 0), "{}", out.0);
    let mut oracle = Headless::open(&rig.fix, E0, None);
    let want: Vec<String> = readings.iter().map(|(e, z)| oracle.step_at(*e, *z, &[])).collect();
    let got = out.hashes();
    assert_eq!(&got[1..], &want[..], "each step read the clock wb-run's log gives it");
}

fn habit_doc_run(doc: &str, steps: &[(&str, Vec<String>)]) -> Option<(Out, Headless)> {
    let rig = rig(habits(), &["give_draft", "give_add", "give_check"], SAN)?;
    let _ = steps;
    let mut script = format!("STORE {}\nOPEN\n", hex_arg(doc));
    script += &format!("STEP {DAY1} 0\n");
    script += &rig.give("give_draft", &[&hex_arg("Run")]);
    script += &rig.give("give_add", &[]);
    script += &format!("STEP {} 0\nDUMP\nCLOSE\n", DAY1 + 250);
    let out = rig.play(&script);
    let want = parse(doc).ok();
    let mut oracle = Headless::open(&rig.fix, DAY1, want.as_ref());
    let _ = &mut oracle;
    Some((out, oracle))
}

/// `[host.persist]`: a kept value of another shape than the field's is dropped with a note (N027) and the rest are
/// restored; what wb-run does is what the C run does.
#[test]
fn a_kept_value_of_the_wrong_shape_is_dropped_with_a_note_and_the_others_restored() {
    for (doc, field) in [
        (r#"{"habits":"not a list","next":7}"#, "habits"),
        (r#"{"habits":[{"id":"x"}],"next":3}"#, "habits"),
        (r#"{"next":"seven","habits":[]}"#, "next"),
    ] {
        let Some((out, mut oracle)) = habit_doc_run(doc, &[]) else {
            return;
        };
        assert_eq!(out.statuses("open"), [0], "{doc}: {}", out.0);
        let n027: Vec<_> = out.notes().into_iter().filter(|(c, _)| c == "N027").collect();
        assert_eq!(n027.len(), 1, "{doc}: one N027: {:?}", out.notes());
        assert!(
            n027[0].1.contains(&format!("`{field}`")),
            "{doc}: names the field: {}",
            n027[0].1
        );
        assert!(
            oracle.notes.iter().any(|n| n.starts_with("N027")),
            "wb-run drops it too: {:?}",
            oracle.notes
        );
        let want = [
            oracle.step(&[]),
            oracle.step(&[("draft", r#"{"value":"Run"}"#), ("add", "{}")]),
        ];
        let got = out.hashes();
        assert_eq!(&got[1..], &want[..], "{doc}: the state after each step is wb-run's");
    }
}

/// A store that is no object (or no JSON), one that cannot be read and no store slot at all: nothing is kept that
/// visit and nothing is written, so a store never read is never written over.
#[test]
fn a_store_never_read_is_never_written() {
    let cases: [(&str, &str); 5] = [
        ("a document that is no object", "STORE 5b312c325d\n"), // [1,2]
        ("a document that is no JSON", "STORE 7b2268616269747322203a205b\n"),
        ("a store that cannot be read", "UNREADABLE\n"),
        ("no store_read slot", "NULL store_read\n"),
        ("no host table at all", "NULL host\n"),
    ];
    for (what, setup) in cases {
        let Some(rig) = rig(habits(), &["give_draft", "give_add", "give_check"], SAN) else {
            return;
        };
        let mut script = format!("{setup}OPEN\nSTEP {DAY1} 0\n");
        script += &rig.give("give_draft", &[&hex_arg("Run")]);
        script += &rig.give("give_add", &[]);
        script += &format!("STEP {} 0\nSTEP {} 0\nDUMP\nCLOSE\n", DAY1 + 250, DAY1 + 500);
        let out = rig.play(&script);
        assert!(
            out.statuses("step").iter().all(|s| *s == 0),
            "{what}: every step runs: {}",
            out.0
        );
        let (reads, writes) = out.counts()[0];
        assert_eq!(writes, 0, "{what}: nothing was written ({reads} reads)");
        if what != "no store_read slot" && what != "no host table at all" {
            assert!(
                out.notes().iter().any(|(c, _)| c == "host.store"),
                "{what}: the person is told nothing is kept: {:?}",
                out.notes()
            );
        }
        // the Program runs as one with no store would
        let mut oracle = Headless::open(&rig.fix, DAY1, None);
        let want = [
            oracle.step(&[]),
            oracle.step(&[("draft", r#"{"value":"Run"}"#), ("add", "{}")]),
            oracle.step(&[]),
        ];
        assert_eq!(&out.hashes()[1..], &want[..], "{what}");
    }
}

pub fn notes_rig() -> Option<Rig> {
    rig(notes(), &["give_note", "give_clear", "give_export", "give_source"], SAN)
}

pub fn tick(k: i64) -> i64 {
    DAY1 + k * 1000
}

/// `[host.persist-size]`: 65,536 bytes of JSON is written, one more is not and nothing is truncated; what waits goes
/// with the next write that fits; the person is told once until a write fits again; a field the Program no
/// longer keeps goes only when it is what blocks the write.
#[test]
fn a_document_past_64_kib_is_not_written_and_one_at_the_cap_is() {
    let Some(rig) = notes_rig() else {
        return;
    };
    let note = |n: usize| rig.give("give_note", &[&hex_arg(&"a".repeat(n))]);
    let mut script = format!("OPEN\nSTEP {} 0\n", tick(0));
    // `{"notes":["<n a>"],"total":1}` is n + 24 bytes: 65,512 makes exactly the cap
    script += &note(65_512);
    script += &format!("STEP {} 0\nDUMP\n", tick(1));
    script += &note(1);
    script += &format!("STEP {} 0\nDUMP\n", tick(2));
    script += &note(1);
    script += &format!("STEP {} 0\nDUMP\n", tick(3));
    script += &rig.give("give_clear", &[]);
    script += &format!("STEP {} 0\nDUMP\n", tick(4));
    script += &note(65_600);
    script += &format!("STEP {} 0\nDUMP\nCLOSE\n", tick(5));
    let out = rig.play(&script);
    assert_eq!(
        out.statuses("step"),
        [0, 0, 4, 4, 0, 4],
        "WB_NOT_KEPT is 4: {}",
        out.0
            .lines()
            .filter(|l| !l.starts_with("H "))
            .collect::<Vec<_>>()
            .join(" | ")
    );
    let docs = out.docs();
    let counts = out.counts();
    assert_eq!(
        docs[0].as_ref().map(String::len),
        Some(65_536),
        "the document at the cap is written"
    );
    assert_eq!(counts[0].1, 1);
    assert_eq!(docs[1], docs[0], "past the cap: the store keeps what it had");
    assert_eq!(counts[1].1, 1, "and is not asked");
    assert_eq!(docs[2], docs[0], "still not truncated");
    let told: Vec<_> = out.notes().into_iter().filter(|(c, _)| c == "host.store").collect();
    assert_eq!(
        told.len(),
        2,
        "told once for the two refusals, again after a write fit: {told:?}"
    );
    assert!(
        told[0].1.contains("65540") && told[0].1.contains("65536"),
        "{}",
        told[0].1
    );
    // the values that waited went with the write that fit: three notes had been given by then
    let fit = docs[3].clone().expect("a document");
    assert_eq!(fit, r#"{"notes":[],"total":3}"#, "the waiting `total` went with it");
    assert_eq!(counts[3].1, 2);
    assert_eq!(docs[4], docs[3], "the last one was refused too");
}

#[test]
fn a_field_the_program_no_longer_keeps_stays_until_it_blocks_the_write_and_then_goes() {
    let Some(rig) = notes_rig() else {
        return;
    };
    // stays while the document fits
    let mut script = String::from(r#"STORE 7b226578747261223a357d"#); // {"extra":5}
    script += &format!("\nOPEN\nSTEP {} 0\n", tick(0));
    script += &rig.give("give_note", &[&hex_arg("hi")]);
    script += &format!("STEP {} 0\nDUMP\nCLOSE\n", tick(1));
    // goes when it is what is too big: 65,520 bytes of a field nobody keeps
    let old = format!(r#"{{"old":"{}"}}"#, "x".repeat(65_520));
    script += &format!("USE 1\nSTORE {}\nOPEN\nSTEP {} 0\n", hex_arg(&old), tick(0));
    script += &rig.give("give_note", &[&hex_arg("hi")]);
    script += &format!("STEP {} 0\nDUMP\nCLOSE\n", tick(1));
    let out = rig.play(&script);
    assert_eq!(
        out.statuses("step"),
        [0, 0, 0, 0],
        "{}",
        out.0
            .lines()
            .filter(|l| !l.starts_with("H "))
            .collect::<Vec<_>>()
            .join(" | ")
    );
    let docs = out.docs();
    assert_eq!(
        docs[0].as_deref(),
        Some(r#"{"extra":5,"notes":["hi"],"total":1}"#),
        "the other field stays"
    );
    assert_eq!(
        docs[1].as_deref(),
        Some(r#"{"notes":["hi"],"total":1}"#),
        "the blocking field is dropped and the write goes"
    );
    let told: Vec<_> = out.notes().into_iter().filter(|(c, _)| c == "host.store").collect();
    assert!(
        told.iter().any(|(_, m)| m.contains("`old`")),
        "which names went: {told:?}"
    );
}

/// `[host.blob-cap]`: a file over the cap is refused whole with N028 and nothing is played; one at the cap
/// is taken; the blobs of a record are held to 256 MiB together, each blob counted once.
#[test]
fn a_file_over_the_blob_cap_is_refused_with_n028_and_nothing_is_played() {
    let Some(rig) = rig(Fixture::example("csv-explorer", "program.bench"), &["give_source"], SAN) else {
        return;
    };
    let give = |id: u32, name: &str| rig.give("give_source", &[&hex_arg(name), "-", &id.to_string()]);
    let mib = |n: i64| n * 1024 * 1024;
    // slot 0 is offered a blob one byte over the cap; slot 1 never is: the two runs must be one state
    let mut script = format!("OPEN\nBLOB 1 {} 0 0\n", mib(128) + 1);
    script += &give(1, "big.csv");
    script += "STEP 0 0\nUSE 1\nOPEN\nSTEP 0 0\n";
    // exactly the cap is a file
    script += &format!("USE 0\nBLOB 2 {} 0 0\n", mib(128));
    script += &give(2, "cap.csv");
    // a file the host does not hold is refused too
    script += &give(9, "ghost.csv");
    // the record: 100 MiB, 100 MiB, then a third over 256
    script += &format!(
        "USE 1\nBLOB 1 {} 0 0\nBLOB 2 {} 0 0\nBLOB 3 {} 0 0\n",
        mib(100),
        mib(100),
        mib(100)
    );
    script += &give(1, "a.csv");
    script += &give(2, "b.csv");
    script += &give(3, "c.csv");
    script += &give(1, "a-again.csv");
    let out = rig.play(&script);
    // statuses: 3 is WB_REFUSED
    assert_eq!(
        out.statuses("give"),
        [3, 0, 3, 0, 0, 3, 0],
        "{}",
        out.0
            .lines()
            .filter(|l| !l.starts_with("H "))
            .collect::<Vec<_>>()
            .join(" | ")
    );
    let notes = out.notes();
    assert_eq!(notes.len(), 2, "{notes:?}");
    assert!(notes.iter().all(|(c, _)| c == "N028"), "{notes:?}");
    assert!(
        notes[0].1.contains("134217729") && notes[0].1.contains("134217728"),
        "{}",
        notes[0].1
    );
    assert!(notes[1].1.contains("268435456"), "the record's cap: {}", notes[1].1);
    // nothing was played: the run that was refused is in the state of the one never offered anything
    let h = out.hashes();
    assert_eq!(h[1], h[3], "the refused give changed nothing");
}

/// `[host.file-control]`: the Control's accept list takes a file by one rule (an extension by the end of its name, a
/// media type or `<type>/*` by the reported type or the extension's), the same as `wb-ui`'s that the page and
/// `wb run` use.
#[test]
fn accept_filtering_matches_the_page_for_twelve_name_and_media_cases() {
    let cases: [(&str, &str); 12] = [
        ("data.csv", ""),
        ("DATA.CSV", ""),
        ("data.csv", "application/vnd.ms-excel"),
        ("data.txt", "text/csv"),
        ("data.txt", "text/plain"),
        ("notes", ""),
        (".csv", ""),
        ("a.csv.bak", ""),
        ("pic.PNG", ""),
        ("x.bin", "image/webp"),
        ("README.MD", "application/octet-stream"),
        ("table.tsv", "text/tab-separated-values"),
    ];
    let lists: [(&str, Vec<&str>, Fixture); 2] = [
        (
            "csv",
            vec![".csv", "text/csv"],
            Fixture::example("csv-explorer", "program.bench"),
        ),
        ("notes", vec!["image/*", "text/plain", ".md"], notes()),
    ];
    for (label, accept, fix) in lists {
        let Some(rig) = rig(fix, &["give_source"], SAN) else {
            return;
        };
        let mut script = String::from("OPEN\nBLOB 1 10 0 0\n");
        for (name, media) in cases {
            script += &rig.give("give_source", &[&hex_arg(name), &hex_arg(media), "1"]);
        }
        let out = rig.play(&script);
        let list: Vec<String> = accept.iter().map(|a| (*a).to_string()).collect();
        let want: Vec<u32> = cases
            .iter()
            .map(|(n, m)| {
                if wb_ui::file_accept::accepts(&list, n, &wb_ui::file_accept::media_for(n, m)) {
                    0
                } else {
                    3
                }
            })
            .collect();
        assert!(want.contains(&0) && want.contains(&3), "the cases tell the rule apart");
        assert_eq!(
            out.statuses("give"),
            want,
            "{label}: the C run's accept rule is the page's"
        );
    }
}

/// A Program whose `.file` Control's accept list holds the odd entries: the punctuation entries `.` and `*` and `/`,
/// a whitespace-only entry, entries with leading NBSP and U+2000 (whitespace Rust's `str::trim` trims, as wb-ui's
/// rule does), an entry with a newline inside it (one entry to the page's rule, not two), and a media type with
/// parameters.
fn picker_odd() -> Fixture {
    let accept =
        "[\".\", \"*\", \"/\", \" \", \"\u{a0}.csv\", \"a\\nb\", \"text/csv; charset=utf-8\", \"\u{2000}image/*\"]";
    let src = r#"
use host { File }
use view { Node, View, text }

record State { picked: int = 0, name: String = "", media: String = "" }

pub builder Picker3 {}

pub language Picker3 {
  fn clock(p: Picker3) -> Clock { return .tick(seconds: 1) }
  fn init(p: Picker3) -> State { return State() }
  fn step(st: inout State, p: Picker3, source: [File last 1]) {
    for f in source {
      st.picked += 1
      st.name = f.name
      st.media = f.media
    }
  }
}

pub ui Picker3 {
  page = .pane(view: shown)
  control source = .file(accept: ODDACCEPT)
  fn shown(st: State, p: Picker3, v: View) -> Node {
    return text("picked")
  }
}

pub let picker3 = Picker3()
"#;
    Fixture::source("picker_odd", &src.replace("ODDACCEPT", accept))
}

/// `[host.file-control]`: the accept rule's odd entries agree with the page's, held to `wb_ui::file_accept`:
/// punctuation entries, a whitespace entry, entries whitespace trims from (NBSP, U+2000), an entry with a newline
/// inside it and a media type with parameters.
#[test]
fn the_accept_rule_takes_odd_entries_as_the_page_takes_them() {
    let Some(rig) = rig(picker_odd(), &["give_source"], SAN) else {
        return;
    };
    let cases: [(&str, &str); 11] = [
        ("a.csv", ""),                        // the NBSP entry trims to `.csv`
        ("a.txt", ""),                        // nothing takes it
        ("odd.", ""),                         // the `.` entry takes a name ending with a dot
        ("odd..", ""),                        // ... and so it takes this
        ("x", "*"),                           // the `*` entry takes a file of the type `*`
        ("x", "/"),                           // the `/` entry takes a file of the type `/`
        ("a\nb", "a\nb"),                     // the entry with a newline inside it is one type, not two
        ("p.png", "image/png"),               // the U+2000 entry trims to `image/*`
        ("p.png", "text/csv"),                // the trimmed `image/*` still takes it: its extension names image/png
        ("q.csv", "text/csv; charset=utf-8"), // the entry with parameters is the type itself
        ("q.CSV", "text/csv; charset=utf-8"), // the case-insensitive extension still takes it
    ];
    let mut script = String::from("OPEN\nBLOB 1 10 0 0\n");
    for (name, media) in cases {
        script += &rig.give("give_source", &[&hex_arg(name), &hex_arg(media), "1"]);
    }
    let out = rig.play(&script);
    let accept: Vec<String> = [
        ".",
        "*",
        "/",
        " ",
        "\u{a0}.csv",
        "a\nb",
        "text/csv; charset=utf-8",
        "\u{2000}image/*",
    ]
    .iter()
    .map(|s| (*s).to_string())
    .collect();
    let mut bad = Vec::new();
    let got = out.statuses("give");
    for (i, (name, media)) in cases.iter().enumerate() {
        let want = if wb_ui::file_accept::accepts(&accept, name, &wb_ui::file_accept::media_for(name, media)) {
            0u32
        } else {
            3u32
        };
        if got.get(i) != Some(&want) {
            bad.push(format!(
                "{name} / {media}: C {}, the page {want}",
                got.get(i).copied().unwrap_or(9)
            ));
        }
    }
    assert!(bad.is_empty(), "the accept rule diverges:\n{}", bad.join("\n"));
}

/// A file played through the host table's blob slots: the Program reads it a slice at a time, and what it makes of
/// it is what the headless run makes.
#[test]
fn csv_explorer_reads_a_file_through_the_blob_table_as_the_headless_run_does() {
    let fix = Fixture::example("csv-explorer", "program.bench");
    let text = "name,qty,note\nplum,3,\"sweet, ripe\"\npear,10,green\nfig,7,\n";
    let (hash, size) = bench_rt::blob::put(text.as_bytes().to_vec());
    let Some(rig) = rig(Fixture::example("csv-explorer", "program.bench"), &["give_source"], SAN) else {
        return;
    };
    let mut script = format!(
        "OPEN\nBLOB 1 {size} {hash} {}\n",
        text.bytes().map(|b| format!("{b:02x}")).collect::<String>()
    );
    script += &rig.give("give_source", &[&hex_arg("fruit.csv"), "-", "1"]);
    for _ in 0..6 {
        script += "STEP 0 0\n";
    }
    let out = rig.play(&script);
    assert!(out.statuses("step").iter().all(|s| *s == 0), "{}", out.0);
    let mut oracle = Headless::open(&fix, E0, None);
    let file = format!(r#"{{"name":"fruit.csv","media":"text/csv","blob":{{"size":{size},"hash":"{hash}"}}}}"#);
    let mut want = vec![oracle.step(&[("source", &file)])];
    for _ in 1..6 {
        want.push(oracle.step(&[]));
    }
    assert_eq!(
        &out.hashes()[1..],
        &want[..],
        "the file read slice by slice reaches wb-run's states"
    );
}

/// What a `File` records of the file: its media type is what the place reports, else what the extension names, and
/// the blob is `{size, hash}`.
#[test]
fn a_file_played_into_a_program_records_its_media_type_and_blob_as_the_headless_run_does() {
    let Some(rig) = notes_rig() else {
        return;
    };
    let bytes: Vec<u8> = (0..10u32).map(|i| ((31 + i) & 0xff) as u8).collect();
    let (hash, size) = bench_rt::blob::put(bytes);
    let mut script = format!("OPEN\nSTEP {} 0\nBLOB 1 {size} {hash} 0\n", tick(0));
    script += &rig.give("give_source", &[&hex_arg("pic.PNG"), "-", "1"]);
    script += &format!("STEP {} 0\n", tick(1));
    script += &rig.give("give_source", &[&hex_arg("readme.md"), &hex_arg("text/x-weird"), "1"]);
    script += &format!("STEP {} 0\n", tick(2));
    let out = rig.play(&script);
    assert_eq!(out.statuses("give"), [0, 0], "{}", out.0);
    let mut oracle = Headless::open(&rig.fix, DAY1, None);
    let blob = format!(r#""blob":{{"size":{size},"hash":"{hash}"}}"#);
    let want = [
        oracle.step(&[]),
        oracle.step(&[("source", &format!(r#"{{"name":"pic.PNG","media":"image/png",{blob}}}"#))]),
        oracle.step(&[(
            "source",
            &format!(r#"{{"name":"readme.md","media":"text/x-weird",{blob}}}"#),
        )]),
    ];
    assert_eq!(&out.hashes()[1..], &want[..]);
}

/// `[host.save]`, `[host.effect-when]`, `[host.outcome]`: a request the step pushed is performed by the host table
/// after the instant commits, and its outcome is the next step's input.
#[test]
fn a_save_is_performed_after_its_step_and_its_outcome_is_the_next_steps_input() {
    use wb_run::Refusal;
    // (the host's answer in the driver, what wb-run is told, a save slot at all)
    let modes: [(u32, Outcome, bool); 5] = [
        (0, Outcome::Done, true),
        (2, Outcome::Refused(Refusal::Declined), true),
        (3, Outcome::Refused(Refusal::TooLarge), true),
        (4, Outcome::Failed("the disk is full".to_string()), true),
        (0, Outcome::Refused(Refusal::NotOffered), false),
    ];
    for (mode, answer, slot) in modes {
        let Some(rig) = notes_rig() else {
            return;
        };
        let mut script = format!("SAVEMODE {mode}\n");
        if !slot {
            script += "NULL save\n";
        }
        script += &format!("OPEN\nSTEP {} 0\n", tick(0));
        script += &rig.give("give_export", &[&hex_arg("notes.txt")]);
        script += &format!("STEP {} 0\nSTEP {} 0\nSTEP {} 0\n", tick(1), tick(2), tick(3));
        let out = rig.play(&script);
        let mut oracle = Headless::open(&rig.fix, DAY1, None);
        oracle.save = answer.clone();
        let want = [
            oracle.step(&[]),
            oracle.step(&[("export", r#"{"name":"notes.txt"}"#)]),
            oracle.step(&[]),
            oracle.step(&[]),
        ];
        assert_eq!(&out.hashes()[1..], &want[..], "{answer:?}: the states are wb-run's");
        let saves = out.saves();
        if slot {
            // "hi" is two bytes: 104 * 31 + 105
            assert_eq!(
                saves,
                [("notes.txt".to_string(), "text/plain".to_string(), 2, 3329)],
                "{answer:?}"
            );
        } else {
            assert!(saves.is_empty(), "no save slot, nothing performed");
        }
        assert_eq!(oracle.saved.len(), 1, "wb-run was asked once");
    }
}

/// A name with a folder, no extension or a control character is the attempt failing (`.failed`) and nothing is
/// offered, and the reason is wb-core's word for word — the name quoted as Rust's Debug writes it — so a Program
/// that stores the reason hashes the same on every engine.
#[test]
fn a_save_name_the_place_cannot_write_fails_and_nothing_is_offered() {
    let Some(rig) = notes_rig() else {
        return;
    };
    // The reason each name gets is wb-core's, from `name_problem` in
    // crates/wb-core/src/session_run/effects.rs:
    //     format!("the file name {name:?} needs an extension and no `/`, `\\` or control character")
    // wb-core is not a dev-dependency of bench-export and the function is private, so the exact strings are
    // copied here (each one checked against `rustc`'s `{:?}` for its name): a change to effects.rs must change
    // these too. The oracle is told the reason wb-core gives, and the C run's state must hold the same text.
    let cases: [(&str, &str); 11] = [
        (
            "a/b.txt",
            "the file name \"a/b.txt\" needs an extension and no `/`, `\\` or control character",
        ),
        (
            "back\\slash.txt",
            "the file name \"back\\\\slash.txt\" needs an extension and no `/`, `\\` or control character",
        ),
        (
            "noext",
            "the file name \"noext\" needs an extension and no `/`, `\\` or control character",
        ),
        (
            ".hidden",
            "the file name \".hidden\" needs an extension and no `/`, `\\` or control character",
        ),
        (
            "trailing.",
            "the file name \"trailing.\" needs an extension and no `/`, `\\` or control character",
        ),
        (
            "tab\there.txt",
            "the file name \"tab\\there.txt\" needs an extension and no `/`, `\\` or control character",
        ),
        (
            "",
            "the file name \"\" needs an extension and no `/`, `\\` or control character",
        ),
        (
            "sa\"id",
            "the file name \"sa\\\"id\" needs an extension and no `/`, `\\` or control character",
        ),
        (
            "u\u{1}x.txt",
            "the file name \"u\\u{1}x.txt\" needs an extension and no `/`, `\\` or control character",
        ),
        (
            "del\u{7f}x.txt",
            "the file name \"del\\u{7f}x.txt\" needs an extension and no `/`, `\\` or control character",
        ),
        (
            "c1\u{85}x.txt",
            "the file name \"c1\\u{85}x.txt\" needs an extension and no `/`, `\\` or control character",
        ),
    ];
    let mut script = format!("OPEN\nSTEP {} 0\n", tick(0));
    for (k, (name, _)) in cases.iter().enumerate() {
        script += &rig.give("give_export", &[&hex_arg(name)]);
        script += &format!("STEP {} 0\nSTEP {} 0\n", tick(2 * k as i64 + 1), tick(2 * k as i64 + 2));
    }
    let out = rig.play(&script);
    assert!(out.saves().is_empty(), "nothing offered: {:?}", out.saves());
    let mut oracle = Headless::open(&rig.fix, DAY1, None);
    let mut want = vec![oracle.step(&[])];
    for (name, why) in cases {
        oracle.save = Outcome::Failed(why.to_string());
        let input = canonical(&Value::object([("name", Value::string(name))]));
        want.push(oracle.step(&[("export", &input)]));
        want.push(oracle.step(&[]));
    }
    assert_eq!(&out.hashes()[1..], &want[..]);
}

/// A Program of its own that pushes `n` Saves on every step and takes at most `m` outcomes back (not a game: no
/// view, counters, the last outcome's name and a list). With `m` equal to `n` every outcome of a step is the next
/// step's input; with `m` below `n` the queue's backlog grows. The state keeps the last outcome's name, so which
/// outcomes a step read shows in its hash, not only how many.
pub fn bulk_of(n: usize, m: usize) -> Fixture {
    let mut s = format!(
        r#"
use host {{ Save, Saved }}
record State {{ saved: int = 0, refused: int = 0, failed: int = 0, last: String = "" }}
pub builder Bulk {{}}
pub language Bulk {{
  fn clock(p: Bulk) -> Clock {{ return .tick(seconds: 1) }}
  fn init(p: Bulk) -> State {{ return State() }}
  fn step(st: inout State, p: Bulk, saves: inout [Save max {n}], outcomes: [Saved max {m}]) {{
"#
    );
    for i in 0..n {
        s.push_str(&format!(
            "    saves.push(Save(name: \"f{i}.txt\", media: \"text/plain\", bytes: Bytes([65])))\n"
        ));
    }
    s.push_str(
        r#"    for o in outcomes {
      match o {
        .done(request) => {
          st.saved += 1
          st.last = request.name
        }
        .refused(request, why) => { st.refused += 1 }
        .failed(request, why) => { st.failed += 1 }
      }
    }
  }
}
pub let bulk = Bulk()
"#,
    );
    Fixture::source("bulk", &s)
}

/// `[host.outcome]`: a step of Saves within the outcome queue's 256 slots (1, 255 and 256 of them) and past it (300):
/// every request's outcome reaches the Program as `wb-run` answers it, and the state after every step is wb-run's.
#[test]
fn every_save_outcome_reaches_the_program_up_to_and_past_the_queues_256_slots() {
    for n in [1usize, 255, 256, 300] {
        let Some(rig) = rig(bulk_of(n, n), &[], SAN) else {
            return;
        };
        let script = String::from("OPEN\nSTEP 0 0\nSTEP 1000 0\nSTEP 2000 0\nDUMP\nCLOSE\n");
        let out = rig.play(&script);
        assert!(
            out.statuses("step").iter().all(|s| *s == 0),
            "n={n}: every step ran: {}",
            out.0
        );
        assert_eq!(
            out.saves().len(),
            3 * n,
            "n={n}: the host was asked for every save (300 a step)"
        );
        let mut oracle = Headless::open(&rig.fix, E0, None);
        let want = [oracle.step(&[]), oracle.step(&[]), oracle.step(&[])];
        let got = out.hashes();
        let mut bad = Vec::new();
        for (i, (g, w)) in got.iter().skip(1).zip(&want).enumerate() {
            if g != w {
                bad.push(format!("step {i}: C {g}, oracle {w}"));
            }
        }
        assert!(
            bad.is_empty(),
            "n={n}: the outcomes the Program reads diverge:\n{}",
            bad.join("\n")
        );
    }
}

/// `[host.outcome]` and wb-run's unbounded queues: a step that makes more requests than it takes outcomes back (300
/// Saves, 100 outcomes) grows the outcome queue past what one step makes — wb-run answers every request and its
/// queue holds them all, so the C run's queue grows in the run's memory instead of dropping.
#[test]
fn a_backlog_of_outcomes_grows_the_queue_as_wb_run_answers_them_all() {
    let Some(rig) = rig(bulk_of(300, 100), &[], SAN) else {
        return;
    };
    let mut script = String::from("OPEN\n");
    for k in 0..5i64 {
        script += &format!("STEP {} 0\n", k * 1000);
    }
    script += "CLOSE\n";
    let out = rig.play(&script);
    assert!(
        out.statuses("step").iter().all(|s| *s == 0),
        "every step ran: {}",
        out.0
    );
    assert_eq!(out.saves().len(), 1500, "the host was asked for every save");
    let mut oracle = Headless::open(&rig.fix, E0, None);
    let mut want = Vec::new();
    for _ in 0..5 {
        want.push(oracle.step(&[]));
    }
    let got = out.hashes();
    let mut bad = Vec::new();
    for (i, (g, w)) in got.iter().skip(1).zip(&want).enumerate() {
        if g != w {
            bad.push(format!("step {i}: C {g}, oracle {w}"));
        }
    }
    assert!(
        bad.is_empty(),
        "the backlog the Program reads diverge:\n{}",
        bad.join("\n")
    );
}

fn writable_section(l: &str) -> bool {
    if l.starts_with(".comm") || l.starts_with(".lcomm") || l.starts_with(".zerofill") || l.starts_with(".bss") {
        return true;
    }
    let Some(rest) = l.strip_prefix(".section") else {
        return l == ".data" || l.starts_with(".data ");
    };
    let sect = rest.split_whitespace().collect::<String>().to_ascii_lowercase();
    if sect.starts_with("__data,__const") || sect.starts_with(".data.rel.ro") {
        return false;
    }
    sect.starts_with("__data,")
        || sect.starts_with(".data")
        || sect.starts_with(".bss")
        || sect.starts_with(".tdata")
        || sect.starts_with(".tbss")
}

/// The risk the leaf names: bench-c's platform functions are link-time and global by nature, so the export routes
/// them through the run. No unit holds the blob store or the host in a global, and none names a function the
/// caller must link.
#[test]
fn the_generated_c_has_no_global_for_the_blob_store_or_the_host() {
    let Some((name, exe)) = compilers().into_iter().next() else {
        eprintln!("skipping: no C compiler");
        return;
    };
    for fix in [
        Fixture::example("csv-explorer", "program.bench"),
        habits(),
        notes(),
        Fixture::example("photo-filter", "photo.bench"),
    ] {
        let mut fix = fix;
        let label = fix.name.clone();
        let b = build(&mut fix);
        // at the source: no platform call left, and every file-scope object is `const` (a function has a parenthesis)
        assert!(
            !b.s.c.contains("bench_blob_"),
            "{label}: a link-time platform call is left"
        );
        for l in b.s.c.lines() {
            let object = (l.starts_with("static ")
                || l.starts_with("uint8_t ")
                || l.starts_with("int ")
                || l.starts_with("double ")
                || l.starts_with("const "))
                && !l.contains('(')
                && (l.contains('=') || l.ends_with(';'));
            assert!(
                !object || l.contains("const"),
                "{label}: a mutable file-scope object: {l}"
            );
        }
        // in the object: no writable section, no symbol the caller must define
        let dir = b.dir.to_str().expect("utf-8");
        let asm = b.dir.join("unit.s");
        let src = b.dir.join(format!("{}.c", b.prefix));
        compile(&exe, &[&src], &asm, &["-O1", "-S", "-I", dir]).unwrap_or_else(|e| panic!("{name}: {label}: {e}"));
        let text = std::fs::read_to_string(&asm).unwrap();
        for line in text.lines() {
            assert!(!writable_section(line.trim()), "{label}: a writable object: {line}");
        }
        assert!(
            !text.contains("bench_blob_"),
            "{label}: the object calls a link-time blob function"
        );
    }
}

/// Two runs, two stores: each run reads and writes the host table it was opened with, so one process holds two
/// of one Program, interleaved, and neither sees the other's habits or blobs.
#[test]
fn two_runs_use_two_stores_and_two_blob_tables() {
    let Some(rig) = rig(habits(), &["give_draft", "give_add", "give_check"], SAN) else {
        return;
    };
    let mut script = String::new();
    for slot in 0..2 {
        script += &format!("USE {slot}\nOPEN\nSTEP {DAY1} 0\n");
    }
    // the first run keeps "Run", the second "Swim", their steps interleaved
    script += "USE 0\n";
    script += &rig.give("give_draft", &[&hex_arg("Run")]);
    script += &rig.give("give_add", &[]);
    script += "USE 1\n";
    script += &rig.give("give_draft", &[&hex_arg("Swim")]);
    script += &rig.give("give_add", &[]);
    script += &format!(
        "USE 0\nSTEP {} 0\nDUMP\nUSE 1\nSTEP {} 0\nDUMP\n",
        DAY1 + 250,
        DAY1 + 250
    );
    // a third open of each table finds that table's habit and no other
    script += "USE 0\nCLOSE\nOPEN\nR\nUSE 1\nCLOSE\nOPEN\nR\n";
    let out = rig.play(&script);
    let docs = out.docs();
    let (a, b) = (docs[0].clone().expect("store 0"), docs[1].clone().expect("store 1"));
    assert!(a.contains("Run") && !a.contains("Swim"), "{a}");
    assert!(b.contains("Swim") && !b.contains("Run"), "{b}");
    let h = out.hashes();
    // reports: open0, step0, open1, step1 (the first two steps), then the two steps, then the reopened runs
    assert_ne!(
        h[h.len() - 3],
        h[h.len() - 1],
        "each table gave its own run its own habit: {h:?}"
    );
}

/// The blob tables are as separate as the stores: a blob only one table holds is no file for the other.
#[test]
fn a_blob_one_table_holds_is_no_file_of_the_other() {
    let Some(rig) = rig(Fixture::example("csv-explorer", "program.bench"), &["give_source"], SAN) else {
        return;
    };
    let mut script = String::from("USE 0\nOPEN\nBLOB 1 10 0 0\nUSE 1\nOPEN\n");
    script += &rig.give("give_source", &[&hex_arg("a.csv"), "-", "1"]);
    script += "USE 0\n";
    script += &rig.give("give_source", &[&hex_arg("a.csv"), "-", "1"]);
    let out = rig.play(&script);
    // table 1 holds no blob 1 (its driver answers a ghost); table 0 does
    assert_eq!(out.statuses("give"), [3, 0], "{}", out.0);
}

// ---- `wb_options.buffer_zeroed`: open leaves the rest of a zero buffer alone ----

fn csv_script(text: &str, hash: &str, size: i64, rig: &Rig) -> String {
    let mut script = format!(
        "OPEN\nTEXT\nBLOB 1 {size} {hash} {}\n",
        text.bytes().map(|b| format!("{b:02x}")).collect::<String>()
    );
    script += &rig.give("give_source", &[&hex_arg("fruit.csv"), "-", "1"]);
    for _ in 0..8 {
        script += "STEP 0 0\nTEXT\n";
    }
    script
}

/// csv-explorer over a calloc'd buffer opened with the flag says what it says over a malloc'd one, at every step:
/// the state's hash and the text.
#[test]
fn csv_explorer_opened_over_a_zeroed_buffer_is_the_unflagged_run_step_for_step() {
    let text = "name,qty,note\nplum,3,\"sweet, ripe\"\npear,10,green\nfig,7,\n";
    let (hash, size) = bench_rt::blob::put(text.as_bytes().to_vec());
    let Some(rig) = rig(Fixture::example("csv-explorer", "program.bench"), &["give_source"], SAN) else {
        return;
    };
    let script = csv_script(text, &hash, size, &rig);
    let plain = rig.play(&script);
    let flagged = rig.play(&format!("ZERO\n{script}"));
    assert!(plain.statuses("step").iter().all(|s| *s == 0), "{}", plain.0);
    assert!(plain.0.contains("\nT "), "the text is read: {}", plain.0);
    assert_eq!(plain.hashes().len(), 9, "{}", plain.0);
    assert_eq!(plain.0, flagged.0, "the flag changes nothing the run says");
}

/// The resident size a driver reports after `open` of a `size`-byte buffer, with the flag or without.
fn rss_after_open(rig: &Rig, size: usize, flag: bool) -> usize {
    let out = rig.play_in(size, &format!("{}OPEN\nRSS\n", if flag { "ZERO\n" } else { "" }));
    assert_eq!(out.statuses("open"), [0], "{}", out.0);
    out.0
        .lines()
        .find_map(|l| l.strip_prefix("rss "))
        .expect("rss")
        .parse()
        .expect("bytes")
}

/// A 1 GiB calloc'd buffer: with the flag `open` touches only the pages it writes (the run object, the snapshot,
/// what `init` makes), so the process's peak resident size is a few MiB; without it `open` clears the whole of it.
#[test]
fn opening_a_zeroed_gibibyte_with_the_flag_touches_only_the_pages_it_writes() {
    // no sanitizer: it would map the buffer's shadow and count it
    let Some(rig) = rig(
        Fixture::example("csv-explorer", "program.bench"),
        &["give_source"],
        &["-O1"],
    ) else {
        return;
    };
    let gib = 1usize << 30;
    let flagged = rss_after_open(&rig, gib, true);
    let plain = rss_after_open(&rig, gib, false);
    eprintln!("peak resident after open of 1 GiB: flagged {flagged} bytes, unflagged {plain} bytes");
    assert!(flagged < 32 << 20, "flagged: {flagged} bytes resident");
    // the clear touches every page, but under memory pressure the OS compresses some before the peak is read
    // (916 MB seen of 1 GiB on a loaded machine), so the bound is half, which is still far from the flagged run's 2 MiB
    assert!(plain >= gib / 2, "unflagged: {plain} bytes resident (the clear)");
}
