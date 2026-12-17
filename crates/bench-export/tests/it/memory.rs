//! `<P>_MEMORY_MIN` measured: for each exported Program of the corpus, the smallest buffer in which open
//! and a step succeed (bisected, with the header's own minimum check switched off so that the real need is
//! what answers), held to the header's constant; and the memory traps of `open` and of a give, which leave
//! the run reporting `WB_TRAPPED` and then `WB_BAD_CALL` with no live block left over.
//!
//! The bisection assumes more room never hurts (a run that works in N bytes works in N + 16), which holds:
//! the allocator takes from one linear memory.

use crate::cc::{compile, compilers, scratch};
use crate::fixtures::Fixture;
use bench_c::Budgets;
use bench_export::header::{KEPT_FACTOR, WB_H};
use bench_export::session::{Session, session};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::process::Stdio;

/// How much of the corpus a measure may waste: MEMORY_MIN is at most this many times the smallest buffer
/// that works. 4 is the bar: a header that asks for four times what a Program needs makes a caller on a
/// small machine refuse a Program that would run, while the constant exists to spare the caller from
/// measuring; below 4x the margin is honest headroom for what a step grows.
pub const WASTE_BAR: f64 = 4.0;

/// The driver: warms a store with one run in a large buffer (open, two steps, close; the store keeps the
/// last write), then opens in `argv[1]` bytes, steps twice, reads the text and closes. Prints
/// `open <s> step <s> <s> text <s> close <s> live <n>`.
const DRIVER: &str = r#"
#define WB_TEST_HOOKS 1
#include "@P@.c"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
static char doc[1 << 20];
static size_t doclen;
static int sread(void *c, const char *prog, wb_text *j) { (void)c; (void)prog; j->utf8 = doc; j->len = doclen; return 0; }
static int swrite(void *c, const char *prog, const char *json, size_t len) {
  (void)c; (void)prog;
  if (len < sizeof doc) { memcpy(doc, json, len); doclen = len; }
  return 0;
}
static wb_host host;
static int phase = 2;
static __attribute__((unused)) wb_WallTime now ={1767268800000ll, 0};
static int go(size_t size, int quiet, int warm) {
  unsigned char *buf = malloc(size + 3);
  @P@_run *run = NULL;
  wb_options o;
  wb_status s, a = WB_OK, b = WB_OK, t = WB_OK, c;
  wb_text txt;
  memset(&o, 0, sizeof o);
  s = @P@_open(buf + 3, size, &host, &o, &run);
  if (s == WB_OK && phase >= 1) {
    for (; warm > 0; warm--) (void)(@STEP@);
    a = @STEP@;
    if (a == WB_IDLE) a = WB_OK;
    b = @STEP@;
    if (b == WB_IDLE) b = WB_OK;
#if @HAS_TEXT@
    if (phase >= 2) t = @P@_text(run, &txt);
#endif
    (void)txt;
  }
  if (run) {
    unsigned live;
    c = @P@_close(run);
    live = @P@_test_live(run);
    if (!quiet) printf("open %d step %d %d text %d close %d live %u\n", s, a, b, t, c, live);
  } else if (!quiet) {
    printf("open %d step 0 0 text 0 close 0 live 0\n", s);
  }
  free(buf);
  return (int)s;
}
int main(int argc, char **argv) {
  size_t size = argc > 1 ? (size_t)atol(argv[1]) : (size_t)1 << 22;
  if (argc > 2) phase = atoi(argv[2]);
  host.store_read = sread;
  host.store_write = swrite;
  printf("runbytes %zu\n", @P@_test_run_bytes());
  go((size_t)1 << 25, 1, argc > 3 ? atoi(argv[3]) : 0);
  printf("doc %zu\n", doclen);
  go(size, 0, 0);
  return 0;
}
"#;

/// A Program built to C with a driver that takes its buffer size from `argv[1]`.
struct Rig {
    label: String,
    bin: PathBuf,
    memory_min: u64,
    run_object: u64,
    /// How many steps the warming run makes before it closes (a Program that keeps a growing document).
    warm: u32,
}

impl Rig {
    fn run(&self, size: u64, phase: u32) -> String {
        let out = Command::new(&self.bin)
            .args([size.to_string(), phase.to_string(), self.warm.to_string()])
            .output()
            .expect("runs");
        assert!(
            out.status.success(),
            "{}: the driver ended {:?} in {size} bytes: {}",
            self.label,
            out.status,
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).expect("utf-8")
    }

