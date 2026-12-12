//! The CLI platform (c/platform_cli.c): the store file in `wb run --store`'s form, the saves' naming as
//! `wb run --out` gives it, blobs from files under the caps of `[host.blob-cap]`, and the clock. The driver
//! (below) is compiled with the platform, hash.c and json.c: one operation per argv, one line of
//! answers per operation, for these tests to read.

use crate::cc::{compile, compilers, hash_c, json_c, platform_cli_c, scratch};
use crate::fixtures::Fixture;
use crate::rt_common::Gen;
use bench_rt::json::val_to_json;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};
use wb_base::Value;
use wb_base::json::canonical;
use wb_base::sha256_hex;
use wb_host::{DEFAULT_NOW_EPOCH_MS, parse_instant};
use wb_run::blobs::{BlobCaps, MAX_BLOB_BYTES, refusal};
use wb_sweep::Sweep;

const DRIVER_C: &str = r#"/* The test driver of the CLI platform (c/platform_cli.c): one operation per argv, one line of
 * answers per operation, for a Rust test to read. Compiled with the platform, hash.c and json.c.
 *
 * file <path>                 F <r> [<size> <hash> <name> <blob_size> <whole> <window> <past> <negative> <unknown>]
 * caps <path>...              one "C <r>" per path, one wb_cli
 * store-read <store> <prog>   SR <r> [<len> <hex of the text>]
 * store-write <store> <prog> <textfile|->   SW <r>   ("-" is an empty text)
 * saveList <out> <bytesfile|-> <name>...    one "SA <outcome> [<why>]" per name, one wb_cli
 * times <file>                one "T <r> [<epochMs> <offsetMinutes>]" per line of the file
 * dates <file>                one "D <r> [<epochMs> <offsetMinutes>]" per line of the file
 * now                         NOW <epochMs> <offsetMinutes>
 * slots <store|-> <out|->     SL <blob_size> <blob_read> <store_read> <store_write> <save>
 * nulls                       N <file-null-cli> <file-null-path> <file-null-out> <host-null> <time-date-null>
 */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "wb_cli.h"

/* The file's bytes in a malloc'd buffer, or NULL when it cannot be read. */
static uint8_t *read_file(const char *path, size_t *len) {
  FILE *f;
  uint8_t *buf = NULL;
  size_t cap = 0, n = 0;
  f = fopen(path, "rb");
  if (f == NULL) return NULL;
  for (;;) {
    size_t want, got;
    if (n == cap) {
      uint8_t *next;
      cap = cap ? cap * 2 : 65536;
      next = realloc(buf, cap);
      if (next == NULL) {
        free(buf);
        fclose(f);
        return NULL;
      }
      buf = next;
    }
    want = cap - n;
    got = fread(buf + n, 1, want, f);
    n += got;
    if (got != want) {
      if (ferror(f)) {
        free(buf);
        fclose(f);
        return NULL;
      }
      break;
    }
  }
  fclose(f);
  *len = n;
  return buf;
}

static int op_file(const char *path) {
  wb_cli *cli = wb_cli_new(NULL, NULL);
  wb_Blob blob;
  const char *name = NULL;
  int r;
  if (cli == NULL) {
    puts("N 1");
    return 1;
  }
  r = wb_cli_file(cli, path, &blob, &name);
  if (r != 0) {
    printf("F 1\n");
    wb_cli_free(cli);
    return 0;
  }
  {
    const wb_host *h = wb_cli_host(cli);
    size_t flen = 0;
    int whole = 0, win = 0, past = 0, neg = 0, unk = 0;
    int64_t bsz = h->blob_size(h->ctx, blob.hash);
    uint8_t *file_bytes = read_file(path, &flen);
    if (file_bytes != NULL) {
      if (flen > 0 && bsz == (int64_t)flen) {
        uint8_t *buf = malloc(flen);
        if (buf != NULL) {
          whole = h->blob_read(h->ctx, blob.hash, 0, buf, flen) == 0 && memcmp(buf, file_bytes, flen) == 0;
          free(buf);
        }
      }
      if (flen >= 10) {
        uint8_t buf[10];
        win = h->blob_read(h->ctx, blob.hash, (int64_t)flen - 10, buf, 10) == 0 &&
              memcmp(buf, file_bytes + flen - 10, 10) == 0;
      }
    }
    {
      uint8_t buf[10];
      int i;
      memset(buf, 0xAA, 10);
      past = h->blob_read(h->ctx, blob.hash, (int64_t)blob.size, buf, 10) == 0;
      for (i = 0; i < 10; i++)
        if (buf[i] != 0xAA) past = 0;
      memset(buf, 0xAA, 10);
      neg = h->blob_read(h->ctx, blob.hash, -1, buf, 10) == 0;
      for (i = 0; i < 10; i++)
        if (buf[i] != 0xAA) neg = 0;
    }
    {
      uint8_t buf[10];
      const char *unknown = "0000000000000000000000000000000000000000000000000000000000000000";
      unk = h->blob_size(h->ctx, unknown) == -1 && h->blob_read(h->ctx, unknown, 0, buf, 10) != 0;
    }
    printf("F 0 %lld %s %s %lld %d %d %d %d %d\n", (long long)blob.size, blob.hash, name, (long long)bsz, whole,
           win, past, neg, unk);
    free(file_bytes);
  }
  wb_cli_free(cli);
  return 0;
}

static int op_caps(int argc, char **argv) {
  wb_cli *cli = wb_cli_new(NULL, NULL);
  int i;
  if (cli == NULL) {
    puts("N 1");
    return 1;
  }
  for (i = 2; i < argc; i++) {
    wb_Blob blob;
    const char *name = NULL;
    printf("C %d\n", wb_cli_file(cli, argv[i], &blob, &name));
  }
  wb_cli_free(cli);
  return 0;
}

static int op_store_read(const char *store, const char *program) {
  wb_cli *cli = wb_cli_new(store, NULL);
  const wb_host *h;
  wb_text json;
  int r;
  if (cli == NULL) {
    puts("N 1");
    return 1;
  }
  h = wb_cli_host(cli);
  json.utf8 = NULL;
  json.len = 0;
  r = h->store_read(h->ctx, program, &json);
  if (r != 0) {
    printf("SR 1\n");
    wb_cli_free(cli);
    return 0;
  }
  printf("SR 0 %zu%s", json.len, json.len == 0 ? "" : " ");
  {
    size_t i;
    for (i = 0; i < json.len; i++) printf("%02x", (unsigned char)json.utf8[i]);
  }
  putchar('\n');
  wb_cli_free(cli);
  return 0;
}

