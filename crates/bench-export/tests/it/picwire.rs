//! `Decode` and `Encode` requests in the C run (`c/session.c`, `src/session/ports.rs::requests`): a step's
//! requests are performed through the host table's `decode` and `encode` slots, and the outcome is queued on the
//! Program's outcome input as `Save`'s is. Held to `wb-run`'s `Run` with `wb-cli`'s codecs as the oracle (what
//! `wb run` plays), photo-filter and a thumbnail maker through generated C over the vendored codecs, and each
//! outcome (`.tooLarge`, `.failed`, `.notOffered`, `.declined`) through slots a test driver replaces.
//!
//! **State hashes.** A PNG decodes to the same pixels in both (`pictures.rs` holds that to every fixture), so a
//! PNG run's state hashes equal the oracle's at every step. A JPEG's pixels differ within the distance the
//! pictures README documents, and the state holds pixels, so a JPEG run is held to what does not depend on them:
//! its sizes, its words and the file it saves, read back by the oracle.

use crate::cc::{c_dir, compile, compilers, scratch};
use crate::fixtures::Fixture;
use crate::host::{Out, cases, hex_arg, state_desc};
use crate::pictures::oracle::Codecs;
use crate::pictures::{big_png, busy, jpeg, opaque, png};
use crate::ports::{Built, build};
use bench_rt::blob;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use wb_base::Value;
use wb_base::json::parse;
use wb_host::{MOST_PIXELS, Picture, PictureCodecs, PictureError, PictureFormat};
use wb_run::{Input, Outcome, Refusal, Run, RunOptions, Seconds};

const SAN: &[&str] = &[
    "-O1",
    "-g",
    "-fsanitize=address,undefined",
    "-fno-sanitize-recover=undefined",
];

const DRIVER: &str = r#"
#define WB_TEST_HOOKS 1
#include "@P@.c"
#include <stdio.h>
#include <stdlib.h>
#include "hash.h"
#include "platform_pictures.h"
@DESC@
typedef struct { char hash[65]; int64_t size; int id; uint8_t *data; } mb;
static mb blobs[16];
static int nb;
/* what the decode and encode slots are: 0 the picture platform's, 1 NULL, 2 too large, 3 failed, 4 declined,
   5 WB_DONE with no answer (a NULL rgba, a NULL file), 6 a status the table does not name, 7 WB_DONE with an
   answer just past one blob's cap of 134217728 bytes */
static int dec_mode, enc_mode;
static const char *outdir;
static int nsaves;
static int has_save = 1;
static int zeroed;
static FILE *rec;
static char recpath[1024];
static @P@_run *runs[1];
static int cur;
#define run (runs[0])
static unsigned char *buf;
static size_t bufsize = (size_t)1 << 26;
static wb_host host;

static void hex(const uint8_t *b, size_t n) { size_t i; for (i = 0; i < n; i++) printf("%02x", b[i]); }
static char *cursor;
static const char *tok(void) { char *t = strtok(cursor, " \n"); cursor = NULL; return t ? t : "0"; }
static char textbuf[16][4096];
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
  for (i = 0; i < nb; i++) if (strcmp(blobs[i].hash, hash) == 0) return &blobs[i];
  return NULL;
}
static int64_t cb_size(void *ctx, const char *hash) { mb *b = find(hash); (void)ctx; return b ? b->size : -1; }
static int cb_read(void *ctx, const char *hash, int64_t from, uint8_t *to, size_t n) {
  mb *b = find(hash); (void)ctx;
  if (!b || from < 0 || from + (int64_t)n > b->size) return 1;
  memcpy(to, b->data + from, n);
  return 0;
}
static wb_outcome cb_save(void *ctx, const char *name, const char *media, const uint8_t *bytes, size_t len, char *why, size_t cap) {
  unsigned long sum = 0; size_t i; char path[1024]; FILE *f;
  (void)ctx; (void)why; (void)cap;
  for (i = 0; i < len; i++) sum = sum * 31 + bytes[i];
  printf("save %s %s %zu %lu\n", name, media, len, sum);
  snprintf(path, sizeof path, "%s/save%d.bin", outdir, nsaves++);
  f = fopen(path, "wb");
  if (f) { if (len) fwrite(bytes, 1, len, f); fclose(f); }
  return WB_DONE;
}
static wb_outcome mock_decode(void *ctx, const uint8_t *b, size_t n, uint32_t fit, wb_picture *out, char *why, size_t cap) {
  (void)ctx; (void)b; (void)out;
  printf("decode %zu %u mock\n", n, fit);
  if (dec_mode == 2) return WB_TOO_LARGE;
  if (dec_mode == 3) { snprintf(why, cap, "mock decode failed"); return WB_FAILED; }
  if (dec_mode == 5) return WB_DONE; /* a done with no picture: `out` is left as the run memset it */
  if (dec_mode == 6) return (wb_outcome)42;
  if (dec_mode == 7) { /* 8192 x 4097 x 4 = 134250496 */
    out->width = 8192; out->height = 4097;
    out->rgba = malloc((size_t)8192 * 4097 * 4);
    return WB_DONE;
  }
  return WB_DECLINED;
}
static wb_outcome real_decode(void *ctx, const uint8_t *b, size_t n, uint32_t fit, wb_picture *out, char *why, size_t cap) {
  wb_outcome r = wbp_decode(ctx, b, n, fit, out, why, cap);
  printf("decode %zu %u real %d\n", n, fit, (int)r);
  return r;
}
static wb_outcome mock_encode(void *ctx, const wb_picture *p, wb_picture_format f, int q, uint8_t **out, size_t *len, char *why, size_t cap) {
  (void)ctx;
  printf("encode %ux%u %d %d mock\n", p->width, p->height, (int)f, q);
  if (enc_mode == 2) return WB_TOO_LARGE;
  if (enc_mode == 3) { snprintf(why, cap, "mock encode failed"); return WB_FAILED; }
  if (enc_mode == 5) { *out = NULL; *len = 0; return WB_DONE; }
  if (enc_mode == 6) return (wb_outcome)42;
  if (enc_mode == 7) { *len = (size_t)134217728 + 1; *out = malloc(*len); return WB_DONE; }
  return WB_DECLINED;
}
static wb_outcome real_encode(void *ctx, const wb_picture *p, wb_picture_format f, int q, uint8_t **out, size_t *len, char *why, size_t cap) {
  wb_outcome r = wbp_encode(ctx, p, f, q, out, len, why, cap);
  printf("encode %ux%u %d %d real %d\n", p->width, p->height, (int)f, q, (int)r);
  return r;
}
static void cb_note(void *ctx, const char *code, const char *message) { (void)ctx; printf("note %s %s\n", code, message); }
static int cb_sink(void *ctx, const char *t, size_t n) { (void)ctx; return fwrite(t, 1, n, rec) == n ? 0 : 1; }