    /// Whether open, two steps (an idle step counts as well), the text and the close all went well in `size`.
    fn works(&self, size: u64, phase: u32) -> bool {
        let o = self.run(size, phase);
        let f: Vec<&str> = o
            .lines()
            .find(|l| l.starts_with("open "))
            .unwrap_or("")
            .split_whitespace()
            .collect();
        // open 0 step A B text T close C live N
        f.len() == 11 && f[1] == "0" && f[3] == "0" && f[4] == "0" && f[6] == "0"
    }

    /// The smallest size at which it works (16-byte steps), by bisection from a size that does.
    fn smallest(&self, hi: u64, phase: u32) -> u64 {
        assert!(
            self.works(hi, phase),
            "{}: does not work in {hi} bytes: {}",
            self.label,
            self.run(hi, phase)
        );
        let (mut lo, mut hi) = (0u64, hi / 16);
        while lo + 1 < hi {
            let mid = (lo + hi) / 2;
            if self.works(mid * 16, phase) {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        hi * 16
    }
}

fn build(exe: &str, label: &str, s: &Session, floor: bool) -> Rig {
    build_with(exe, label, s, floor, DRIVER, &["-O1"])
}

fn build_with(exe: &str, label: &str, s: &Session, floor: bool, driver: &str, flags: &[&str]) -> Rig {
    let p = s.header.prefix.clone();
    let dir = scratch(&format!("memory-{label}"));
    let put = |n: &str, t: &str| std::fs::write(dir.join(n), t).expect("write");
    // the header's own minimum is the first field of the program table: zero it so the real need answers
    let want = format!("bs_{p}_prog = {{\n  {}u,", s.header.memory_min);
    assert!(
        s.c.contains(&want),
        "{label}: the program table's first field is the minimum"
    );
    let c = if floor {
        s.c.replacen(&want, &format!("bs_{p}_prog = {{\n  0u,"), 1)
    } else {
        s.c.clone()
    };
    put("wb.h", WB_H);
    put(&format!("{p}.h"), &s.header.text);
    put(&format!("{p}.c"), &c);
    put("bench_math.h", bench_c::MATH_H);
    put("bench_math.c", bench_c::MATH_C);
    let has = |f: &str| s.header.protos.iter().any(|x| x.name == format!("{p}_{f}"));
    let wall = s
        .header
        .protos
        .iter()
        .any(|x| x.name == format!("{p}_step") && x.params.len() > 1);
    let step = if !has("step") {
        "WB_OK".to_string()
    } else if wall {
        format!("{p}_step(run, now)")
    } else {
        format!("{p}_step(run)")
    };
    let main = driver
        .replace("@P@", &p)
        .replace("@STEP@", &step)
        .replace("@HAS_TEXT@", if has("text") { "1" } else { "0" });
    put("main.c", &main);
    let mainc = dir.join("main.c");
    let math = dir.join("bench_math.c");
    let bin = dir.join("measure");
    let dir_s = dir.to_str().expect("utf-8");
    let mut srcs: Vec<&Path> = vec![&mainc];
    if !s.math.is_empty() {
        srcs.push(&math);
    }
    let mut f: Vec<&str> = vec!["-I", dir_s];
    f.extend(flags);
    f.push("-lm");
    compile(exe, &srcs, &bin, &f).unwrap_or_else(|e| panic!("{label}: does not compile:\n{e}"));
    Rig {
        label: label.to_string(),
        bin,
        memory_min: s.header.memory_min,
        run_object: s.header.memory.run_object,
        warm: 0,
    }
}

/// The sweep's Programs that are not single Programs: a `Workbench()` composition, which `session` refuses
/// ("no `init` hook") and the compose leaf exports whole instead (parity.rs exports it as a composition, so it
/// is not in parity's `REFUSED`). Skipped by name, with the reason, so a composition that stops being one panics.
const COMPOSITIONS: &[(&str, &str)] = &[(
    "lens-bench:lensBench",
    "a Workbench() composition: exported whole by the compose leaf",
)];

/// Every Program of the corpus and the examples that exports, with its label. A Program the export is known to
/// refuse (`parity::REFUSED`) or a known composition is skipped and counted; any other refusal is a panic naming
/// the Program and the reason, so a Program that stops exporting cannot vanish from the sweep unseen.
fn exported() -> Vec<(String, Session)> {
    let mut fixtures = Fixture::corpus();
    // reaction-diffusion is absent on purpose: its first step builds a 256x256 picture, which MEMORY_MIN leaves to the caller.
    for (dir, entry) in [
        ("epidemic", "epidemic.bench"),
        ("csv-explorer", "program.bench"),
        ("fm-synth", "fm-synth.bench"),
        ("lens-bench", "lens-bench.bench"),
        ("data-desk", "roastery.bench"),
        ("grotesk", "grotesk.bench"),
        ("chip8", "chip8.bench"),
        ("loan-explorer", "loan-explorer.bench"),
    ] {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples")
            .join(dir)
            .join(entry);
        // A silent skip lets a renamed example vanish from the sweep: the path must exist.
        assert!(path.exists(), "the sweep names {} but it is not there", path.display());
        fixtures.push(Fixture::example(dir, entry));
    }
    fixtures.push(Fixture::source("slice", crate::ports::SLICE));
    let mut v = Vec::new();
    let (mut swept, mut refused) = (0usize, 0usize);
    for mut fix in fixtures {
        for name in fix.eval.programs() {
            let label = format!("{}:{name}", fix.name);
            swept += 1;
            match session(fix.ck, &mut fix.eval, &name, Budgets::Keep) {
                Ok(s) => v.push((label, s)),
                Err(e) => {
                    if crate::parity::REFUSED.iter().any(|(l, _)| *l == label)
                        || COMPOSITIONS.iter().any(|(l, _)| *l == label)
                    {
                        refused += 1;
                    } else {
                        panic!("{label} is refused by the export for an unlisted reason: {e}");
                    }
                }
            }
        }
    }
    eprintln!(
        "swept {swept} Programs: {} exported, {refused} refused by export",
        v.len()
    );
    v
}

/// Every exported Program's smallest working buffer, each bisected on a thread of its own.
#[test]
fn memory_min_is_enough_and_not_wasteful_for_every_program_of_the_corpus() {
    let Some((_, exe)) = compilers().into_iter().next() else {
        eprintln!("skipping: no C compiler");
        return;
    };
    let rigs: Vec<Rig> = exported()
        .iter()
        .map(|(label, s)| build(&exe, &label.replace(':', "-"), s, true))
        .collect();
    let rows: Vec<(String, u64, u64, u64)> = std::thread::scope(|sc| {
        let hs: Vec<_> = rigs
            .iter()
            .map(|rig| {
                sc.spawn(move || {
                    let hi = rig.memory_min * 2 + (1 << 20);
                    let bytes: u64 = rig
                        .run(hi, 0)
                        .lines()
                        .next()
                        .and_then(|l| l.strip_prefix("runbytes "))
                        .and_then(|n| n.parse().ok())
                        .expect("the run object's size");
                    assert!(
                        bytes + 16 <= rig.run_object,
                        "{}: the run object is {bytes} bytes, the header allows {}",
                        rig.label,
                        rig.run_object
                    );
                    let open = rig.smallest(hi, 0);
                    let need = rig.smallest(hi, 2);
                    (rig.label.clone(), rig.memory_min, open, need)
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().expect("measured")).collect()
    });
    for (label, min, open, need) in &rows {
        eprintln!(
            "MEASURE {label}: min {min} open {open} open+step+text {need} ratio {:.2}",
            *min as f64 / *need as f64
        );
    }
    for (label, min, _, need) in rows {
        assert!(
            min >= need,
            "{label}: MEMORY_MIN {min} is less than the {need} bytes it needs"
        );
        assert!(
            (min as f64) <= need as f64 * WASTE_BAR,
            "{label}: MEMORY_MIN {min} wastes more than {WASTE_BAR}x of the {need} bytes it needs"
        );
    }
}

/// A Program that keeps a growing list: its document is read when the store opens and written after a step.
const KEEPER: &str = r#"
record State {
  persist log: [String max 900] = [],
  n: int = 0,
}
pub builder Keeper {}
pub language Keeper {
  fn clock(p: Keeper) -> Clock { return .tick(seconds: 1) }
  fn init(p: Keeper) -> State { return State() }
  fn step(st: inout State, p: Keeper, t: Time) {
    st.log.push("entry number {st.n} of the kept log, some words to fill it out")
    st.n += 1
  }
  fn text(st: State, p: Keeper) -> String { return "n {st.n}" }
}
pub let keeper = Keeper()
"#;

/// What a stored document adds to the buffer a Program needs, against the header's `KEPT_FACTOR`: the tree of
/// the document is built in the run's memory when the store is read, and again when it is written, and the
/// restored values are the Program's own. Measured on `KEEPER` with documents of 1.3, 12 and 50 KB: 12.2,
/// 12.9 and 13.9 times the document's size over the need with none.
#[test]
fn a_kept_document_needs_at_most_the_documented_multiple_of_its_size() {
    let Some((_, exe)) = compilers().into_iter().next() else {
        eprintln!("skipping: no C compiler");
        return;
    };
    let mut fix = Fixture::source("keeper", KEEPER);
    let s = session(fix.ck, &mut fix.eval, &fix.program, Budgets::Keep).expect("exports");
    let mut rig = build(&exe, "keeper", &s, true);
    let mut base = 0;
    for warm in [0u32, 20, 200, 800] {
        rig.warm = warm;
        let hi = rig.memory_min * 2 + (4 << 20) + (1 << 20);
        let need = rig.smallest(hi, 2);
        let doc: u64 = rig
            .run(hi, 2)
            .lines()
            .find_map(|l| l.strip_prefix("doc "))
            .and_then(|n| n.parse().ok())
            .expect("the document's size");
        if warm == 0 {
            base = need;
            assert!(
                rig.memory_min >= need,
                "MEMORY_MIN {} opens it with no document: {need}",
                rig.memory_min
            );
            continue;
        }
        eprintln!(
            "KEPT warm {warm}: document {doc} bytes, need {need}, {:.1} times the document over {base}",
            (need - base) as f64 / doc as f64
        );
        assert!(
            rig.memory_min + KEPT_FACTOR * doc >= need,
            "MEMORY_MIN {} and {KEPT_FACTOR} times a document of {doc} bytes is less than the {need} needed",
            rig.memory_min
        );
        assert!(
            (need - base) as f64 >= doc as f64,
            "the document's tree takes at least its size: {need} over {base}"
        );
    }
}

/// A run out of memory, under the sanitizers: `argv[1]` is the mode (`open`: open in `argv[2]` bytes;
/// `give`: open in `argv[2]` and give a tap whose text is 100,000 bytes), then each call after the trap.
/// The buffer is malloc'd, so a write past it is the sanitizer's. Prints one line a call.
const OOM_DRIVER: &str = r#"
#define WB_TEST_HOOKS 1
#include "@P@.c"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
static void show(const char *what, @P@_run *run, int st) {
  wb_trap t;
  printf("%s %d", what, st);
  if (run) { t = @P@_trap(run); printf(" trap %d %s", (int)t.kind, t.name); printf(" live %u", @P@_test_live(run)); }
  printf("\n");
}
int main(int argc, char **argv) {
  int give = argc > 1 && !strcmp(argv[1], "give");
  size_t size = argc > 2 ? (size_t)atol(argv[2]) : 0;
  unsigned char *buf = malloc(size + 3);
  @P@_run *run = NULL;
  wb_status s = @P@_open(buf + 3, size, NULL, NULL, &run);
  wb_text txt;
  show("open", run, s);
  if (run && s == WB_OK && give) {
    char *big = malloc(100001);
    memset(big, 'x', 100000);
    big[100000] = 0;
    show("give", run, @P@_give_tap(run, 0.5, @P@_Kind_a, 1, big));
    show("give again", run, @P@_give_tap(run, 0.5, @P@_Kind_a, 1, "small"));
    free(big);
  }
  if (run) {
    show("step", run, @P@_step(run));
    show("text", run, @P@_text(run, &txt));
    show("close", run, @P@_close(run));
  }
  free(buf);
  return 0;
}
"#;

const SAN: &[&str] = &["-O1", "-fsanitize=address,undefined", "-fno-sanitize-recover=undefined"];

fn oom(rig: &Rig, mode: &str, size: u64) -> Vec<String> {
    let out = Command::new(&rig.bin)
        .args([mode.to_string(), size.to_string()])
        .stderr(Stdio::piped())
        .output()
        .expect("runs");
    assert!(
        out.status.success(),
        "{mode} in {size} bytes: {:?}: {}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout)
        .expect("utf-8")
        .lines()
        .map(String::from)
        .collect()
}

/// The status a line of `show` reports.
fn status_of(line: &str) -> i32 {
    line.split_whitespace()
        .find_map(|w| w.parse().ok())
        .unwrap_or_else(|| panic!("no status in `{line}`"))
}

/// `open` in a buffer too small for what it builds (init, the queues): below the real need, at every size
/// from the least that holds the Program's own memory, the answer is `WB_TOO_SMALL` (no run) or `WB_TRAPPED`
/// (the run is there: its trap is `memory`), then `WB_BAD_CALL` for a step and a text, `close` is safe and the
/// live count does not move after the trap. The sanitizers watch every byte of the buffer. (LeakSanitizer does
/// not run on macOS; the buffer is the caller's and the run takes nothing from the host, so the live-block
/// count and the sanitizers' bounds are the checks.)
#[test]
fn open_running_out_of_memory_traps_and_leaves_a_run_that_answers_bad_call() {
    let Some((_, exe)) = compilers().into_iter().next() else {
        eprintln!("skipping: no C compiler");
        return;
    };
    let mut fix = Fixture::source("slice", crate::ports::SLICE);
    let s = session(fix.ck, &mut fix.eval, &fix.program, Budgets::Keep).expect("exports");
    let plain = build(&exe, "oom-plain", &s, true);
    let need = plain.smallest(plain.memory_min * 2, 0);
    let rig = build_with(&exe, "oom-open", &s, true, OOM_DRIVER, SAN);
    let (mut trapped, mut small) = (0, 0);
    let mut size = need - 16;
    while size > 0 {
        let lines = oom(&rig, "open", size);
        match status_of(&lines[0]) {
            5 => {
                small += 1;
                assert_eq!(lines.len(), 1, "no run: nothing to ask: {lines:?}");
            }
            2 => {
                trapped += 1;
                assert!(lines[0].contains("trap 12 memory"), "the trap is `memory`: {lines:?}");
                let live = lines[0].rsplit(' ').next().expect("live count");
                assert_eq!(status_of(&lines[1]), 6, "step: WB_BAD_CALL: {lines:?}");
                assert_eq!(status_of(&lines[2]), 6, "text: WB_BAD_CALL: {lines:?}");
                assert_eq!(status_of(&lines[3]), 0, "close answers: {lines:?}");
                assert!(
                    lines[1..].iter().all(|l| l.rsplit(' ').next() == Some(live)),
                    "the live count does not move after the trap: {lines:?}"
                );
            }
            other => panic!("open in {size} bytes answered {other}: {lines:?}"),
        }
        size = size.saturating_sub(1013);
    }
    eprintln!("OOM open: below {need} bytes, {trapped} sizes trapped and {small} answered too small");
    assert!(
        trapped > 5 && small > 0,
        "the sweep met both answers: {trapped} {small}"
    );
    // the header's own minimum still refuses what it did before: too small, no run
    let rig_min = build_with(&exe, "oom-min", &s, false, OOM_DRIVER, SAN);
    let lines = oom(&rig_min, "open", s.header.memory_min - 1);
    assert_eq!(status_of(&lines[0]), 5, "WB_TOO_SMALL: {lines:?}");
}

/// A give whose text does not fit the buffer: the text is copied into the run after the slot is taken, so the
/// run runs out mid-give. The give answers `WB_TRAPPED`, the run is discarded as any trapped run (the next give,
/// step and text answer `WB_BAD_CALL`, `close` is safe), the sanitizers see no bad byte, and a run opened
/// afresh in the same size works (no state outlives a run).
#[test]
fn a_give_running_out_of_memory_mid_copy_traps_and_discards_the_run() {
    let Some((_, exe)) = compilers().into_iter().next() else {
        eprintln!("skipping: no C compiler");
        return;
    };
    let mut fix = Fixture::source("slice", crate::ports::SLICE);
    let s = session(fix.ck, &mut fix.eval, &fix.program, Budgets::Keep).expect("exports");
    let rig = build_with(&exe, "oom-give", &s, false, OOM_DRIVER, SAN);
    let min = s.header.memory_min;
    let lines = oom(&rig, "give", min);
    assert_eq!(status_of(&lines[0]), 0, "open in MEMORY_MIN: {lines:?}");
    assert_eq!(status_of(&lines[1]), 2, "the give traps: {lines:?}");
    assert!(lines[1].contains("trap 12 memory"), "{lines:?}");
    let live = lines[1].rsplit(' ').next().expect("live count");
    for (i, want) in [(2, 6), (3, 6), (4, 6), (5, 0)] {
        assert_eq!(status_of(&lines[i]), want, "line {i} of {lines:?}");
        assert_eq!(
            lines[i].rsplit(' ').next(),
            Some(live),
            "the live count holds: {lines:?}"
        );
    }
    // the same give in a buffer that holds the text copies it and the run goes on
    let lines = oom(&rig, "give", min + (1 << 20));
    assert_eq!(status_of(&lines[1]), 0, "the give fits: {lines:?}");
    assert_eq!(status_of(&lines[2]), 0, "and so does the next: {lines:?}");
    assert_eq!(status_of(&lines[3]), 0, "step: {lines:?}");
}