static int op_store_write(const char *store, const char *program, const char *textfile) {
  wb_cli *cli = wb_cli_new(store, NULL);
  const wb_host *h;
  uint8_t *text = NULL;
  size_t len = 0;
  int r;
  if (cli == NULL) {
    puts("N 1");
    return 1;
  }
  if (strcmp(textfile, "-") != 0) {
    text = read_file(textfile, &len);
    if (text == NULL) {
      puts("SW 1");
      wb_cli_free(cli);
      return 0;
    }
  }
  h = wb_cli_host(cli);
  r = h->store_write(h->ctx, program, (const char *)text, len);
  printf("SW %d\n", r);
  free(text);
  wb_cli_free(cli);
  return 0;
}

static int op_save_list(const char *out, const char *bytesfile, int argc, char **argv) {
  wb_cli *cli = wb_cli_new(NULL, out);
  const wb_host *h;
  uint8_t *bytes = NULL;
  size_t len = 0;
  int i;
  if (cli == NULL) {
    puts("N 1");
    return 1;
  }
  if (strcmp(bytesfile, "-") != 0) {
    bytes = read_file(bytesfile, &len);
    if (bytes == NULL) {
      puts("SA 1");
      wb_cli_free(cli);
      return 0;
    }
  }
  h = wb_cli_host(cli);
  for (i = 4; i < argc; i++) {
    char why[512];
    wb_outcome o;
    why[0] = 0;
    o = h->save(h->ctx, argv[i], "text/csv", bytes, len, why, sizeof why);
    printf("SA %d", (int)o);
    if (o == WB_FAILED && why[0]) printf(" %s", why);
    putchar('\n');
  }
  free(bytes);
  wb_cli_free(cli);
  return 0;
}

/* One wb_cli_time per line of the file; the last line may lack its newline. */
static int op_batch(const char *file, int is_date) {
  FILE *f = fopen(file, "r");
  if (f == NULL) return 1;
  for (;;) {
    char line[4096];
    int got = fgets(line, sizeof line, f) != NULL;
    wb_WallTime t;
    size_t n;
    int r;
    if (!got) break;
    n = strlen(line);
    if (n > 0 && line[n - 1] == '\n') line[--n] = 0;
    t.epochMs = 0;
    t.offsetMinutes = 0;
    r = is_date ? wb_cli_date(line, &t) : wb_cli_time(line, &t);
    if (r != 0) {
      printf("%c 1\n", is_date ? 'D' : 'T');
      continue;
    }
    printf("%c 0 %lld %d\n", is_date ? 'D' : 'T', (long long)t.epochMs, (int)t.offsetMinutes);
  }
  fclose(f);
  return 0;
}

static int op_now(void) {
  wb_WallTime t = wb_cli_now();
  printf("NOW %lld %d\n", (long long)t.epochMs, (int)t.offsetMinutes);
  return 0;
}

/* Two reads of one store through one host: the first name, then another. The store belongs to the
 * Program that claimed it, so the second answer is the refusal. */
static int op_store_two(const char *store, const char *name1, const char *name2) {
  wb_cli *cli = wb_cli_new(store, NULL);
  const wb_host *h;
  wb_text json;
  int r;
  if (cli == NULL) {
    puts("N 1");
    return 1;
  }
  h = wb_cli_host(cli);
  json.utf8 = NULL;
  json.len = 0;
  r = h->store_read(h->ctx, name1, &json);
  if (r != 0) {
    puts("SR 1");
  } else {
    printf("SR 0 %zu%s", json.len, json.len == 0 ? "" : " ");
    {
      size_t i;
      for (i = 0; i < json.len; i++) printf("%02x", (unsigned char)json.utf8[i]);
    }
    putchar('\n');
  }
  json.utf8 = NULL;
  json.len = 0;
  r = h->store_read(h->ctx, name2, &json);
  printf("SR %d\n", r);
  wb_cli_free(cli);
  return 0;
}

static int op_time(const char *text) {
  wb_WallTime t;
  t.epochMs = 0;
  t.offsetMinutes = 0;
  if (wb_cli_time(text, &t) != 0) {
    puts("T 1");
    return 0;
  }
  printf("T 0 %lld %d\n", (long long)t.epochMs, (int)t.offsetMinutes);
  return 0;
}

static int op_date(const char *text) {
  wb_WallTime t;
  t.epochMs = 0;
  t.offsetMinutes = 0;
  if (wb_cli_date(text, &t) != 0) {
    puts("D 1");
    return 0;
  }
  printf("D 0 %lld %d\n", (long long)t.epochMs, (int)t.offsetMinutes);
  return 0;
}

static int op_slots(const char *store, const char *out) {
  wb_cli *cli;
  const wb_host *h;
  cli = wb_cli_new(strcmp(store, "-") == 0 ? NULL : store, strcmp(out, "-") == 0 ? NULL : out);
  if (cli == NULL) {
    puts("N 1");
    return 1;
  }
  h = wb_cli_host(cli);
  printf("SL %d %d %d %d %d\n", h->blob_size != NULL, h->blob_read != NULL, h->store_read != NULL,
         h->store_write != NULL, h->save != NULL);
  wb_cli_free(cli);
  return 0;
}

static int op_nulls(void) {
  wb_cli *cli = wb_cli_new(NULL, NULL);
  wb_Blob blob;
  const char *name = NULL;
  wb_WallTime t;
  int a = wb_cli_file(NULL, "x", &blob, &name) != 0;
  int b = cli != NULL && wb_cli_file(cli, NULL, &blob, &name) != 0;
  int c = cli != NULL && wb_cli_file(cli, "x", NULL, &name) != 0 && wb_cli_file(cli, "x", &blob, NULL) != 0;
  int d = wb_cli_host(NULL) == NULL;
  int e = wb_cli_time(NULL, &t) != 0 && wb_cli_date(NULL, &t) != 0;
  wb_cli_free(NULL);
  printf("N %d %d %d %d %d\n", a, b, c, d, e);
  return 0;
}