static void fill_host(void) {
  memset(&host, 0, sizeof host);
  host.blob_size = cb_size;
  host.blob_read = cb_read;
  host.save = has_save ? cb_save : NULL;
  host.decode = dec_mode == 1 ? NULL : dec_mode == 0 ? real_decode : mock_decode;
  host.encode = enc_mode == 1 ? NULL : enc_mode == 0 ? real_encode : mock_encode;
}

static wb_Blob blobtmp;
static __attribute__((unused)) const wb_Blob *blob_arg(void) {
  int id = atoi(tok()), i;
  memset(&blobtmp, 0, sizeof blobtmp);
  for (i = 0; i < nb; i++) if (blobs[i].id == id) { blobtmp.size = blobs[i].size; snprintf(blobtmp.hash, sizeof blobtmp.hash, "%s", blobs[i].hash); }
  return &blobtmp;
}

static void report(void) {
  uint8_t out[32]; bh_frame frames[256]; int r;
  if (!run) return;
  r = bh_state_hash(&st_desc, run->bs.x.mem, run->bs.x.mem_len, bs_@P@_prog.state_home, frames, 256, out);
  printf("H "); if (r) printf("E%d", r); else hex(out, 32);
  printf(" L %u\n", @P@_test_live(run));
@TEXT@
}

int main(int argc, char **argv) {
  static char line[1 << 16];
  wb_options o;
  if (argc > 1) bufsize = (size_t)atol(argv[1]);
  outdir = argc > 2 ? argv[2] : ".";
  memset(&o, 0, sizeof o);
  o.note = cb_note;
  while (fgets(line, sizeof line, stdin)) {
    wb_status s;
    char cmd[32];
    cursor = line;
    if (!strtok(cursor, " \n")) continue;
    snprintf(cmd, sizeof cmd, "%s", line);
    cursor = NULL;
    if (!strcmp(cmd, "REC")) snprintf(recpath, sizeof recpath, "%s", tok());
    else if (!strcmp(cmd, "ZERO")) zeroed = 1; /* the next opens promise a zero (calloc'd) buffer */
    else if (!strcmp(cmd, "MODE")) { dec_mode = atoi(tok()); enc_mode = atoi(tok()); has_save = atoi(tok()); }
    else if (!strcmp(cmd, "OPEN")) {
      size_t size = bufsize;
      fill_host();
      o.buffer_zeroed = zeroed;
      o.record = NULL;
      if (recpath[0]) { rec = fopen(recpath, "wb"); o.record = cb_sink; }
      buf = zeroed ? calloc(size + 3, 1) : malloc(size + 3);
      s = @P@_open(buf + 3, size, &host, &o, &run);
      printf("open %d\n", s);
      report();
    }
    else if (!strcmp(cmd, "STEP")) {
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
      /* BLOB id size hash path */
      mb *b = &blobs[nb++]; const char *path; FILE *f;
      b->id = atoi(tok()); b->size = strtoll(tok(), NULL, 10);
      snprintf(b->hash, sizeof b->hash, "%s", tok());
      path = tok();
      b->data = malloc((size_t)b->size + 1);
      f = fopen(path, "rb");
      if (!f || fread(b->data, 1, (size_t)b->size, f) != (size_t)b->size) { printf("blob unreadable\n"); exit(3); }
      fclose(f);
    }
    else if (!strcmp(cmd, "MEM")) printf("mem %u\n", (unsigned)((bs_run *)run)->x.mem_len); /* the run's use of its buffer */
    else if (!strcmp(cmd, "R")) report();
    else if (!strcmp(cmd, "CLOSE")) {
      printf("close %d\n", @P@_close(run));
      if (rec) { fclose(rec); rec = NULL; }
    }
  }
  return 0;
}
"#;

/// The three codec files, compiled once with the sanitizers (the vendored two lax, the platform's strict).
fn objects() -> Option<&'static Vec<PathBuf>> {
    static OBJ: OnceLock<Option<Vec<PathBuf>>> = OnceLock::new();
    OBJ.get_or_init(|| {
        let (_, exe) = compilers().into_iter().find(|(n, _)| *n == "clang")?;
        let dir = scratch("picwire-objects");
        let c = c_dir();
        let mut out = Vec::new();
        for (file, strict) in [
            ("platform_pictures_wuffs.c", false),
            ("platform_pictures_stb.c", false),
            ("platform_pictures.c", true),
        ] {
            let obj = dir.join(format!("{file}.o"));
            let mut flags = SAN.to_vec();
            if strict {
                flags.extend(["-Wall", "-Wextra", "-Werror", "-pedantic"]);
            }
            let o = crate::cc::object(&exe, &c.join(file), &flags, &obj);
            assert!(
                o.status.success() && (!strict || o.stderr.is_empty()),
                "{file}:\n{}",
                String::from_utf8_lossy(&o.stderr)
            );
            out.push(obj);
        }
        Some(out)
    })
    .as_ref()
}

/// One Program built with the driver over the picture platform's objects.
pub struct PicRig {
    pub fix: Fixture,
    bin: PathBuf,
    gives: Vec<String>,
    /// The header's own minimum buffer.
    memory_min: usize,
}

pub fn rig(mut fix: Fixture, gives: &[&str]) -> Option<PicRig> {
    let (_, exe) = compilers().into_iter().find(|(n, _)| *n == "clang").or_else(|| {
        eprintln!("skipping: no clang");
        None
    })?;
    let objs = objects()?;
    let b: Built = build(&mut fix);
    let p = b.prefix.clone();
    let has_wall =
        b.s.header
            .protos
            .iter()
            .any(|x| x.name == format!("{p}_step") && x.params.len() > 1);
    let step = if has_wall {
        format!("{p}_step(run, now)")
    } else {
        format!("{p}_step(run)")
    };
    let text = if b.s.header.protos.iter().any(|x| x.name == format!("{p}_text")) {
        format!(
            "  {{ wb_text t; wb_status s = {p}_text(run, &t); if (s != WB_OK) printf(\"text %d\\n\", s); else {{ printf(\"T \"); hex((const uint8_t *)t.utf8, t.len); printf(\"\\n\"); }} }}"
        )
    } else {
        String::new()
    };
    let main = DRIVER
        .replace("@P@", &p)
        .replace("@DESC@", &state_desc(&fix))
        .replace("@CASES@", &cases(&b, gives))
        .replace("@STEP@", &step)
        .replace("@TEXT@", &text);
    let src = b.dir.join("main.c");
    std::fs::write(&src, main).expect("write main");
    let hash = c_dir().join("hash.c");
    let math = b.dir.join("bench_math.c");
    let bin = b.dir.join("picwire");
    let dir = b.dir.to_str().expect("utf-8").to_string();
    let mut srcs: Vec<&Path> = vec![&src, &hash];
    if !b.s.math.is_empty() {
        srcs.push(&math);
    }
    srcs.extend(objs.iter().map(PathBuf::as_path));
    let mut flags: Vec<&str> = vec!["-I", &dir];
    flags.extend(SAN);
    flags.push("-lm");
    compile(&exe, &srcs, &bin, &flags).unwrap_or_else(|e| panic!("{}: does not compile:\n{e}", b.prefix));
    let min_name = format!("{}_MEMORY_MIN", p.to_uppercase());
    let memory_min =
        b.s.header
            .text
            .lines()
            .find_map(|l| {
                let mut w = l.split_whitespace();
                (w.next() == Some("#define") && w.next() == Some(min_name.as_str()))
                    .then(|| w.next().and_then(|n| n.trim_end_matches(['u', 'U']).parse().ok()))
                    .flatten()
            })
            .unwrap_or(0);
    Some(PicRig {
        fix,
        bin,
        gives: gives.iter().map(|s| (*s).to_string()).collect(),
        memory_min,
    })
}