int main(int argc, char **argv) {
  if (argc < 2) {
    fprintf(stderr, "usage: drive <op> ...\n");
    return 2;
  }
  if (!strcmp(argv[1], "file") && argc == 3) return op_file(argv[2]);
  if (!strcmp(argv[1], "caps") && argc > 2) return op_caps(argc, argv);
  if (!strcmp(argv[1], "store-read") && argc == 4) return op_store_read(argv[2], argv[3]);
  if (!strcmp(argv[1], "store-two") && argc == 5) return op_store_two(argv[2], argv[3], argv[4]);
  if (!strcmp(argv[1], "store-write") && argc == 5) return op_store_write(argv[2], argv[3], argv[4]);
  if (!strcmp(argv[1], "saveList") && argc > 4) return op_save_list(argv[2], argv[3], argc, argv);
  if (!strcmp(argv[1], "times") && argc == 3) return op_batch(argv[2], 0);
  if (!strcmp(argv[1], "dates") && argc == 3) return op_batch(argv[2], 1);
  if (!strcmp(argv[1], "now")) return op_now();
  if (!strcmp(argv[1], "time") && argc == 3) return op_time(argv[2]);
  if (!strcmp(argv[1], "date") && argc == 3) return op_date(argv[2]);
  if (!strcmp(argv[1], "slots") && argc == 4) return op_slots(argv[2], argv[3]);
  if (!strcmp(argv[1], "nulls")) return op_nulls();
  fprintf(stderr, "bad operation\n");
  return 2;
}"#;

/// The driver, built once per process with the machine's first compiler.
fn driver() -> &'static Path {
    static BIN: OnceLock<PathBuf> = OnceLock::new();
    BIN.get_or_init(|| {
        let Some((_, exe)) = compilers().into_iter().next() else {
            panic!("no C compiler");
        };
        build(&exe, &["-O1"], "drive")
    })
}

/// The driver built with the sanitizers, for the SW4 criterion's run.
fn driver_sanitized() -> &'static Path {
    static BIN: OnceLock<PathBuf> = OnceLock::new();
    BIN.get_or_init(|| {
        let Some((_, exe)) = compilers().into_iter().next() else {
            panic!("no C compiler");
        };
        build(&exe, &["-O1", "-g", "-fsanitize=address,undefined"], "drive-sanitized")
    })
}

fn build(exe: &str, flags: &[&str], name: &str) -> PathBuf {
    let dir = scratch("platform");
    let src = dir.join("drive.c");
    std::fs::write(&src, DRIVER_C).unwrap();
    let bin = dir.join(name);
    compile(exe, &[&src, &platform_cli_c(), &hash_c(), &json_c()], &bin, flags).unwrap_or_else(|e| panic!("{e}"));
    bin
}

/// Runs the driver, answering its stdout's lines.
fn drive(bin: &Path, args: &[&str]) -> Vec<String> {
    let out = Command::new(bin).args(args).output().expect("the driver runs");
    assert!(
        out.status.success(),
        "the driver failed: {:?}\n{}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(str::to_string)
        .collect()
}

/// Runs the driver, answering its stdout's lines and its stderr's text.
fn drive_all(bin: &Path, args: &[&str]) -> (Vec<String>, String) {
    let out = Command::new(bin).args(args).output().expect("the driver runs");
    assert!(
        out.status.success(),
        "the driver failed: {:?}\n{}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    (
        String::from_utf8(out.stdout)
            .unwrap()
            .lines()
            .map(str::to_string)
            .collect(),
        String::from_utf8_lossy(&out.stderr).to_string(),
    )
}

/// Sets a file's or a folder's mode.
fn set_mode(p: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(mode)).unwrap();
}

/// Whether a 0-mode file is unreadable: false when the process is root, which reads any file.
fn permissions_usable(dir: &Path) -> bool {
    let f = dir.join("perm-probe");
    std::fs::write(&f, b"x").unwrap();
    set_mode(&f, 0);
    let r = std::fs::File::open(&f).is_err();
    std::fs::remove_file(&f).unwrap();
    r
}
/// (htk) A store written by the platform is read by the Rust side with the same value, and the
/// reverse, for a Program with a map and an optional: the kinds fixture's generated state's `counts`
/// map and `maybe` optional as the store's object, in `wb run --store`'s exact form (canonical JSON
/// and a newline, as wb-cli's `keep` writes it), read back by the strict reader `wb run --store`
/// reads with (`wb_base::parse`).
#[test]
fn a_store_written_by_the_platform_reads_the_same_on_the_rust_side_and_back() {
    if compilers().is_empty() {
        eprintln!("skipping: no C compiler");
        return;
    }
    let drv = driver();
    let fix = Fixture::kinds();
    let (mut sess, _ir) = fix.open();
    let ty = fix.state_ty();
    // A generated state with content in the map and a value in the optional; the seeds are fixed.
    let mut store_text = None;
    for seed in 0..200u32 {
        let v = Gen::new(fix.ck, seed).value(ty, 0);
        assert!(sess.set_state(&v), "seed {seed}: the state is written");
        let s = sess.state().expect("the state reads back");
        let text = canonical(&val_to_json(fix.ck, ty, &s).expect("the state has JSON"));
        let parsed = wb_base::parse(&text).expect("the state's text parses");
        let counts = parsed.get("counts").expect("the state has a counts field");
        let maybe = parsed.get("maybe").expect("the state has a maybe field");
        if counts.as_array().is_some_and(|a| !a.is_empty()) && maybe != &Value::Null {
            let store = Value::object([("counts", counts.clone()), ("maybe", maybe.clone())]);
            store_text = Some(format!("{}\n", canonical(&store)));
            break;
        }
    }
    let store_text =
        store_text.expect("a generated state with a non-empty map and a present optional within 200 seeds");
    let dir = scratch("htk");
    let store = dir.join("store.json");
    let text_file = dir.join("text.json");
    std::fs::write(&text_file, &store_text).unwrap();
    // The platform writes it: the file is the text, byte for byte, and the Rust side reads the value.
    let lines = drive(
        drv,
        &[
            "store-write",
            store.to_str().unwrap(),
            "kinds",
            text_file.to_str().unwrap(),
        ],
    );
    assert_eq!(lines, vec!["SW 0".to_string()]);
    assert_eq!(
        std::fs::read(&store).unwrap(),
        store_text.as_bytes(),
        "the platform wrote the text as it is"
    );
    let want = wb_base::parse(&store_text).expect("the store is a JSON object");
    assert_eq!(
        wb_base::parse(&std::fs::read_to_string(&store).unwrap()).ok(),
        Some(want),
        "the Rust side reads the same value"
    );
    // The reverse: the text wb run writes reads back through the platform byte for byte.
    let lines = drive(drv, &["store-read", store.to_str().unwrap(), "kinds"]);
    assert_eq!(lines.len(), 1);
    let p: Vec<&str> = lines[0].split(' ').collect();
    assert_eq!(&p[..2], &["SR", "0"], "the store reads");
    let len: usize = p[2].parse().unwrap();
    assert_eq!(p[3].len(), len * 2);
    let bytes: Vec<u8> = (0..len)
        .map(|i| u8::from_str_radix(&p[3][2 * i..2 * i + 2], 16).unwrap())
        .collect();
    assert_eq!(
        bytes,
        store_text.as_bytes(),
        "the platform read the text back byte for byte"
    );
    // The store belongs to the Program that claimed it: within one host, another name is refused
    // and the file stays as it is (a wb_cli serves one Program; wb run's store is one file, one page).
    let lines = drive(drv, &["store-two", store.to_str().unwrap(), "kinds", "other"]);
    assert_eq!(lines.len(), 2, "one answer per read");
    assert!(
        lines[0].starts_with("SR 0 "),
        "the first Program reads the store: {}",
        lines[0]
    );
    assert_eq!(lines[1], "SR 1", "another Program's name is refused");
    assert_eq!(std::fs::read(&store).unwrap(), store_text.as_bytes());
}

/// (XGH) Three saves of one name get the three file names `wb run --out` gives: the first replaces a
/// file from before the run, the later ones land numbered (`report-2.csv`, `report-3.csv`), skipping
/// only the numbers this run has used, so a file of an earlier run beside a numbered name is
/// replaced too. The folder is made when it is not there.
#[test]
fn three_saves_of_one_name_get_wb_runs_three_names() {
    if compilers().is_empty() {
        eprintln!("skipping: no C compiler");
        return;
    }
    let drv = driver();
    let dir = scratch("xgh");
    let out = dir.join("out");
    // A folder of an earlier run: its files are from before the run and are replaced by the saves.
    std::fs::create_dir_all(&out).unwrap();
    std::fs::write(out.join("report.csv"), "from before the run").unwrap();
    std::fs::write(out.join("report-2.csv"), "from before the run").unwrap();
    let bytes = dir.join("bytes.bin");
    std::fs::write(&bytes, b"the run's save").unwrap();
    let lines = drive(
        drv,
        &[
            "saveList",
            out.to_str().unwrap(),
            bytes.to_str().unwrap(),
            "report.csv",
            "report.csv",
            "report.csv",
        ],
    );
    assert_eq!(lines.len(), 3);
    for l in &lines {
        assert!(l.starts_with("SA 0"), "the save landed: {l}");
    }
    assert_eq!(std::fs::read(out.join("report.csv")).unwrap(), b"the run's save");
    assert_eq!(
        std::fs::read(out.join("report-2.csv")).unwrap(),
        b"the run's save",
        "a number the run has not used"
    );
    assert_eq!(std::fs::read(out.join("report-3.csv")).unwrap(), b"the run's save");
    // The folder is made when it is not there.
    let out2 = dir.join("made-up");
    assert!(!out2.exists());
    let lines = drive(
        drv,
        &[
            "saveList",
            out2.to_str().unwrap(),
            bytes.to_str().unwrap(),
            "report.csv",
        ],
    );
    assert!(lines[0].starts_with("SA 0"));
    assert!(out2.join("report.csv").exists());
    // Names are compared without case: REPORT.CSV after report.csv is the second save of the name.
    let out3 = dir.join("case");
    let lines = drive(
        drv,
        &[
            "saveList",
            out3.to_str().unwrap(),
            bytes.to_str().unwrap(),
            "report.csv",
            "REPORT.CSV",
        ],
    );
    assert!(lines.iter().all(|l| l.starts_with("SA 0")));
    assert!(out3.join("report.csv").exists());
    assert!(
        out3.join("REPORT-2.CSV").exists(),
        "the numbered name keeps the name's own case"
    );
}

/// (XGH) A crash between the write and the rename leaves the store unchanged: a write whose temp
/// file cannot be made (the folder read-only) and a write whose rename fails (the store's path a
/// folder of its own) both answer failure and leave what was stored as it is, with no temp behind.
#[test]
fn a_crash_between_write_and_rename_leaves_the_store_unchanged() {
    if compilers().is_empty() {
        eprintln!("skipping: no C compiler");
        return;
    }
    let drv = driver();
    let dir = scratch("crash");
    let store = dir.join("store.json");
    let text_file = dir.join("text.json");
    std::fs::write(&text_file, "{\"n\":1}\n").unwrap();
    let lines = drive(
        drv,
        &["store-write", store.to_str().unwrap(), "p", text_file.to_str().unwrap()],
    );
    assert_eq!(lines, vec!["SW 0".to_string()]);
    let before = std::fs::read(&store).unwrap();
    // The folder read-only: the temp file cannot be made; the store is as it was.
    if permissions_usable(&dir) {
        set_mode(&dir, 0o555);
        let lines = drive(
            drv,
            &["store-write", store.to_str().unwrap(), "p", text_file.to_str().unwrap()],
        );
        assert_eq!(lines, vec!["SW 1".to_string()]);
        assert_eq!(std::fs::read(&store).unwrap(), before);
        assert!(!dir.join("store.json.part").exists());
        set_mode(&dir, 0o755);
    } else {
        eprintln!("skipping the read-only folder: root ignores the mode");
    }
    // The rename fails: the store's path is a folder of its own. The temp write succeeds, the rename
    // cannot, the folder is untouched, and no temp is left behind.
    std::fs::remove_file(&store).unwrap();
    std::fs::create_dir(&store).unwrap();
    std::fs::write(store.join("sentinel"), "keep me").unwrap();
    let lines = drive(
        drv,
        &["store-write", store.to_str().unwrap(), "p", text_file.to_str().unwrap()],
    );
    assert_eq!(lines, vec!["SW 1".to_string()]);
    assert_eq!(std::fs::read(store.join("sentinel")).unwrap(), b"keep me");
    assert!(!dir.join("store.json.part").exists(), "no temp left behind");
    // A store that is a folder cannot be read either.
    let lines = drive(drv, &["store-read", store.to_str().unwrap(), "p"]);
    assert_eq!(lines, vec!["SR 1".to_string()]);
}