/// The driver's output and the files it saved.
pub struct Played {
    pub out: Out,
    pub dir: PathBuf,
}

impl PicRig {
    pub fn give(&self, func: &str, args: &[&str]) -> String {
        let k = self
            .gives
            .iter()
            .position(|g| g == func)
            .unwrap_or_else(|| panic!("{func} is not a give of this rig"));
        format!("G {k} {}\n", args.join(" "))
    }

    pub fn play_with(&self, size: usize, script: &str) -> Played {
        let dir = scratch("picwire-run");
        let mut child = Command::new(&self.bin)
            .arg(size.to_string())
            .arg(&dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawns");
        let mut stdin = child.stdin.take().expect("stdin");
        let text = script.to_string();
        let writer = std::thread::spawn(move || {
            use std::io::Write;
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
        Played {
            out: Out(String::from_utf8(out.stdout).expect("utf-8")),
            dir,
        }
    }

    pub fn play(&self, script: &str) -> Played {
        self.play_with(1 << 26, script)
    }
}

impl Played {
    /// The Program's text after each report (the open's first).
    pub fn texts(&self) -> Vec<String> {
        self.out
            .0
            .lines()
            .filter_map(|l| l.strip_prefix("T "))
            .map(|h| {
                let bytes: Vec<u8> = (0..h.len() / 2)
                    .map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).expect("hex"))
                    .collect();
                String::from_utf8(bytes).expect("utf-8")
            })
            .collect()
    }

    /// The calls the slots saw, as the driver printed them.
    pub fn calls(&self, kind: &str) -> Vec<String> {
        let key = format!("{kind} ");
        self.out
            .0
            .lines()
            .filter_map(|l| l.strip_prefix(&key))
            .map(str::to_string)
            .collect()
    }

    /// The bytes of the `n`th file the host was asked to save.
    pub fn saved(&self, n: usize) -> Vec<u8> {
        std::fs::read(self.dir.join(format!("save{n}.bin"))).expect("a saved file")
    }
}

// ---- the oracle: wb-run's run of the Program with wb-cli's codecs, as `wb run` plays it ----

/// What the host answers a kind of request with.
#[derive(Clone)]
pub enum Answer {
    /// The place's codecs (`wb-cli`'s).
    Real,
    Refuse(Refusal),
    Fail(String),
}

pub struct Oracle {
    pub run: Run<'static>,
    steps: i64,
    period: Seconds,
    pub decode: Answer,
    pub encode: Answer,
    /// The files an `Encode` answers with, in order, before its own codec is asked (the C run's encoder writes
    /// other bytes of the same picture).
    pub files: std::cell::RefCell<std::collections::VecDeque<Vec<u8>>>,
    /// The saves, as `(name, media, bytes)`.
    saved: Vec<(String, String, Vec<u8>)>,
}

impl Oracle {
    pub fn open(fix: &Fixture) -> Oracle {
        let run = Run::start(fix.ck, &fix.program, RunOptions::default()).expect("the oracle starts");
        let period = run
            .clock()
            .period()
            .or_else(|| Seconds::new(1, 60))
            .expect("a tick or frame clock");
        Oracle {
            run,
            steps: 0,
            period,
            decode: Answer::Real,
            encode: Answer::Real,
            files: Default::default(),
            saved: Vec::new(),
        }
    }

    /// The next instant with `inputs` (name, JSON) given at it; the state hash after it. Requests it pushed are
    /// performed at once (they commit with the step) and answer at the next instant, as the C run's do.
    pub fn step(&mut self, inputs: &[(String, String)]) -> String {
        let t = self.period.times(self.steps).expect("time");
        for (name, json) in inputs {
            self.run
                .input(Input::event(t, name, parse(json).expect("json")))
                .unwrap_or_else(|e| panic!("{name}: {e:?}"));
        }
        self.run.run_until(t).expect("steps");
        self.steps += 1;
        for asked in self.run.take_requests() {
            let outcome = match asked.effect.request {
                "Save" => {
                    let field = |n: &str| asked.request.get(n).and_then(Value::as_str).unwrap_or("").to_string();
                    let bytes = asked.bytes(&["bytes"]).map(|b| b.to_vec()).unwrap_or_default();
                    self.saved.push((field("name"), field("media"), bytes));
                    Outcome::Done
                }
                "Decode" => self.decode(&asked),
                "Encode" => self.encode(&asked),
                other => panic!("a request `{other}`"),
            };
            let _ = self.run.answer(&asked, &outcome);
        }
        wb_run::hex(&self.run.hashes().last().expect("a step").hash.expect("a hash"))
    }

    fn forced(answer: &Answer) -> Option<Outcome> {
        match answer {
            Answer::Real => None,
            Answer::Refuse(r) => Some(Outcome::Refused(*r)),
            Answer::Fail(m) => Some(Outcome::Failed(m.clone())),
        }
    }

    fn decode(&self, asked: &wb_run::Asked) -> Outcome {
        if let Some(o) = Self::forced(&self.decode) {
            return o;
        }
        let Some(bytes) = asked.bytes(&["blob", "hash"]) else {
            return Outcome::Failed("the bytes are not held".to_string());
        };
        let fit = asked.request.get("fit").and_then(Value::as_f64).unwrap_or(0.0).max(0.0) as u32;
        match Codecs.decode(&bytes, fit) {
            Ok(p) => Outcome::decoded(p.width, p.height, p.rgba),
            Err(PictureError::TooLarge) => Outcome::Refused(Refusal::TooLarge),
            Err(PictureError::Failed(m)) => Outcome::Failed(m),
        }
    }