/// A 5 MB CSV through the blob path: the bytes held by their sha256, the name without its folder,
/// and the reads of `[host.blob-read]` — all of it, a window at the end, none past the end or for a
/// negative byte, and an unknown hash refused.
#[test]
fn a_5mb_csv_goes_through_the_blob_path() {
    if compilers().is_empty() {
        eprintln!("skipping: no C compiler");
        return;
    }
    let drv = driver();
    let dir = scratch("blob5");
    let mut bytes = Vec::new();
    let pat = b"index,name,value\n";
    while bytes.len() < 5_000_000 {
        bytes.extend_from_slice(pat);
        bytes.extend_from_slice(format!("{},item,{}\n", bytes.len() % 997, bytes.len() % 100003).as_bytes());
    }
    bytes.truncate(5_000_000);
    let csv = dir.join("sample.csv");
    std::fs::write(&csv, &bytes).unwrap();
    let lines = drive(drv, &["file", csv.to_str().unwrap()]);
    assert_eq!(lines.len(), 1);
    let p: Vec<&str> = lines[0].split(' ').collect();
    assert_eq!(p[0], "F");
    assert_eq!(p[1], "0", "the file is read");
    assert_eq!(p[2], "5000000");
    assert_eq!(p[3], sha256_hex(&bytes), "held by their sha256");
    assert_eq!(p[4], "sample.csv", "the name without its folder");
    assert_eq!(p[5], "5000000", "blob_size");
    assert_eq!(
        &p[6..],
        &["1", "1", "1", "1", "1"],
        "whole, window, past, negative, unknown"
    );
    // A path with folders: the name is the file's own.
    let nested = dir.join("a").join("b");
    std::fs::create_dir_all(&nested).unwrap();
    let deep = nested.join("deep.csv");
    std::fs::write(&deep, b"a,b\n1,2\n").unwrap();
    let lines = drive(drv, &["file", deep.to_str().unwrap()]);
    let p: Vec<&str> = lines[0].split(' ').collect();
    assert_eq!(p[1], "0");
    assert_eq!(p[4], "deep.csv");
}
/// Every error path answers a status: a file that cannot be read, a stream with no end (a file that
/// grows while read costs the cap plus one byte and is judged without being held), a folder, and a
/// save's name that breaks `[host.save]`'s rule.
#[test]
fn every_error_path_answers_a_status() {
    if compilers().is_empty() {
        eprintln!("skipping: no C compiler");
        return;
    }
    let drv = driver();
    let dir = scratch("errors");
    // A file that cannot be read.
    if permissions_usable(&dir) {
        let secret = dir.join("secret.csv");
        std::fs::write(&secret, b"a,b\n").unwrap();
        set_mode(&secret, 0);
        let lines = drive(drv, &["file", secret.to_str().unwrap()]);
        assert_eq!(lines, vec!["F 1".to_string()]);
        set_mode(&secret, 0o644);
        std::fs::remove_file(&secret).unwrap();
    } else {
        eprintln!("skipping the unreadable file: root reads any file");
    }
    // A folder.
    let lines = drive(drv, &["file", dir.to_str().unwrap()]);
    assert_eq!(lines, vec!["F 1".to_string()]);
    // A stream with no end, like a file that grows while read: judged at the cap, held nowhere,
    // with the refusal wb run's own pick answers for it: the platform reads the stream to the cap
    // plus one byte (as wb run's read_capped does) and refuses with N028 naming the size and the
    // cap, in wb run's own words.
    if Path::new("/dev/zero").exists() {
        let (lines, err) = drive_all(drv, &["file", "/dev/zero"]);
        assert_eq!(lines, vec!["F 1".to_string()]);
        let why = refusal(MAX_BLOB_BYTES + 1, BlobCaps::DEFAULT).unwrap();
        assert_eq!(
            err,
            format!("N028 {why}\n"),
            "the stream is refused with wb run's own words"
        );
    } else {
        eprintln!("skipping the stream: no /dev/zero");
    }
    // A file over the blob cap, refused whole with the size and the cap named.
    let big = dir.join("big.bin");
    let f = std::fs::File::create(&big).unwrap();
    f.set_len(128 * 1024 * 1024 + 1).unwrap();
    drop(f);
    let (lines, err) = drive_all(drv, &["file", big.to_str().unwrap()]);
    assert_eq!(lines, vec!["F 1".to_string()]);
    assert!(err.contains("N028"), "the refusal is N028: {err}");
    assert!(err.contains("134217729"), "the size is named: {err}");
    assert!(err.contains("134217728"), "the cap is named: {err}");
    std::fs::remove_file(&big).unwrap();
    // A save's name that breaks `[host.save]`'s rule: refused whole, with a reason.
    let bytes = dir.join("bytes.bin");
    std::fs::write(&bytes, b"x").unwrap();
    let out = dir.join("out");
    let lines = drive(
        drv,
        &[
            "saveList",
            out.to_str().unwrap(),
            bytes.to_str().unwrap(),
            "a/b.csv",
            "a\\b.csv",
            "noext",
            ".csv",
            "report.",
        ],
    );
    assert_eq!(lines.len(), 5);
    for l in &lines {
        assert!(l.starts_with("SA 4 "), "the name is refused with a reason: {l}");
    }
}

/// The caps of `[host.blob-cap]` at their edges: one blob at 128 MiB is held, two together at the
/// record's 256 MiB are held, and one MiB past is refused whole with the total and the cap named.
#[test]
fn the_blob_caps_hold_at_their_edges() {
    if compilers().is_empty() {
        eprintln!("skipping: no C compiler");
        return;
    }
    let drv = driver();
    let dir = scratch("caps");
    let mk = |name: &str, len: u64, first: u8| {
        let p = dir.join(name);
        {
            use std::io::Write;
            let mut f = std::fs::File::create(&p).unwrap();
            f.write_all(&[first]).unwrap(); // distinct content: the same zeros would dedupe to one blob
            f.set_len(len).unwrap(); // sparse: the size without the bytes
        }
        p
    };
    let cap = 128 * 1024 * 1024;
    let a = mk("a.bin", cap, 1);
    let b = mk("b.bin", cap, 2);
    let c = mk("c.bin", 1024 * 1024, 3);
    let (lines, err) = drive_all(
        drv,
        &["caps", a.to_str().unwrap(), b.to_str().unwrap(), c.to_str().unwrap()],
    );
    assert_eq!(lines.len(), 3);
    assert_eq!(
        &lines[..2],
        &["C 0".to_string(), "C 0".to_string()],
        "at the caps: held"
    );
    assert_eq!(lines[2], "C 1", "past the record's cap: refused whole");
    assert!(err.contains("N028"), "{err}");
    assert!(err.contains("269484032"), "the total is named: {err}");
    assert!(err.contains("268435456"), "the cap is named: {err}");
}