    fn encode(&self, asked: &wb_run::Asked) -> Outcome {
        let Some(rgba) = asked.bytes(&["picture", "rgba"]) else {
            return Outcome::Failed("the bytes are not held".to_string());
        };
        let side = |n: &str| {
            asked
                .request
                .get("picture")
                .and_then(|p| p.get(n))
                .and_then(Value::as_f64)
                .unwrap_or(0.0)
        };
        let (w, h) = (side("width"), side("height"));
        if w < 1.0 || h < 1.0 || w * h * 4.0 != rgba.len() as f64 {
            return Outcome::Failed(format!(
                "`rgba` has {} bytes, and a picture of {w} by {h} has width * height * 4",
                rgba.len()
            ));
        }
        if w * h > MOST_PIXELS as f64 {
            return Outcome::Refused(Refusal::TooLarge);
        }
        if let Some(o) = Self::forced(&self.encode) {
            return o;
        }
        if let Some(bytes) = self.files.borrow_mut().pop_front() {
            return Outcome::encoded(bytes);
        }
        let format = match asked.request.get("format").and_then(Value::as_str) {
            Some("jpeg") => PictureFormat::Jpeg,
            _ => PictureFormat::Png,
        };
        let quality = asked.request.get("quality").and_then(Value::as_f64).unwrap_or(90.0) as u8;
        let picture = Picture {
            width: w as u32,
            height: h as u32,
            rgba: rgba.to_vec(),
        };
        match Codecs.encode(&picture, format, quality) {
            Ok(bytes) => Outcome::encoded(bytes),
            Err(PictureError::TooLarge) => Outcome::Refused(Refusal::TooLarge),
            Err(PictureError::Failed(m)) => Outcome::Failed(m),
        }
    }
}

// ---- files ----

/// A file the driver holds: its id, its text for the script and the JSON the oracle is played it as.
pub struct Held {
    pub id: u32,
    pub name: String,
    pub media: &'static str,
    pub hash: String,
    pub size: i64,
    pub bytes: Vec<u8>,
}

impl Held {
    pub fn new(id: u32, name: &str, bytes: Vec<u8>) -> Held {
        let (hash, size) = blob::put(bytes.clone());
        let media = if name.ends_with(".png") {
            "image/png"
        } else {
            "image/jpeg"
        };
        Held {
            id,
            name: name.to_string(),
            media,
            hash,
            size,
            bytes,
        }
    }

    /// The driver's `BLOB` line, writing the bytes where the driver reads them.
    pub fn blob_line(&self) -> String {
        let path = scratch("picwire-file").join(&self.name);
        std::fs::write(&path, &self.bytes).expect("write");
        format!("BLOB {} {} {} {}\n", self.id, self.size, self.hash, path.display())
    }

    pub fn json(&self) -> String {
        format!(
            r#"{{"name":"{}","media":"{}","blob":{{"size":{},"hash":"{}"}}}}"#,
            self.name, self.media, self.size, self.hash
        )
    }
}

pub fn fixture_png(name: &str) -> Vec<u8> {
    std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../bench/tests/png/fixtures")
            .join(name),
    )
    .unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// A small PNG that is the same size on screen as in the file, a wide one the preview scales down (its longer
/// side is past 480), one with partial alpha, and two of the repository's PNG fixtures.
pub fn png_files() -> Vec<Held> {
    vec![
        Held::new(1, "sky.png", png(&opaque(busy(96, 64)))),
        Held::new(2, "strip.png", png(&opaque(busy(520, 20)))),
        Held::new(3, "glass.png", png(&busy(40, 30))),
        Held::new(4, "filter0.png", fixture_png("rgb8-filter0.png")),
        Held::new(5, "pal.png", fixture_png("pal8.png")),
    ]
}

/// The generator of a seeded sequence (one the seed fixes).
pub struct Lcg(pub u64);

impl Lcg {
    pub fn next(&mut self, n: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 33) % n
    }
}

pub const PHOTO_GIVES: &[&str] = &[
    "give_source",
    "give_brightness",
    "give_contrast",
    "give_blur",
    "give_gray",
    "give_reset",
    "give_save",
];

/// One step of a seeded photo-filter sequence: what is given before it, as the C driver's lines and the oracle's inputs.
pub fn photo_step(rig: &PicRig, files: &[Held], rng: &mut Lcg, k: usize) -> (String, Vec<(String, String)>) {
    let mut script = String::new();
    let mut inputs = Vec::new();
    // the first step opens a picture; a save is asked for now and then, and the rest is the look
    let roll = if k == 0 { 0 } else { rng.next(24) };
    match roll {
        0 => {
            let f = &files[rng.next(files.len() as u64) as usize];
            script += &rig.give("give_source", &[&hex_arg(&f.name), "-", &f.id.to_string()]);
            inputs.push(("source".to_string(), f.json()));
        }
        1..=3 => {
            let v = rng.next(201) as i64 - 100;
            script += &rig.give("give_brightness", &[&v.to_string()]);
            inputs.push(("brightness".to_string(), format!(r#"{{"value":{v}}}"#)));
        }
        4..=5 => {
            let v = rng.next(201) as i64 - 100;
            script += &rig.give("give_contrast", &[&v.to_string()]);
            inputs.push(("contrast".to_string(), format!(r#"{{"value":{v}}}"#)));
        }
        6 => {
            let v = rng.next(8) as i64;
            script += &rig.give("give_blur", &[&v.to_string()]);
            inputs.push(("blur".to_string(), format!(r#"{{"value":{v}}}"#)));
        }
        7 => {
            let v = rng.next(2) == 1;
            script += &rig.give("give_gray", &[&u8::from(v).to_string()]);
            inputs.push(("gray".to_string(), format!(r#"{{"value":{v}}}"#)));
        }
        8 => {
            script += &rig.give("give_reset", &[]);
            inputs.push(("reset".to_string(), "{}".to_string()));
        }
        9..=10 => {
            script += &rig.give("give_save", &[]);
            inputs.push(("save".to_string(), "{}".to_string()));
        }
        _ => {}
    }
    (script, inputs)
}

pub fn photo() -> Fixture {
    Fixture::example("photo-filter", "photo.bench")
}

/// photo-filter through generated C over the vendored codecs, on a seeded sequence over PNG files, against the
/// headless run: every step has the same state hash, and every file the C run saves is the picture the oracle's
/// saves (the bytes of a PNG differ between the two encoders; what they decode to does not).
#[test]
fn photo_filter_on_seeded_sequences_over_png_files_has_the_headless_runs_hashes() {
    let Some(rig) = rig(photo(), PHOTO_GIVES) else {
        return;
    };
    let files = png_files();
    for seed in [1u64, 2, 3] {
        let mut rng = Lcg(seed);
        let mut script = String::new();
        for f in &files {
            script += &f.blob_line();
        }
        script += "OPEN\n";
        let mut oracle = Oracle::open(&rig.fix);
        let mut want = Vec::new();
        for k in 0..90 {
            let (lines, inputs) = photo_step(&rig, &files, &mut rng, k);
            script += &lines;
            script += "STEP\n";
            want.push(oracle.step(&inputs));
        }
        let played = rig.play(&script);
        assert!(played.out.statuses("step").iter().all(|s| *s == 0), "{}", played.out.0);
        assert!(played.out.statuses("give").iter().all(|s| *s == 0), "{}", played.out.0);
        let got = played.out.hashes();
        assert_eq!(&got[1..], &want[..], "seed {seed}: the state after each step");
        // the sequences reach a full save (a decode at full size, the filter, an encode, a save)
        let saves = played.out.saves();
        assert_eq!(saves.len(), oracle.saved.len(), "seed {seed}: the saves");
        for (n, ((name, media, _, _), (oname, omedia, obytes))) in saves.iter().zip(&oracle.saved).enumerate() {
            assert_eq!((name, media), (oname, omedia), "seed {seed}: save {n}");
            let c = Codecs.decode(&played.saved(n), 0).expect("the C encoder's PNG reads");
            let o = Codecs.decode(obytes, 0).expect("the oracle's PNG reads");
            assert_eq!(
                (c.width, c.height, &c.rgba),
                (o.width, o.height, &o.rgba),
                "seed {seed}: save {n} is the same picture"
            );
        }
        assert!(!saves.is_empty(), "seed {seed}: the sequence reaches a save");
    }
}

/// The 48-megapixel defect (project/2026-12-16-macos-legs-findings.md, theme 5): a picture that previews but
/// is past the cap at full size. Its save gets its own message — the picture is too large, and the limit named
/// — not the open failure's words; and a picture that fits still previews and saves in the same run.
#[test]
fn a_save_of_a_picture_past_the_cap_says_it_is_too_large_and_names_the_limit() {
    let Some(rig) = rig(photo(), PHOTO_GIVES) else {
        return;
    };
    // 6000 by 6000: 36 megapixels, 144,000,000 bytes of pixels, past the cap of 134,217,728; the preview fits.
    let big = Held::new(1, "big.png", big_png());
    let small = Held::new(2, "sky.png", png(&opaque(busy(96, 64))));
    let mut script = big.blob_line();
    script += &small.blob_line();
    script += "OPEN\n";
    script += &rig.give("give_source", &[&hex_arg("big.png"), "-", "1"]);
    script += "STEP\nSTEP\n"; // the preview decodes and arrives
    script += &rig.give("give_save", &[]);
    script += "STEP\nSTEP\n"; // the save's full-size decode is refused; the answer arrives
    script += &rig.give("give_source", &[&hex_arg("sky.png"), "-", "2"]);
    script += "STEP\nSTEP\n"; // the second picture previews
    script += &rig.give("give_save", &[]);
    script += "STEP\nSTEP\nSTEP\nSTEP\nSTEP\nSTEP\n"; // it filters, encodes and saves
    let played = rig.play(&script);
    assert!(played.out.statuses("step").iter().all(|s| *s == 0), "{}", played.out.0);
    let texts = played.texts();
    let refusal = texts
        .iter()
        .find(|t| t.contains("Not saved") || t.contains("could not be opened"))
        .unwrap_or_else(|| panic!("no save failure said: {texts:?}"));
    assert!(
        refusal.contains("too large") && refusal.contains("33 megapixels"),
        "the save says the picture is too large and names the limit: {refusal}"
    );
    assert!(
        !refusal.contains("could not be opened"),
        "not the open failure's words: {refusal}"
    );
    // the picture that fits still saves: one save, the small picture's
    let saves = played.out.saves();
    assert_eq!(saves.len(), 1, "only the second picture saves: {}", played.out.0);
    assert_eq!(saves[0].0, "sky-edited.png", "{}", played.out.0);
    let last = texts.last().expect("text");
    assert!(last.contains("Saved sky-edited.png, 96 × 64 pixels."), "{last}");
}

/// photo-filter's run over a calloc'd buffer opened with `buffer_zeroed` is the run over a malloc'd one: the same
/// output line for line (every state hash, text, decode, encode and save of a seeded sequence).
#[test]
fn photo_filter_opened_over_a_zeroed_buffer_is_the_unflagged_run_step_for_step() {
    let Some(rig) = rig(photo(), PHOTO_GIVES) else {
        return;
    };
    let files = png_files();
    let mut rng = Lcg(7);
    let mut script = String::new();
    for f in &files {
        script += &f.blob_line();
    }
    script += "OPEN\n";
    for k in 0..60 {
        script += &photo_step(&rig, &files, &mut rng, k).0;
        script += "STEP\n";
    }
    let plain = rig.play(&script);
    let flagged = rig.play(&format!("ZERO\n{script}"));
    assert!(plain.out.statuses("step").iter().all(|s| *s == 0), "{}", plain.out.0);
    assert!(!plain.out.saves().is_empty(), "the sequence reaches a save");
    assert_eq!(plain.out.0, flagged.out.0, "the flag changes nothing the run says");
}

/// The sequences above must reach a save, or they prove nothing about `Encode` and `Save`.
#[test]
fn a_photo_filter_sequence_decodes_encodes_and_saves() {
    let Some(rig) = rig(photo(), PHOTO_GIVES) else {
        return;
    };
    let files = png_files();
    let mut script = files[1].blob_line();
    script += "OPEN\n";
    script += &rig.give("give_source", &[&hex_arg("strip.png"), "-", "2"]);
    script += "STEP\n";
    script += &rig.give("give_brightness", &["40"]);
    script += "STEP\nSTEP\n";
    script += &rig.give("give_save", &[]);
    for _ in 0..12 {
        script += "STEP\n";
    }
    let played = rig.play(&script);
    assert!(played.out.statuses("step").iter().all(|s| *s == 0), "{}", played.out.0);
    let decodes = played.calls("decode");
    // the preview (the longer side 480) and the full-size save (fit 0)
    assert_eq!(
        decodes.iter().map(|d| d.split(' ').nth(1).unwrap()).collect::<Vec<_>>(),
        ["480", "0"],
        "{decodes:?}"
    );
    assert_eq!(played.calls("encode").len(), 1, "{}", played.out.0);
    let saves = played.out.saves();
    assert_eq!(saves.len(), 1, "{}", played.out.0);
    assert_eq!(
        (saves[0].0.as_str(), saves[0].1.as_str()),
        ("strip-edited.png", "image/png")
    );
    let back = Codecs.decode(&played.saved(0), 0).expect("a PNG");
    assert_eq!((back.width, back.height), (520, 20), "the full size, not the preview's");
    let last = played.texts().pop().expect("a text");
    assert!(last.contains("Saved strip-edited.png, 520 × 20 pixels."), "{last}");
}

fn mean_luma(p: &Picture) -> f64 {
    let n = (p.rgba.len() / 4) as f64;
    p.rgba
        .chunks(4)
        .map(|c| 0.299 * f64::from(c[0]) + 0.587 * f64::from(c[1]) + 0.114 * f64::from(c[2]))
        .sum::<f64>()
        / n
}

/// A JPEG decodes to pixels within a small distance of the oracle's, not the same ones (the pictures README), and
/// the state holds pixels: so the run is held to what does not depend on them. The sizes the Program reads, its
/// words and the file it writes (read back by the oracle) are the headless run's; the saved picture is the source
/// made brighter.
#[test]
fn photo_filter_over_a_jpeg_runs_end_to_end_with_the_headless_runs_sizes_and_words() {
    let Some(rig) = rig(photo(), PHOTO_GIVES) else {
        return;
    };
    let source = busy(128, 80);
    let file = Held::new(
        1,
        "holiday.jpg",
        jpeg(&source, 90, false, jpeg_encoder::SamplingFactor::R_4_2_0),
    );
    let mut script = file.blob_line();
    script += "OPEN\n";
    script += &rig.give("give_source", &[&hex_arg("holiday.jpg"), "-", "1"]);
    script += "STEP\nSTEP\n";
    script += &rig.give("give_brightness", &["40"]);
    script += "STEP\n";
    script += &rig.give("give_save", &[]);
    for _ in 0..12 {
        script += "STEP\n";
    }
    let played = rig.play(&script);
    assert!(played.out.statuses("step").iter().all(|s| *s == 0), "{}", played.out.0);
    let mut oracle = Oracle::open(&rig.fix);
    let mut inputs: Vec<Vec<(String, String)>> = vec![vec![("source".to_string(), file.json())], vec![], vec![]];
    inputs[2].push(("brightness".to_string(), r#"{"value":40}"#.to_string()));
    inputs.push(vec![("save".to_string(), "{}".to_string())]);
    inputs.extend((0..12).map(|_| vec![]));
    for i in &inputs {
        oracle.step(i);
    }
    // the words: the oracle's text is read from its own state's report
    let texts = played.texts();
    let last = texts.last().expect("a text");
    assert!(
        last.starts_with("holiday.jpg 128x80 brightness 40 contrast 0 blur 0 gray false"),
        "{last}"
    );
    assert!(last.contains("Saved holiday-edited.jpg, 128 × 80 pixels."), "{last}");
    // the file: the same JPEG the oracle saves in kind and size, and the source picture, brighter
    let saves = played.out.saves();
    assert_eq!(saves.len(), 1, "{}", played.out.0);
    assert_eq!(
        (saves[0].0.as_str(), saves[0].1.as_str()),
        (oracle.saved[0].0.as_str(), oracle.saved[0].1.as_str())
    );
    assert_eq!(saves[0].0, "holiday-edited.jpg");
    let c = Codecs.decode(&played.saved(0), 0).expect("a JPEG");
    let o = Codecs.decode(&oracle.saved[0].2, 0).expect("the oracle's JPEG");
    assert_eq!((c.width, c.height), (o.width, o.height));
    // the two runs' saves are the same picture to a JPEG's rounding: twice (decode, then encode) at quality 92
    let distance = c
        .rgba
        .iter()
        .zip(&o.rgba)
        .map(|(a, b)| (i32::from(*a) - i32::from(*b)).unsigned_abs())
        .sum::<u32>() as f64
        / c.rgba.len() as f64;
    assert!(
        distance < 6.0,
        "the saved pictures are {distance} levels apart on average"
    );
    let want = Codecs
        .decode(&jpeg(&source, 90, false, jpeg_encoder::SamplingFactor::R_4_2_0), 0)
        .expect("source");
    let lift = mean_luma(&c) - mean_luma(&want);
    assert!(
        (30.0..=60.0).contains(&lift),
        "brightness +40 lifts by about 51 levels, not {lift}"
    );
}

/// A decoded JPEG's sizes follow EXIF and `fit` as the oracle's do, through the whole run.
#[test]
fn a_jpeg_too_wide_for_the_preview_is_scaled_in_the_run_as_in_the_headless_run() {
    let Some(rig) = rig(photo(), PHOTO_GIVES) else {
        return;
    };
    let file = Held::new(
        1,
        "wide.jpg",
        jpeg(&busy(900, 30), 80, true, jpeg_encoder::SamplingFactor::R_4_4_4),
    );
    let mut script = file.blob_line();
    script += "OPEN\n";
    script += &rig.give("give_source", &[&hex_arg("wide.jpg"), "-", "1"]);
    script += "STEP\nSTEP\n";
    let played = rig.play(&script);
    let mut oracle = Oracle::open(&rig.fix);
    oracle.step(&[("source".to_string(), file.json())]);
    oracle.step(&[]);
    let want = Codecs.decode(&file.bytes, 480).expect("oracle");
    assert_eq!((want.width, want.height), (480, 16));
    let last = played.texts().pop().expect("text");
    assert!(last.starts_with("wide.jpg 480x16 "), "{last}");
}

// ---- the thumbnail maker: a non-game Program ----

pub fn thumbnail() -> Fixture {
    Fixture::source("thumbnail", crate::pictures::THUMBNAIL)
}

/// A file in, decoded to 64 pixels, encoded as a PNG, saved: through generated C end to end, with the headless
/// run's state at each step, and a saved file that is the 64-pixel picture.
#[test]
fn a_thumbnail_maker_decodes_to_64_pixels_encodes_a_png_and_saves_it() {
    let Some(rig) = rig(thumbnail(), &["give_source"]) else {
        return;
    };
    let big = busy(300, 200);
    for file in [
        Held::new(1, "big.png", png(&big)),
        Held::new(2, "tiny.png", png(&busy(20, 10))),
        Held::new(3, "pal.png", fixture_png("pal8.png")),
    ] {
        let mut script = file.blob_line();
        script += "OPEN\n";
        script += &rig.give("give_source", &[&hex_arg(&file.name), "-", &file.id.to_string()]);
        script += "STEP\nSTEP\nSTEP\nSTEP\nSTEP\n";
        let played = rig.play(&script);
        assert!(played.out.statuses("step").iter().all(|s| *s == 0), "{}", played.out.0);
        let mut oracle = Oracle::open(&rig.fix);
        let mut want = vec![oracle.step(&[("source".to_string(), file.json())])];
        for _ in 0..4 {
            want.push(oracle.step(&[]));
        }
        assert_eq!(
            &played.out.hashes()[1..],
            &want[..],
            "{}: the state after each step",
            file.name
        );
        let saves = played.out.saves();
        assert_eq!(saves.len(), 1, "{}: {}", file.name, played.out.0);
        assert_eq!(
            (saves[0].0.as_str(), saves[0].1.as_str()),
            ("thumbnail.png", "image/png")
        );
        let thumb = Codecs.decode(&played.saved(0), 0).expect("a PNG");
        let expect = Codecs.decode(&file.bytes, 64).expect("oracle");
        assert_eq!(
            (thumb.width, thumb.height, &thumb.rgba),
            (expect.width, expect.height, &expect.rgba),
            "{}",
            file.name
        );
        assert!(thumb.width.max(thumb.height) <= 64, "{}", file.name);
    }
}

// ---- each outcome ----

/// A Program that says in words what each request became (a `Refusal` by name, a failure's reason, a picture's
/// size and first pixel), over every kind of outcome, and makes an `Encode` that is not a picture.
const PROBE: &str = r#"
use host { File, Blob, Picture, Decode, Decoded, Encode, Encoded, PictureFormat, Refusal }
use view { Node, View, el, text, pick }

pub builder Probe {}

record Press {}
record State { log: String = "" }

fn refusal(why: Refusal) -> String {
  return match why {
    .notOffered => "notOffered"
    .declined => "declined"
    .tooLarge => "tooLarge"
    .limited => "limited"
  }
}

pub language Probe {
  fn clock(p: Probe) -> Clock { return .frame }
  fn init(p: Probe) -> State { return State() }
  fn step(st: inout State, p: Probe,
    source: [File max 1], loose: [File max 1], bad: [Press max 1],
    decodes: inout [Decode max 1], decoded: [Decoded max 2],
    encodes: inout [Encode max 2], encoded: [Encoded max 2]) {
    for f in source {
      decodes.push(Decode(blob: f.blob, fit: 8))
    }
    for f in loose {
      decodes.push(Decode(blob: f.blob, fit: 0 - 3))
    }
    for _ in bad {
      encodes.push(Encode(picture: Picture(width: 3, height: 3, rgba: Bytes(count: 5)), format: .png, quality: 90))
    }
    for d in decoded {
      match d {
        .done(request, picture) => {
          st.log = "{st.log}[dec {picture.width}x{picture.height} {picture.rgba.count} {int(picture.rgba[0])}]"
          encodes.push(Encode(picture: picture, format: .jpeg, quality: 50))
        }
        .refused(request, why) => { st.log = "{st.log}[dec refused {refusal(why)}]" }
        .failed(request, why) => { st.log = "{st.log}[dec failed {why}]" }
      }
    }
    for e in encoded {
      match e {
        .done(request, bytes) => { st.log = "{st.log}[enc done {bytes.count > 100} {int(bytes[0])}]" }
        .refused(request, why) => { st.log = "{st.log}[enc refused {refusal(why)}]" }
        .failed(request, why) => { st.log = "{st.log}[enc failed {why}]" }
      }
    }
  }
  fn text(st: State, p: Probe) -> String { return st.log }
}

pub ui Probe {
  page = .pane(view: studio)
  control source = .file(accept: [".png"])
  fn studio(st: State, p: Probe, v: View) -> Node {
    return el(.div, .(), [el(.button, .(on: pick(source)), [text("Choose")]), text(st.log)])
  }
  preview empty() -> (State, Probe) { return (State(), Probe()) }
}

pub let probe = Probe()
"#;

pub fn probe() -> Fixture {
    Fixture::source("picprobe", PROBE)
}

/// Runs the probe: the file given at the first step, then `steps` more; `dec` and `enc` choose the slots (0 the
/// platform's, 1 NULL, 2 too large, 3 failed, 4 declined). The driver's hashes against the oracle's answering the
/// same way, and the Program's words.
pub fn probe_run(rig: &PicRig, dec: u32, enc: u32, answers: (Answer, Answer), bad: bool) -> (Played, Vec<String>) {
    let file = Held::new(1, "p.png", png(&opaque(busy(40, 20))));
    let mut script = format!("MODE {dec} {enc} 1\n");
    script += &file.blob_line();
    script += "OPEN\n";
    script += &rig.give("give_source", &[&hex_arg("p.png"), "-", "1"]);
    script += "STEP\n";
    let mut oracle = Oracle::open(&rig.fix);
    (oracle.decode, oracle.encode) = answers;
    let mut want = vec![oracle.step(&[("source".to_string(), file.json())])];
    if bad {
        script += &rig.give("give_bad", &[]);
        want.push(oracle.step(&[("bad".to_string(), "{}".to_string())]));
        script += "STEP\n";
    }
    script += "STEP\nSTEP\nSTEP\n";
    for _ in 0..3 {
        want.push(oracle.step(&[]));
    }
    let played = rig.play(&script);
    assert!(played.out.statuses("step").iter().all(|s| *s == 0), "{}", played.out.0);
    assert!(played.out.statuses("give").iter().all(|s| *s == 0), "{}", played.out.0);
    assert_eq!(&played.out.hashes()[1..], &want[..], "the state after each step");
    (played, want)
}

pub fn probe_rig() -> Option<PicRig> {
    rig(probe(), &["give_source", "give_bad", "give_loose"])
}

/// A decode that answers `.done`, then an encode that does: the picture is in the run's memory (its size, its
/// byte count and its first pixel), and the bytes of the file.
#[test]
fn a_decoded_picture_is_the_programs_value_and_an_encoded_file_its_bytes() {
    let Some(rig) = probe_rig() else {
        return;
    };
    let (played, _) = probe_run(&rig, 0, 0, (Answer::Real, Answer::Real), false);
    let last = played.texts().pop().expect("text");
    let want = Codecs.decode(&png(&opaque(busy(40, 20))), 8).expect("oracle");
    assert_eq!(
        last,
        format!(
            "[dec {}x{} {} {}][enc done true 255]",
            want.width,
            want.height,
            want.rgba.len(),
            want.rgba[0]
        ),
        "the decoded picture and the JPEG's first byte"
    );
    // the slots saw the request's own values: `fit` 8, then a JPEG at quality 50 of the decoded size
    let decode = played.calls("decode");
    assert_eq!(decode.len(), 1, "{}", played.out.0);
    assert_eq!(decode[0].split(' ').nth(1), Some("8"), "{decode:?}");
    assert_eq!(
        played.calls("encode"),
        [format!("{}x{} 1 50 real 0", want.width, want.height)]
    );
}

/// What each way a host can answer comes to in the Program, held to the headless run answering the same way: the
/// refusals by name (a NULL slot is `.notOffered`) and a failure with its reason.
#[test]
fn every_outcome_of_a_decode_reaches_the_program_as_the_headless_run_answers_it() {
    let Some(rig) = probe_rig() else {
        return;
    };
    let cases: [(u32, Answer, &str); 4] = [
        (1, Answer::Refuse(Refusal::NotOffered), "[dec refused notOffered]"),
        (2, Answer::Refuse(Refusal::TooLarge), "[dec refused tooLarge]"),
        (
            3,
            Answer::Fail("mock decode failed".to_string()),
            "[dec failed mock decode failed]",
        ),
        (4, Answer::Refuse(Refusal::Declined), "[dec refused declined]"),
    ];
    for (mode, answer, words) in cases {
        let (played, _) = probe_run(&rig, mode, 0, (answer, Answer::Real), false);
        assert_eq!(played.texts().pop().expect("text"), words, "decode slot mode {mode}");
        // a decode that was not answered `.done` pushed no encode
        assert!(played.calls("encode").is_empty(), "{}", played.out.0);
        // a NULL slot is not called
        assert_eq!(played.calls("decode").len(), usize::from(mode != 1), "{}", played.out.0);
    }
}

/// The same for an `Encode`: the decode is the platform's, the encode slot is replaced.
#[test]
fn every_outcome_of_an_encode_reaches_the_program_as_the_headless_run_answers_it() {
    let Some(rig) = probe_rig() else {
        return;
    };
    let cases: [(u32, Answer, &str); 4] = [
        (1, Answer::Refuse(Refusal::NotOffered), "[enc refused notOffered]"),
        (2, Answer::Refuse(Refusal::TooLarge), "[enc refused tooLarge]"),
        (
            3,
            Answer::Fail("mock encode failed".to_string()),
            "[enc failed mock encode failed]",
        ),
        (4, Answer::Refuse(Refusal::Declined), "[enc refused declined]"),
    ];
    for (mode, answer, words) in cases {
        let (played, _) = probe_run(&rig, 0, mode, (Answer::Real, answer), false);
        let last = played.texts().pop().expect("text");
        assert!(last.ends_with(words), "encode slot mode {mode}: {last}");
        assert!(last.starts_with("[dec "), "{last}");
        assert_eq!(played.calls("encode").len(), usize::from(mode != 1), "{}", played.out.0);
    }
}

/// A slot that answers `.done` with more than one blob may hold ([host.blob-cap]) is `.tooLarge`, for the
/// pixels of a `Decode` and the file of an `Encode` alike, as the headless run judges the same answers.
#[test]
fn an_answer_past_the_blob_cap_is_too_large_whatever_the_slot_says() {
    let Some(rig) = probe_rig() else {
        return;
    };
    let too_large = || Answer::Refuse(Refusal::TooLarge);
    let (played, _) = probe_run(&rig, 7, 0, (too_large(), Answer::Real), false);
    assert_eq!(played.texts().pop().expect("text"), "[dec refused tooLarge]");
    let (played, _) = probe_run(&rig, 0, 7, (Answer::Real, too_large()), false);
    let last = played.texts().pop().expect("text");
    assert!(last.starts_with("[dec "), "{last}");
    assert!(last.ends_with("[enc refused tooLarge]"), "{last}");
}

/// An `Encode` whose `rgba` is not `width * height * 4` bytes is `.failed` before a slot is asked, in the words
/// the headless run uses.
#[test]
fn an_encode_that_is_no_picture_is_failed_without_asking_the_slot() {
    let Some(rig) = probe_rig() else {
        return;
    };
    let (played, _) = probe_run(&rig, 0, 0, (Answer::Real, Answer::Real), true);
    let last = played.texts().pop().expect("text");
    assert!(
        last.contains("[enc failed `rgba` has 5 bytes, and a picture of 3 by 3 has width * height * 4]"),
        "{last}"
    );
    // the one encode the slot saw is the decoded picture's, not the bad one
    assert_eq!(played.calls("encode").len(), 1, "{}", played.out.0);
}

/// A file no codec reads is `.failed` with a reason. The codecs' words differ, so only that there is one is held.
#[test]
fn a_file_that_is_no_picture_is_failed_with_a_reason() {
    let Some(rig) = probe_rig() else {
        return;
    };
    let junk = Held::new(1, "p.png", b"this is not a picture at all".to_vec());
    let mut script = junk.blob_line();
    script += "OPEN\n";
    script += &rig.give("give_source", &[&hex_arg("p.png"), "-", "1"]);
    script += "STEP\nSTEP\nSTEP\n";
    let played = rig.play(&script);
    assert!(played.out.statuses("step").iter().all(|s| *s == 0), "{}", played.out.0);
    let last = played.texts().pop().expect("text");
    assert!(
        last.starts_with("[dec failed ") && last.len() > "[dec failed ]".len(),
        "{last}"
    );
}

/// A picture past the run's memory is the run's trap (`memory`), at the step that performs the request, and the
/// pixels the codec made are not leaked (the sanitizers would say).
#[test]
fn a_picture_that_does_not_fit_the_runs_memory_traps_the_run_and_leaks_nothing() {
    let Some(rig) = rig(photo(), PHOTO_GIVES) else {
        return;
    };
    let file = Held::new(1, "big.png", png(&opaque(busy(200, 200))));
    let mut script = file.blob_line();
    script += "OPEN\n";
    script += &rig.give("give_source", &[&hex_arg("big.png"), "-", "1"]);
    // the 160,000 bytes of pixels do not fit what the buffer has left
    script += "STEP\nSTEP\n";
    let played = rig.play_with(rig.memory_min + 100_000, &script);
    assert_eq!(played.out.statuses("open"), [0], "{}", played.out.0);
    assert_eq!(
        played.out.statuses("step"),
        [2, 6],
        "WB_TRAPPED, then WB_BAD_CALL: {}",
        played.out.0
    );
    // the same file in a buffer that holds it is a picture
    let played = rig.play_with(1 << 25, &script);
    assert_eq!(played.out.statuses("step"), [0, 0], "{}", played.out.0);
}

/// What a picture adds to the buffer: `<P>_MEMORY_MIN` plus width * height * 4 bytes, rounded up to a power of
/// two (the allocator's size class), for the one copy a decode leaves the Program holding. Bisected on the
/// 200 x 200 file of the test above: 313,040 bytes where MEMORY_MIN is 71,600 and the block 262,144.
#[test]
fn a_decoded_picture_needs_its_pixels_over_memory_min_and_no_more() {
    let Some(rig) = rig(photo(), PHOTO_GIVES) else {
        return;
    };
    let file = Held::new(1, "big.png", png(&opaque(busy(200, 200))));
    let mut script = file.blob_line();
    script += "OPEN\n";
    script += &rig.give("give_source", &[&hex_arg("big.png"), "-", "1"]);
    script += "STEP\nSTEP\n";
    let works = |size: usize| rig.play_with(size, &script).out.statuses("step") == [0, 0];
    let (mut lo, mut hi) = (rig.memory_min / 16, (1usize << 24) / 16);
    assert!(works(hi * 16), "a large buffer holds it");
    while lo + 1 < hi {
        let mid = (lo + hi) / 2;
        if works(mid * 16) {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    let need = hi * 16;
    let pixels = 200 * 200 * 4;
    eprintln!(
        "PICTURE need {need} min {} pixels {pixels} extra {}",
        rig.memory_min,
        need - rig.memory_min
    );
    assert!(
        need > rig.memory_min + pixels,
        "the pixels are held in the run's memory"
    );
    assert!(
        need <= rig.memory_min + pixels.next_power_of_two(),
        "a picture needs its pixels, in one power-of-two block, over MEMORY_MIN: {need}"
    );
}

/// A `fit` below 0 asks for no scaling, as 0 does: the slot is asked for fit 0 and the picture keeps its size.
#[test]
fn a_negative_fit_asks_for_the_pictures_own_size() {
    let Some(rig) = probe_rig() else {
        return;
    };
    let file = Held::new(1, "p.png", png(&opaque(busy(40, 20))));
    let mut script = file.blob_line();
    script += "OPEN\n";
    script += &rig.give("give_loose", &[&hex_arg("p.png"), "-", "1"]);
    script += "STEP\nSTEP\nSTEP\n";
    let played = rig.play(&script);
    let mut oracle = Oracle::open(&rig.fix);
    let mut want = vec![oracle.step(&[("loose".to_string(), file.json())])];
    want.extend((0..2).map(|_| oracle.step(&[])));
    assert_eq!(&played.out.hashes()[1..], &want[..]);
    assert_eq!(
        played.calls("decode")[0].split(' ').nth(1),
        Some("0"),
        "{}",
        played.out.0
    );
    assert!(played.texts().pop().expect("text").starts_with("[dec 40x20 3200 "));
}