/// The store file's refusals: an empty file, a JSON array, a number, trailing junk, broken JSON,
/// invalid UTF-8 — each answers the refusal and leaves the file as it is. A missing file is an
/// empty store; a store with no folder to write in cannot be written.
#[test]
fn the_store_refuses_what_is_not_a_json_object() {
    if compilers().is_empty() {
        eprintln!("skipping: no C compiler");
        return;
    }
    let drv = driver();
    let dir = scratch("store-bad");
    let cases = [
        ("empty", ""),
        ("array", "[1, 2]"),
        ("number", "42"),
        ("junk", "{\"n\": 1} trailing"),
        ("broken", "{\"n\": }"),
    ];
    for (name, text) in cases {
        let store = dir.join(format!("store-{name}.json"));
        std::fs::write(&store, text).unwrap();
        let lines = drive(drv, &["store-read", store.to_str().unwrap(), "p"]);
        assert_eq!(lines, vec!["SR 1".to_string()], "the {name} store is refused");
        assert_eq!(
            std::fs::read(&store).unwrap(),
            text.as_bytes(),
            "the {name} store is left as it is"
        );
    }
    // Invalid UTF-8 in a string.
    let store = dir.join("store-utf8.json");
    std::fs::write(&store, b"{\"n\": \"\xff\"}").unwrap();
    let lines = drive(drv, &["store-read", store.to_str().unwrap(), "p"]);
    assert_eq!(lines, vec!["SR 1".to_string()]);
    // A missing file is an empty store.
    let lines = drive(drv, &["store-read", dir.join("missing.json").to_str().unwrap(), "p"]);
    assert_eq!(lines, vec!["SR 0 0".to_string()]);
    // A store with no folder to write in cannot be written.
    let lines = drive(
        drv,
        &["store-write", dir.join("no-folder.json").to_str().unwrap(), "p", "-"],
    );
    assert_eq!(lines, vec!["SW 1".to_string()]);
}
/// [host.persist-size]'s cap at its edge: a document of exactly 65,536 bytes is written whole and
/// reads back byte for byte (a document one byte past the cap is refused -- the review's probe
/// holds that; the run gates the cap before asking, and the platform's own check is the defense in
/// depth that keeps it).
#[test]
fn a_store_document_at_exactly_the_cap_is_written() {
    if compilers().is_empty() {
        eprintln!("skipping: no C compiler");
        return;
    }
    let drv = driver();
    let dir = scratch("cap-edge");
    let store = dir.join("store.json");
    let text_file = dir.join("text.json");
    // The object's shell is 7 bytes; the text inside carries the rest to exactly 65,536.
    let mut text = String::from("{\"a\":\"");
    while text.len() < 65_536 - 2 {
        text.push('x');
    }
    text.push_str("\"}");
    assert_eq!(text.len(), 65_536, "the document is exactly the cap");
    std::fs::write(&text_file, text.as_bytes()).unwrap();
    let lines = drive(
        drv,
        &["store-write", store.to_str().unwrap(), "p", text_file.to_str().unwrap()],
    );
    assert_eq!(lines, vec!["SW 0".to_string()], "the document at the cap is written");
    assert_eq!(
        std::fs::read(&store).unwrap(),
        text.as_bytes(),
        "the store holds it byte for byte"
    );
    let lines = drive(drv, &["store-read", store.to_str().unwrap(), "p"]);
    assert!(lines[0].starts_with("SR 0 65536"), "it reads back whole: {}", lines[0]);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The saves' folder a symlink to a folder: the platform writes through it as it does through any
/// folder, and the files land in the real folder (the folder is made when it is not there, and a
/// symlink to a folder is a folder that is there).
#[test]
fn a_symlink_to_the_saves_folder_is_written_through() {
    if compilers().is_empty() {
        eprintln!("skipping: no C compiler");
        return;
    }
    let drv = driver();
    let dir = scratch("symlink-out");
    let real = dir.join("real");
    std::fs::create_dir(&real).unwrap();
    let out = dir.join("out-link");
    std::os::unix::fs::symlink(real.as_os_str(), &out).unwrap();
    let bytes = dir.join("bytes.bin");
    std::fs::write(&bytes, b"the run's save").unwrap();
    let lines = drive(
        drv,
        &["saveList", out.to_str().unwrap(), bytes.to_str().unwrap(), "report.csv"],
    );
    assert!(
        lines[0].starts_with("SA 0"),
        "the save lands through the symlink: {lines:?}"
    );
    assert_eq!(std::fs::read(real.join("report.csv")).unwrap(), b"the run's save");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The clock's readers: `wb_cli_time` reads `wb run --now`'s form exactly as `wb run` reads it
/// (`wb_host::parse_instant`), over the anchors, the hostile inputs the brief names and 2,000
/// random texts; the dates read as noon in zone UTC, so a Program that counts days reads the date.
#[test]
fn the_time_and_date_readers_match_wb_runs_form() {
    if compilers().is_empty() {
        eprintln!("skipping: no C compiler");
        return;
    }
    let drv = driver();
    let dir = scratch("time");
    let mut cases: Vec<String> = vec![
        "2026-01-01T12:00:00Z".into(),
        "2026-12-12T09:00:00-05:00".into(),
        "2024-02-29T00:00:00Z".into(),
        "2026-12-12T00:00:00+14:00".into(),
        "1970-01-01T00:00:00Z".into(),
        "1969-12-31T23:59:59Z".into(),
        "2026-01-01T12:00:00+05:30".into(),
        "2026-12-12T23:59:59-12:00".into(),
        "0000-01-01T00:00:00Z".into(),
        // Hostile: an offset of 99:99, a year of 99999, an empty string.
        "2026-01-01T12:00:00+99:99".into(),
        "2026-01-01T12:00:00-99:99".into(),
        "99999-01-01T12:00:00Z".into(),
        "".into(),
        "2026-13-01T00:00:00Z".into(),
        "2026-02-30T00:00:00Z".into(),
        "2026-01-00T00:00:00Z".into(),
        "2026-01-01T24:00:00Z".into(),
        "2026-01-01T12:60:00Z".into(),
        "2026-01-01T12:00:60Z".into(),
        "2026-01-01T12:00:00z".into(),
        "2026-01-01T12:00:00+05:60".into(),
        "2026-01-01T12:00:00+24:00".into(),
        "2026-01-01T12:00:00+5:00".into(),
        "2026-01-01T12:00:0Z".into(),
        "2026-01-01T12:00:00 Z".into(),
        "2026-01-01T12:00:00ZZ".into(),
        "2026-01-01T12:00:00Z junk".into(),
    ];
    // The random texts: the parser's domain, its extremes.
    let sweep = Sweep::new();
    let mut rng = sweep.rng(7);
    let alphabet = "0123456789T:-+Z.zXx ";
    for _ in 0..2000 {
        let len = (rng.next_u32() % 30) as usize;
        let mut s = String::new();
        for _ in 0..len {
            let i = (rng.next_u32() % alphabet.len() as u32) as usize;
            s.push(alphabet.chars().nth(i).unwrap());
        }
        cases.push(s);
    }
    // The anchors the Rust reader must agree with; one is wb run's own default clock.
    let anchors = [
        ("2026-01-01T12:00:00Z", 1767268800000i64, 0i32),
        ("2026-12-12T09:00:00-05:00", 1797084000000, -300),
        ("2024-02-29T00:00:00Z", 1709164800000, 0),
        ("2026-12-12T00:00:00+14:00", 1796983200000, 840),
        ("1970-01-01T00:00:00Z", 0, 0),
        ("1969-12-31T23:59:59Z", -1000, 0),
        ("2026-01-01T12:00:00+05:30", 1767249000000, 330),
        ("2026-12-12T23:59:59-12:00", 1797163199000, -720),
        ("0000-01-01T00:00:00Z", -62167219200000, 0),
    ];
    for (text, epoch, off) in anchors {
        let got = parse_instant(text).unwrap_or_else(|e| panic!("{text}: {e}"));
        assert_eq!((got.epoch_ms, got.offset_minutes), (epoch, off), "the anchor {text}");
    }
    assert_eq!(DEFAULT_NOW_EPOCH_MS, 1767268800000);
    // Both readers over every case.
    let file = dir.join("cases.txt");
    let body: String = cases.iter().map(|c| format!("{c}\n")).collect();
    std::fs::write(&file, body).unwrap();
    let lines = drive(drv, &["times", file.to_str().unwrap()]);
    assert_eq!(lines.len(), cases.len(), "one answer per case");
    for (case, line) in cases.iter().zip(&lines) {
        let p: Vec<&str> = line.split(' ').collect();
        match parse_instant(case) {
            Ok(w) => {
                assert_eq!(&p[..2], &["T", "0"], "`{case}` reads");
                assert_eq!(p[2].parse::<i64>().unwrap(), w.epoch_ms, "`{case}`'s instant");
                assert_eq!(p[3].parse::<i32>().unwrap(), w.offset_minutes, "`{case}`'s zone");
            }
            Err(_) => assert_eq!(p[1], "1", "`{case}` is refused"),
        }
    }
    // The dates: noon in zone UTC, the calendar day a Program reads.
    let date_cases = [
        "2026-12-12",
        "2024-02-29",
        "1970-01-01",
        "2000-02-29",
        "0000-01-01",
        "9999-12-31",
        "2026-02-30",
        "2026-13-01",
        "2026-01-00",
        "2026-1-12",
        "26-12-12",
        "2026-12-12x",
        "2026-12-12T00:00",
        "",
    ];
    let want_days = [
        ("2026-12-12", 1797076800000i64),
        ("2024-02-29", 1709208000000),
        ("1970-01-01", 43200000),
        ("2000-02-29", 951825600000),
        ("0000-01-01", -62167176000000),
        ("9999-12-31", 253402257600000),
    ];
    let dfile = dir.join("dates.txt");
    std::fs::write(&dfile, date_cases.iter().map(|c| format!("{c}\n")).collect::<String>()).unwrap();
    let lines = drive(drv, &["dates", dfile.to_str().unwrap()]);
    assert_eq!(lines.len(), date_cases.len());
    for (case, line) in date_cases.iter().zip(&lines) {
        let p: Vec<&str> = line.split(' ').collect();
        if let Some((_, epoch)) = want_days.iter().find(|(d, _)| *d == *case) {
            assert_eq!(&p[..2], &["D", "0"], "{case} is a real date");
            assert_eq!(p[2].parse::<i64>().unwrap(), *epoch, "{case}'s noon");
            assert_eq!(p[3], "0", "{case}'s zone is UTC");
        } else {
            assert_eq!(p[1], "1", "{case} is not a date");
        }
    }
    // The day a Program that counts days reads (wb.h's own example): 2026-12-12 is day 20799.
    assert_eq!(1797076800000i64 / 86400000, 20799);
}

/// The clock: the system's wall clock now, within a few seconds of the Rust side's, and a zone
/// offset a real place holds.
#[test]
fn the_clock_reads_the_system_clock() {
    if compilers().is_empty() {
        eprintln!("skipping: no C compiler");
        return;
    }
    let drv = driver();
    let lines = drive(drv, &["now"]);
    assert_eq!(lines.len(), 1);
    let p: Vec<&str> = lines[0].split(' ').collect();
    assert_eq!(p[0], "NOW");
    let epoch: i64 = p[1].parse().unwrap();
    let off: i32 = p[2].parse().unwrap();
    let rust_now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as i64;
    assert!(
        (epoch - rust_now).abs() < 5000,
        "the clock is the system's: {epoch} vs {rust_now}"
    );
    assert!((-15 * 60..=15 * 60).contains(&off), "a zone's offset: {off}");
}

/// The host table offers what the wb_cli was given: the blobs always, the store and the saves only
/// when they were named; a NULL cli is a NULL table, and the NULL arguments answer a refusal.
#[test]
fn the_host_table_offers_what_it_was_given() {
    if compilers().is_empty() {
        eprintln!("skipping: no C compiler");
        return;
    }
    let drv = driver();
    let dir = scratch("slots");
    let lines = drive(drv, &["slots", "-", "-"]);
    assert_eq!(lines, vec!["SL 1 1 0 0 0".to_string()], "no store, no saves");
    let lines = drive(
        drv,
        &["slots", dir.join("store.json").to_str().unwrap(), dir.to_str().unwrap()],
    );
    assert_eq!(lines, vec!["SL 1 1 1 1 1".to_string()]);
    let lines = drive(drv, &["nulls"]);
    assert_eq!(lines, vec!["N 1 1 1 1 1".to_string()]);
}
/// (SW4) The platform compiles warning-free under -std=c11 -Wall -Wextra -Werror (its POSIX
/// feature macro, _POSIX_C_SOURCE 200809L, is stated at the top of the file) at every
/// optimization, holds no writable global, and its operations run under the sanitizers.
#[test]
fn the_platform_compiles_warning_free_and_runs_under_the_sanitizers() {
    let found = compilers();
    if found.is_empty() {
        eprintln!("skipping: no C compiler");
        return;
    }
    for (name, exe) in &found {
        for flags in [&["-O0"][..], &["-O2"], &["-O1", "-pedantic"]] {
            let dir = scratch("platform-flags");
            let mut f = flags.to_vec();
            f.push("-c");
            compile(exe, &[&platform_cli_c()], &dir.join("platform_cli.o"), &f)
                .unwrap_or_else(|e| panic!("{name} {flags:?}: {e}"));
        }
        // No file-scope mutable object: a writable section would hold one.
        let dir = scratch("platform-asm");
        let asm = dir.join("platform.s");
        compile(exe, &[&platform_cli_c()], &asm, &["-O1", "-S"]).unwrap_or_else(|e| panic!("{name}: {e}"));
        let text = std::fs::read_to_string(&asm).unwrap();
        for line in text.lines() {
            let l = line.trim();
            assert!(
                !(l.starts_with(".data") || l.starts_with(".bss") || l.starts_with(".comm") || l.contains("__DATA")),
                "{name}: a writable global in platform_cli.c: {l}"
            );
        }
    }
    // The operations under the sanitizers: the store's round trip, the saves, the blob path, the
    // clock's readers and the refusals — each answers without a sanitizer complaint.
    let drv = driver_sanitized();
    let dir = scratch("platform-sanitized");
    let run = |args: &[&str]| -> Vec<String> {
        let out = Command::new(drv)
            .args(args)
            .env("ASAN_OPTIONS", "halt_on_error=1:abort_on_error=1")
            .env("UBSAN_OPTIONS", "halt_on_error=1:print_stacktrace=1")
            .output()
            .expect("the driver runs");
        let err = String::from_utf8_lossy(&out.stderr).to_string();
        assert!(
            out.status.success(),
            "the driver failed under the sanitizers: {:?}\n{err}",
            out.status
        );
        assert!(
            !err.contains("AddressSanitizer") && !err.contains("runtime error"),
            "{err}"
        );
        String::from_utf8(out.stdout)
            .unwrap()
            .lines()
            .map(str::to_string)
            .collect()
    };
    // The store's round trip.
    let text_file = dir.join("text.json");
    std::fs::write(&text_file, "{\"counts\":[[\"a\",1]],\"maybe\":2}\n").unwrap();
    let store = dir.join("store.json");
    assert_eq!(
        run(&["store-write", store.to_str().unwrap(), "p", text_file.to_str().unwrap()]),
        vec!["SW 0"]
    );
    let lines = run(&["store-read", store.to_str().unwrap(), "p"]);
    assert!(lines[0].starts_with("SR 0 "), "{}", lines[0]);
    // The saves' naming.
    let bytes = dir.join("bytes.bin");
    std::fs::write(&bytes, b"a,b\n1,2\n").unwrap();
    let out = dir.join("out");
    let lines = run(&[
        "saveList",
        out.to_str().unwrap(),
        bytes.to_str().unwrap(),
        "r.csv",
        "r.csv",
        "r.csv",
    ]);
    assert!(lines.iter().all(|l| l.starts_with("SA 0")), "{lines:?}");
    assert!(out.join("r-3.csv").exists());
    // The blob path.
    let mut big = Vec::new();
    while big.len() < 1_000_000 {
        big.extend_from_slice(b"0123456789abcdef");
    }
    big.truncate(1_000_000);
    let csv = dir.join("sample.csv");
    std::fs::write(&csv, &big).unwrap();
    let lines = run(&["file", csv.to_str().unwrap()]);
    assert_eq!(lines[0].split(' ').nth(1), Some("0"), "{}", lines[0]);
    // The clock's readers.
    assert_eq!(run(&["time", "2026-01-01T12:00:00Z"])[0], "T 0 1767268800000 0");
    assert_eq!(run(&["date", "2026-12-12"])[0], "D 0 1797076800000 0");
    let lines = run(&["now"]);
    assert!(lines[0].starts_with("NOW "), "{}", lines[0]);
    // The refusals.
    let empty = dir.join("empty.json");
    std::fs::write(&empty, "").unwrap();
    assert_eq!(run(&["store-read", empty.to_str().unwrap(), "p"]), vec!["SR 1"]);
    assert_eq!(
        run(&["store-read", dir.join("missing.json").to_str().unwrap(), "p"]),
        vec!["SR 0 0"]
    );
    let lines = run(&[
        "saveList",
        out.to_str().unwrap(),
        bytes.to_str().unwrap(),
        "bad/name.csv",
    ]);
    assert!(lines[0].starts_with("SA 4 "), "{lines:?}");
    let lines = run(&["nulls"]);
    assert_eq!(lines, vec!["N 1 1 1 1 1".to_string()]);
}
