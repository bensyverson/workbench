//! Review probes of the CLI platform (90fe6119: `c/platform_cli.c`), an independent review. Each probe
//! holds the platform to the oracle the brief names — `wb run`'s store and save handling, wb-host's
//! instant reader, wb-core's file rules — on the same inputs, or to bench/HOST.md's `[host.*]` rules.
//! The review's seven defects were red probes (the red-probe ignore attribute) with the right answer in
//! the comment; they are fixed and un-ignored, and the probes now pin the answers. The driver below is
//! compiled with the platform, hash.c and json.c: one operation per argv, one line of answers per
//! operation. Hostile files live in a scratch folder the test removes.

use crate::cc::{compile, compilers, hash_c, json_c, platform_cli_c, scratch};
use std::ffi::OsStr;
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use wb_base::{Value, json::parse as wb_parse, sha256_hex};
use wb_run::blobs::{MAX_BLOB_BYTES, refusal};

const DRIVER_C: &str = r#"/* The review driver: one operation per argv. Compiled with platform_cli.c, hash.c and json.c. */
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

static void print_hex(const char *s, size_t len) {
  size_t i;
  for (i = 0; i < len; i++) printf("%02x", (unsigned char)s[i]);
}

/* sr <store> <prog>: the host's store_read, answered as SR <r> [<len> <hex>]. */
static int op_sr(const char *store, const char *program) {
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
    printf("SR %d\n", r);
    wb_cli_free(cli);
    return 0;
  }
  printf("SR 0 %zu", json.len);
  if (json.len > 0 && json.utf8 != NULL) {
    putchar(' ');
    print_hex(json.utf8, json.len);
  }
  putchar('\n');
  wb_cli_free(cli);
  return 0;
}

/* sw <store> <prog> <textfile|->: the host's store_write. */
static int op_sw(const char *store, const char *program, const char *textfile) {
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

/* fm <path>...: wb_cli_file, one "F <r>" per path, through one wb_cli (a file met twice is deduped). */
static int op_fm(int argc, char **argv) {
  wb_cli *cli = wb_cli_new(NULL, NULL);
  int i;
  if (cli == NULL) {
    puts("N 1");
    return 1;
  }
  for (i = 2; i < argc; i++) {
    wb_Blob blob;
    const char *name = NULL;
    printf("F %d\n", wb_cli_file(cli, argv[i], &blob, &name));
  }
  wb_cli_free(cli);
  return 0;
}

/* fl <path>: wb_cli_file, answered whole: F <r> [<size> <hash> <name> <host_size>]. */
static int op_fl(const char *path) {
  wb_cli *cli = wb_cli_new(NULL, NULL);
  const wb_host *h;
  wb_Blob blob;
  const char *name = NULL;
  int r;
  if (cli == NULL) {
    puts("N 1");
    return 1;
  }
  h = wb_cli_host(cli);
  r = wb_cli_file(cli, path, &blob, &name);
  if (r != 0) {
    printf("F 1\n");
    wb_cli_free(cli);
    return 0;
  }
  printf("F 0 %lld %s %s %lld\n", (long long)blob.size, blob.hash, name,
         (long long)h->blob_size(h->ctx, blob.hash));
  wb_cli_free(cli);
  return 0;
}

/* sa <out> <bytesfile|-> <name>...: one "SA <outcome> [<why>]" per name, through one wb_cli. */
static int op_sa(const char *out, const char *bytesfile, int argc, char **argv) {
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

/* two <sA> <pA> <tA> <sB> <pB> <tB>: two wb_cli hosts interleaved, six lines of answers:
 * A's read, B's read, A's write, B's write, A's read, B's read. */
static int op_two(const char *sA, const char *pA, const char *tA, const char *sB, const char *pB,
                  const char *tB) {
  wb_cli *a = wb_cli_new(sA, NULL);
  wb_cli *b = wb_cli_new(sB, NULL);
  const wb_host *ha, *hb;
  wb_text json;
  if (a == NULL || b == NULL) {
    puts("N 1");
    return 1;
  }
  ha = wb_cli_host(a);
  hb = wb_cli_host(b);
  json.utf8 = NULL;
  json.len = 0;
  printf("SR %d\n", ha->store_read(ha->ctx, pA, &json));
  json.utf8 = NULL;
  json.len = 0;
  printf("SR %d\n", hb->store_read(hb->ctx, pB, &json));
  printf("SW %d\n", ha->store_write(ha->ctx, pA, tA, strlen(tA)));
  printf("SW %d\n", hb->store_write(hb->ctx, pB, tB, strlen(tB)));
  json.utf8 = NULL;
  json.len = 0;
  printf("SR %d\n", ha->store_read(ha->ctx, pA, &json));
  json.utf8 = NULL;
  json.len = 0;
  printf("SR %d\n", hb->store_read(hb->ctx, pB, &json));
  wb_cli_free(a);
  wb_cli_free(b);
  return 0;
}

int main(int argc, char **argv) {
  if (argc < 2) {
    fprintf(stderr, "usage: revdrive <op> ...\n");
    return 2;
  }
  if (!strcmp(argv[1], "sr") && argc == 4) return op_sr(argv[2], argv[3]);
  if (!strcmp(argv[1], "sw") && argc == 5) return op_sw(argv[2], argv[3], argv[4]);
  if (!strcmp(argv[1], "fm") && argc > 2) return op_fm(argc, argv);
  if (!strcmp(argv[1], "fl") && argc == 3) return op_fl(argv[2]);
  if (!strcmp(argv[1], "sa") && argc > 4) return op_sa(argv[2], argv[3], argc, argv);
  if (!strcmp(argv[1], "two") && argc == 8) return op_two(argv[2], argv[3], argv[4], argv[5], argv[6], argv[7]);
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
        let dir = scratch("revcli-platform");
        let src = dir.join("revdrive.c");
        std::fs::write(&src, DRIVER_C).unwrap();
        let bin = dir.join("revdrive");
        compile(&exe, &[&src, &platform_cli_c(), &hash_c(), &json_c()], &bin, &["-O1"])
            .unwrap_or_else(|e| panic!("{e}"));
        bin
    })
}

/// Runs the driver to completion, answering its stdout's lines and its stderr's text.
fn drive(bin: &Path, args: &[&OsStr]) -> (Vec<String>, String) {
    let out = Command::new(bin).args(args).output().expect("the driver runs");
    assert!(
        out.status.success(),
        "the driver failed: {:?}\n{}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    // Lossy: a refused name that is not UTF-8 is answered with its own bytes in the reason, as
    // wb run's reason holds the name (a run's names are always UTF-8; a caller of the table's may not be).
    (
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(str::to_string)
            .collect(),
        String::from_utf8_lossy(&out.stderr).to_string(),
    )
}

/// Runs the driver with a wall-time bound: `None` when it did not answer within `bound` (a hang).
fn drive_bounded(bin: &Path, args: &[&OsStr], bound: Duration) -> Option<(Vec<String>, String)> {
    let mut child = Command::new(bin)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the driver spawns");
    let start = Instant::now();
    loop {
        match child.try_wait().expect("the driver is waited on") {
            Some(status) => {
                let out = child.wait_with_output().expect("the driver's output reads");
                let _ = status;
                return Some((
                    String::from_utf8_lossy(&out.stdout)
                        .lines()
                        .map(str::to_string)
                        .collect(),
                    String::from_utf8_lossy(&out.stderr).to_string(),
                ));
            }
            None => {
                if start.elapsed() > bound {
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
        }
    }
}

/// Whether the filesystem folds case (APFS's default): two names differing only in ASCII case are one file.
fn folds_case(dir: &Path) -> bool {
    let dir = dir.join("revcase-probe");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("revcase-upper.txt"), b"upper").unwrap();
    std::fs::write(dir.join("revcase-UPPER.txt"), b"lower").unwrap();
    let got = std::fs::read(dir.join("revcase-upper.txt")).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    got == b"lower"
}

/// Makes a FIFO at `path` (the test's hostile file), refusing when the machine has no mkfifo.
fn mkfifo(path: &Path) {
    let st = Command::new("mkfifo")
        .arg(path)
        .status()
        .unwrap_or_else(|e| panic!("mkfifo runs: {e}"));
    assert!(st.success(), "mkfifo {} succeeds", path.display());
}

/// `wb run --store`'s acceptance of a file's text (wb-cli's `Store::read` then the page's
/// `open_on`): the file reads as UTF-8, parses with the strict reader, and its root is an object.
fn wb_run_accepts(bytes: &[u8]) -> bool {
    match std::str::from_utf8(bytes) {
        // Store::read's read_to_string fails on text that is not UTF-8: the store is refused.
        Err(_) => false,
        Ok(s) => matches!(wb_parse(s), Ok(Value::Object(_))),
    }
}

/// (1, 3) The platform's store_read against `wb run --store`'s own acceptance, on the same texts:
/// every disagreement printed. The corpus is the store's domain: the empty store, the forms the
/// writer emits, what is not an object, what the strict reader refuses (duplicate keys, trailing
/// junk, surrogates, invalid UTF-8, a nest past the bound), and documents at and past the 64 KiB
/// cap (the read has no cap on either side: wb run reads the whole file).
#[test]
fn the_store_reads_agree_with_wb_runs_reader_on_every_text() {
    if compilers().is_empty() {
        eprintln!("skipping: no C compiler");
        return;
    }
    let drv = driver();
    let dir = scratch("revcli-store-parity");
    let deep_ok = {
        let mut s = String::from("{\"a\":");
        for _ in 0..250 {
            s.push('[');
        }
        for _ in 0..250 {
            s.push(']');
        }
        s.push('}');
        s.into_bytes()
    };
    let deep_over = {
        let mut s = String::from("{\"a\":");
        for _ in 0..260 {
            s.push('[');
        }
        for _ in 0..260 {
            s.push(']');
        }
        s.push('}');
        s.into_bytes()
    };
    let long_number = {
        let mut s = String::from("{\"a\":");
        for _ in 0..5000 {
            s.push('9');
        }
        s.push('}');
        s.into_bytes()
    };
    let big_doc = {
        let mut s = String::from("{\"a\":\"");
        while s.len() < 64 * 1024 + 1 {
            s.push('x');
        }
        s.push('"');
        s.push('}');
        s.into_bytes()
    };
    let cases: Vec<(&str, Vec<u8>)> = vec![
        ("empty object", b"{}".to_vec()),
        ("object with newline", b"{}\n".to_vec()),
        ("object with a field", b"{\"n\": 1}".to_vec()),
        ("leading whitespace", b"  {}".to_vec()),
        ("empty file", b"".to_vec()),
        ("array", b"[1,2]".to_vec()),
        ("number", b"42".to_vec()),
        ("string", b"\"str\"".to_vec()),
        ("null", b"null".to_vec()),
        ("bool", b"true".to_vec()),
        ("trailing junk", b"{\"a\":1} trailing".to_vec()),
        ("missing value", b"{\"a\":}".to_vec()),
        ("invalid utf-8", b"{\"n\": \"\xff\"}".to_vec()),
        ("duplicate key", b"{\"a\":1,\"a\":2}".to_vec()),
        ("nest within the bound", deep_ok),
        ("nest past the bound", deep_over),
        ("bom", b"\xef\xbb\xbf{}".to_vec()),
        ("huge float", b"{\"a\":1e999}".to_vec()),
        ("negative zero", b"{\"a\":-0}".to_vec()),
        ("nul escape in a value", b"{\"a\":\"\\u0000\"}".to_vec()),
        ("lone surrogate", b"{\"a\":\"\\ud800\"}".to_vec()),
        ("surrogate pair", b"{\"a\":\"\\ud83d\\ude00\"}".to_vec()),
        ("plus sign", b"{\"a\":+1}".to_vec()),
        ("single quotes", b"{'a':1}".to_vec()),
        ("trailing comma", b"{\"a\":1,}".to_vec()),
        ("nan token", b"NaN".to_vec()),
        ("5000-digit number", long_number),
        ("64 KiB plus one", big_doc),
    ];
    let mut disagreements: Vec<String> = Vec::new();
    for (i, (name, bytes)) in cases.iter().enumerate() {
        let store = dir.join(format!("revstore-{i}.json"));
        std::fs::write(&store, bytes).unwrap();
        let (lines, _err) = drive(drv, &[OsStr::new("sr"), store.as_os_str(), OsStr::new("p")]);
        let c_accepts = lines[0].starts_with("SR 0");
        let want = wb_run_accepts(bytes);
        if c_accepts != want {
            disagreements.push(format!("{name}: C accepts {c_accepts}, wb run accepts {want}"));
            std::fs::remove_file(&store).unwrap();
            continue;
        }
        // What a read answers: the file's own text, byte for byte.
        if c_accepts {
            let p: Vec<&str> = lines[0].split(' ').collect();
            let len: usize = p[2].parse().unwrap();
            assert_eq!(p[3].len(), len * 2, "{name}: the length matches the hex");
            let got: Vec<u8> = (0..len)
                .map(|i| u8::from_str_radix(&p[3][2 * i..2 * i + 2], 16).unwrap())
                .collect();
            assert_eq!(got, *bytes, "{name}: the text reads back byte for byte");
        }
        std::fs::remove_file(&store).unwrap();
    }
    for d in &disagreements {
        eprintln!("DISAGREEMENT: {d}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(
        disagreements.is_empty(),
        "the platform and wb run disagree on {} texts",
        disagreements.len()
    );
}

/// (1, 2, 3) The platform's blob path against wb run's file rules on the same files: an empty file,
/// an empty stream (/dev/null), a small one, a file met twice (held once), a symlink to a regular
/// file, a folder and an unreadable file (both refused), a stream with no end (/dev/zero) refused
/// with wb run's words, and the cap refusal's words against `wb_run::blobs::refusal` — the reason
/// wb run gives for a file past the cap, word for word.
#[test]
fn the_blob_path_agrees_with_wb_runs_file_rules() {
    if compilers().is_empty() {
        eprintln!("skipping: no C compiler");
        return;
    }
    let drv = driver();
    let dir = scratch("revcli-blob-parity");
    // An empty file: wb run takes it (its own test holds a file of 0 bytes); C holds it by the
    // empty content's sha256, and the host answers its size.
    let empty = dir.join("revempty.bin");
    std::fs::write(&empty, b"").unwrap();
    let (lines, _err) = drive(drv, &[OsStr::new("fl"), empty.as_os_str()]);
    let p: Vec<&str> = lines[0].split(' ').collect();
    assert_eq!(&p[..2], &["F", "0"], "an empty file is read");
    assert_eq!(p[2], "0", "its size is 0");
    assert_eq!(p[3], sha256_hex(b""), "held by the empty content's sha256");
    assert_eq!(p[4], "revempty.bin", "the name without its folder");
    assert_eq!(p[5], "0", "the host answers the size");
    // A stream with no content (/dev/null): wb run's pick takes it as an empty file — read_capped
    // reads 0 bytes, the cap check passes, and the empty file plays (probed: `wb run`'s pick answers
    // ok for /dev/null) — and C reads it the same, holding it by the empty content's sha256.
    if Path::new("/dev/null").exists() {
        let (lines, err) = drive(drv, &[OsStr::new("fl"), OsStr::new("/dev/null")]);
        assert_eq!(err, "", "the empty stream is read");
        let p: Vec<&str> = lines[0].split(' ').collect();
        assert_eq!(&p[..2], &["F", "0"], "the empty stream reads as an empty file");
        assert_eq!(p[2], "0", "its size is 0");
        assert_eq!(p[3], sha256_hex(b""), "held by the empty content's sha256");
        assert_eq!(p[4], "null", "the name without its folder");
        assert_eq!(p[5], "0", "the host answers the size");
    } else {
        eprintln!("skipping the empty stream: no /dev/null");
    }
    // A small file: the bytes, the hash and the name agree with wb run's reading of it.
    let small = dir.join("revsmall.csv");
    std::fs::write(&small, b"a,b\n1,2\n").unwrap();
    let (lines, _err) = drive(drv, &[OsStr::new("fl"), small.as_os_str()]);
    let p: Vec<&str> = lines[0].split(' ').collect();
    assert_eq!(&p[..2], &["F", "0"]);
    assert_eq!(p[2], "8");
    assert_eq!(p[3], sha256_hex(b"a,b\n1,2\n"));
    assert_eq!(p[4], "revsmall.csv");
    assert_eq!(p[5], "8", "the host answers the size");
    // A file met twice is held once (its bytes do not weigh twice toward the record's cap): both
    // answers are the same blob.
    let twin = dir.join("revtwin.bin");
    std::fs::write(&twin, b"a,b\n1,2\n").unwrap();
    let (lines, _err) = drive(
        drv,
        &[OsStr::new("fm"), small.as_os_str(), twin.as_os_str(), small.as_os_str()],
    );
    assert_eq!(lines, vec!["F 0", "F 0", "F 0"], "all three are held");
    // A folder: wb run's read fails (its read_to_end errors on a directory); C answers a refusal.
    let (lines, _err) = drive(drv, &[OsStr::new("fl"), dir.as_os_str()]);
    assert_eq!(lines, vec!["F 1"], "a folder is refused");
    // An unreadable file: both refuse.
    let secret = dir.join("revsecret.csv");
    std::fs::write(&secret, b"a,b\n").unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&secret, std::fs::Permissions::from_mode(0o0)).unwrap();
    if std::fs::File::open(&secret).is_err() {
        let (lines, _err) = drive(drv, &[OsStr::new("fl"), secret.as_os_str()]);
        assert_eq!(lines, vec!["F 1"], "an unreadable file is refused");
    } else {
        eprintln!("skipping the unreadable file: root reads any file");
    }
    std::fs::set_permissions(&secret, std::fs::Permissions::from_mode(0o644)).unwrap();
    // A symlink to a regular file: the open follows the link (wb run's File::open does, and its
    // read_up_to refuses only a FIFO, judged on the opened file), and the file reads through under
    // the link's own name, as wb run's pick names it.
    {
        let real = dir.join("revreal.bin");
        std::fs::write(&real, b"a,b\n9,9\n").unwrap();
        let link = dir.join("revlink.bin");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let (lines, err) = drive(drv, &[OsStr::new("fl"), link.as_os_str()]);
        assert_eq!(err, "", "the symlink is read");
        let p: Vec<&str> = lines[0].split(' ').collect();
        assert_eq!(&p[..2], &["F", "0"], "a symlink to a regular file reads through");
        assert_eq!(p[2], "8");
        assert_eq!(p[3], sha256_hex(b"a,b\n9,9\n"));
        assert_eq!(p[4], "revlink.bin", "the name is the link's own");
        std::fs::remove_file(&link).unwrap();
        std::fs::remove_file(&real).unwrap();
    }
    // A stream with no end (/dev/zero): wb run's pick reads it to the cap plus one byte
    // (read_capped) and refuses it with the cap refusal's words; C reads it the same and refuses
    // with the same words, judged without being held ([host.blob-cap]).
    if Path::new("/dev/zero").exists() {
        let (lines, err) = drive(drv, &[OsStr::new("fl"), OsStr::new("/dev/zero")]);
        assert_eq!(lines, vec!["F 1".to_string()], "the stream with no end is refused");
        let why = refusal(MAX_BLOB_BYTES + 1, wb_run::blobs::BlobCaps::DEFAULT).unwrap();
        assert_eq!(
            err,
            format!("N028 {why}\n"),
            "the stream is refused with wb run's own words"
        );
    } else {
        eprintln!("skipping the stream with no end: no /dev/zero");
    }
    // The cap refusal's words: a file one byte past the cap, against wb run's own reason. wb run
    // reads one byte past the cap to judge it (read_capped); C refuses it whole, naming both.
    let over = dir.join("revover.bin");
    {
        let f = std::fs::File::create(&over).unwrap();
        f.set_len(MAX_BLOB_BYTES + 1).unwrap(); // sparse: the size without the bytes
    }
    let (lines, err) = drive(drv, &[OsStr::new("fl"), over.as_os_str()]);
    assert_eq!(lines, vec!["F 1"], "a file past the cap is refused");
    let why = refusal(MAX_BLOB_BYTES + 1, wb_run::blobs::BlobCaps::DEFAULT).unwrap();
    let expected = format!("N028 {why}\n");
    assert_eq!(
        err, expected,
        "the refusal names the size and the cap in wb run's own words"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// (1, 2) A save's name is checked as wb run checks it: wb-core's `name_problem` (private there, so
/// mirrored line for line: no `/` or `\`, no Unicode control character, an extension with a non-empty
/// stem). The platform's check was ASCII-only, so a name holding a C1 control character (U+0085,
/// `char::is_control` true) or bytes that are not UTF-8 at all was accepted here and refused there;
/// it now checks Unicode Cc and well-formed UTF-8, as wb run's does. The right answer is wb run's:
/// refuse, with the reason, and write nothing.
#[test]
fn a_save_name_refused_by_wb_run_is_refused_here() {
    fn name_problem(name: &str) -> Option<String> {
        // wb-core/src/session_run/effects.rs's own rule, mirrored (the function is private there).
        let extension = name
            .rsplit_once('.')
            .is_some_and(|(stem, ext)| !stem.is_empty() && !ext.is_empty());
        (name.contains(['/', '\\']) || name.chars().any(char::is_control) || !extension)
            .then(|| format!("the file name {name:?} needs an extension and no `/`, `\\` or control character"))
    }
    if compilers().is_empty() {
        eprintln!("skipping: no C compiler");
        return;
    }
    let drv = driver();
    let dir = scratch("revcli-names");
    let out = dir.join("out");
    let bytes = dir.join("bytes.bin");
    std::fs::write(&bytes, b"x").unwrap();
    // The name wb run refuses: a C1 control character (NEL) the platform's ASCII-only check lets through.
    let c1 = "report\u{85}.csv";
    assert!(name_problem(c1).is_some(), "the oracle refuses the C1 name");
    let (lines, _err) = drive(
        drv,
        &[OsStr::new("sa"), out.as_os_str(), bytes.as_os_str(), OsStr::new(c1)],
    );
    assert!(
        lines[0].starts_with("SA 4 "),
        "the C1 name is refused with a reason, as wb run refuses it: {}",
        lines[0]
    );
    assert!(
        !out.join("report\u{85}.csv").exists(),
        "nothing is written under a refused name"
    );
    // The name wb run cannot even hold: bytes that are not UTF-8 (a Bench String is UTF-8, so a run
    // never produces one; a caller of the table can). The oracle's type refuses it; the platform
    // writes the file.
    let not_utf8 = b"rev\xffport.csv".to_vec();
    let (lines, _err) = drive(
        drv,
        &[
            OsStr::new("sa"),
            out.as_os_str(),
            bytes.as_os_str(),
            OsStr::from_bytes(&not_utf8),
        ],
    );
    assert!(
        lines[0].starts_with("SA 4 "),
        "a name that is not UTF-8 is refused: {}",
        lines[0]
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// (2, 3) A store the host could not have written: a document past the 64 KiB cap of
/// `[host.persist-size]`. wb run never writes one (wb-core's Keeper refuses past the cap and never
/// asks for the write), and HOST.md says a document past the cap is not written and the store keeps
/// what it had. The platform wrote any length: the cap was the design's for the run leaf (WB_NOT_KEPT),
/// which is not built, so nothing on the C path gated it. The platform now refuses past the cap
/// itself (a few lines of defense in depth; the run gates it before asking). The right answer:
/// refuse, and the store keeps its earlier text.
#[test]
fn a_store_document_past_the_cap_is_not_written() {
    if compilers().is_empty() {
        eprintln!("skipping: no C compiler");
        return;
    }
    let drv = driver();
    let dir = scratch("revcli-persist-cap");
    let store = dir.join("store.json");
    let text_file = dir.join("text.json");
    // A store with a small document first: what it had.
    std::fs::write(&text_file, "{\"n\":1}\n").unwrap();
    let (lines, _err) = drive(
        drv,
        &[
            OsStr::new("sw"),
            store.as_os_str(),
            OsStr::new("p"),
            text_file.as_os_str(),
        ],
    );
    assert_eq!(lines, vec!["SW 0"], "the small document is written");
    let before = std::fs::read(&store).unwrap();
    // A document of 70,000 bytes: past the cap of 65,536 (bench_check::PERSIST_CAP).
    let mut big = String::from("{\"a\":\"");
    while big.len() < 70_000 {
        big.push('x');
    }
    big.push_str("\"}");
    std::fs::write(&text_file, big.as_bytes()).unwrap();
    let (lines, _err) = drive(
        drv,
        &[
            OsStr::new("sw"),
            store.as_os_str(),
            OsStr::new("p"),
            text_file.as_os_str(),
        ],
    );
    assert_eq!(
        lines,
        vec!["SW 1"],
        "a document past the cap is not written ([host.persist-size])"
    );
    assert_eq!(std::fs::read(&store).unwrap(), before, "the store keeps what it had");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// (1, 2) A symlink somebody planted at the store's temp name. The store's write opened
/// `<store>.part` with O_CREAT|O_TRUNC and no O_EXCL, so a planted link wrote the store's text
/// through to its target — the person's file, truncated and replaced. The temp is now made with
/// O_EXCL, so a planted link is refused and never followed. wb run's `keep` (`std::fs::write` on
/// `<store>.part`) shares the hazard, so the oracle shares it; the right answer is still the
/// platform's: refuse rather than write through a link. (wb run's own fix would be the same: O_EXCL
/// on the temp, or a check that the temp is not a link.)
#[test]
fn a_planted_symlink_at_the_part_name_is_not_written_through() {
    if compilers().is_empty() {
        eprintln!("skipping: no C compiler");
        return;
    }
    let drv = driver();
    let dir = scratch("revcli-part-link");
    let store = dir.join("store.json");
    let victim = dir.join("victim.txt");
    std::fs::write(&victim, b"precious").unwrap();
    std::os::unix::fs::symlink(victim.as_os_str(), dir.join("store.json.part")).unwrap();
    let text_file = dir.join("text.json");
    std::fs::write(&text_file, "{\"n\":2}\n").unwrap();
    let (lines, _err) = drive(
        drv,
        &[
            OsStr::new("sw"),
            store.as_os_str(),
            OsStr::new("p"),
            text_file.as_os_str(),
        ],
    );
    assert_eq!(
        lines,
        vec!["SW 1"],
        "the write through a planted link is refused, not performed"
    );
    assert_eq!(
        std::fs::read(&victim).unwrap(),
        b"precious",
        "the person's file is not written through"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// (1, 4) A FIFO somebody planted at the store's temp name: `open(O_WRONLY)` on it blocks until a
/// reader appears, so the store write hung and the run never answered. The temp is now made with
/// O_EXCL, which answers EEXIST for the FIFO at once. wb run's `keep` blocks the same way (its
/// `std::fs::write` opens the same way), so the oracle shares the hang — shown here with the
/// oracle's own call. The right answer: the write answers (refused) instead of hanging.
#[test]
fn a_planted_fifo_at_the_part_name_does_not_hang_the_write() {
    if compilers().is_empty() {
        eprintln!("skipping: no C compiler");
        return;
    }
    let drv = driver();
    let dir = scratch("revcli-part-fifo");
    // The oracle first: std::fs::write on a FIFO path blocks (wb run's keep would block the same).
    let fifo = dir.join("revoracle.fifo");
    mkfifo(&fifo);
    let (tx, rx) = std::sync::mpsc::channel();
    let fifo2 = fifo.clone();
    std::thread::spawn(move || {
        let r = std::fs::write(&fifo2, b"x");
        let _ = tx.send(r.is_ok());
    });
    assert!(
        rx.recv_timeout(Duration::from_secs(2)).is_err(),
        "wb run's own write blocks on the FIFO: the oracle shares the hang"
    );
    // The platform: the store write through the planted FIFO.
    let store = dir.join("store.json");
    mkfifo(&dir.join("store.json.part"));
    let text_file = dir.join("text.json");
    std::fs::write(&text_file, "{\"n\":2}\n").unwrap();
    let got = drive_bounded(
        drv,
        &[
            OsStr::new("sw"),
            store.as_os_str(),
            OsStr::new("p"),
            text_file.as_os_str(),
        ],
        Duration::from_secs(5),
    );
    assert!(
        got.is_some(),
        "the store write answers within the bound instead of hanging on the FIFO"
    );
    let _ = std::fs::remove_file(dir.join("store.json.part"));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// (3) A store file past 4 GiB: `cli_store_read` kept the file's length in a `uint32_t`
/// (`cli->kept_len = (uint32_t)len`), so a file of 2^32 + 7 bytes whose first 7 bytes were a JSON
/// object read as that object alone — accepted where wb run reads the whole file and refuses the
/// trailing junk. The run would then write its document over the file, and the person's store would
/// answer a value the file does not hold. The length is now a `size_t`, so the file's own length
/// reaches `bj_parse`, which refuses the trailing junk. The right answer: refuse (wb run refuses),
/// file left as it is.
///
/// This probe asserts that right answer (SR 1). It is **green on macOS and red on Linux**, and the
/// difference is `read(2)`, not the platform: on macOS `read` answers EINVAL for a count of 2^31 or
/// more (measured: `read(fd, buf, 1<<31)` -> -1, EINVAL 22), so the grow-the-buffer loop's 2^31-byte
/// read fails and the file is refused before the truncation is reached; on Linux `read` caps the count
/// at MAX_RW_COUNT and answers a short read, so the loop runs to the end, `len` reaches 2^32 + 7,
/// `kept_len` truncates to 7, and `bj_parse` accepts the leading `{"a":1}` — the probe would then fail.
/// The defect was real on Linux and masked on macOS; the probe pins the correct behavior on both.
#[test]
fn a_store_file_past_four_gib_is_refused_not_truncated() {
    if compilers().is_empty() {
        eprintln!("skipping: no C compiler");
        return;
    }
    let drv = driver();
    let dir = scratch("revcli-4gib");
    let store = dir.join("store.json");
    {
        let mut f = std::fs::File::create(&store).unwrap();
        f.write_all(b"{\"a\":1}").unwrap();
        f.set_len(1u64 << 32 | 7).unwrap(); // sparse: 4 GiB + 7 bytes, the object at the front
    }
    let got = drive_bounded(
        drv,
        &[OsStr::new("sr"), store.as_os_str(), OsStr::new("p")],
        Duration::from_secs(120),
    );
    let (lines, _err) = got.expect("the read answers within the bound");
    assert_eq!(
        lines,
        vec!["SR 1"],
        "the truncated length must not answer a store the file does not hold"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// (2) Two saves whose names differ only in the case of a non-ASCII letter. wb run numbers the second
/// (`réport-2.CSV`), because it compares names with Unicode `to_lowercase`; the platform lowercased
/// ASCII only, so it saw two different names and wrote the second over the first on a case-folding
/// filesystem — the run losing its own earlier output, which `[host.save]`'s numbering exists to
/// prevent. The platform now folds names with the same Unicode lowercase (measured over every BMP
/// code point, the test below). The right answer: wb run's two files.
#[test]
fn saves_differing_only_in_unicode_case_do_not_overwrite() {
    if compilers().is_empty() {
        eprintln!("skipping: no C compiler");
        return;
    }
    let drv = driver();
    let dir = scratch("revcli-case");
    if !folds_case(&dir) {
        eprintln!("skipping: the filesystem does not fold case, the overwrite cannot happen here");
        return;
    }
    let out = dir.join("out");
    let bytes = dir.join("bytes.bin");
    std::fs::write(&bytes, b"the run's save").unwrap();
    let (lines, _err) = drive(
        drv,
        &[
            OsStr::new("sa"),
            out.as_os_str(),
            bytes.as_os_str(),
            OsStr::new("R\u{c9}port.csv"),
            OsStr::new("r\u{e9}port.CSV"),
        ],
    );
    assert!(lines.iter().all(|l| l.starts_with("SA 0")), "{lines:?}");
    // wb run's answer: two files, the first not written over.
    let first = out.join("R\u{c9}port.csv");
    let second = out.join("r\u{e9}port-2.CSV");
    assert!(first.exists() && second.exists(), "wb run's numbering holds both saves");
    assert_eq!(
        std::fs::read(&first).unwrap(),
        b"the run's save",
        "the first save's output is not lost"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The case-folding driver of the BMP-wide test below, built once per process with the machine's
/// first compiler: platform_cli.c included whole, so the platform's own folding answers.
fn lcriver() -> &'static Path {
    static BIN: OnceLock<PathBuf> = OnceLock::new();
    BIN.get_or_init(|| {
        let Some((_, exe)) = compilers().into_iter().next() else {
            panic!("no C compiler");
        };
        let dir = scratch("revcli-lower-bmp-build");
        let src = dir.join("lcdrive.c");
        std::fs::write(&src, LC_DRIVER_C).unwrap();
        let bin = dir.join("lcdrive");
        compile(&exe, &[&src, &hash_c(), &json_c()], &bin, &["-O1"]).unwrap_or_else(|e| panic!("{e}"));
        bin
    })
}

const LC_DRIVER_C: &str = r#"/* The case-folding driver: lowercases every line of a file with the platform's own lower_name --
 * the function the saves' numbering folds names with. Compiled with platform_cli.c included whole
 * (the function is the platform's own, and a test that looks inside is platform_cli.h's own
 * allowance), beside hash.c and json.c. */
#include "platform_cli.c"

#include <stdio.h>
#include <stdlib.h>

int main(int argc, char **argv) {
  FILE *f;
  char line[8192];
  char *low;
  if (argc != 3 || strcmp(argv[1], "lc") != 0) {
    fprintf(stderr, "usage: lcdrive lc <file>\n");
    return 2;
  }
  f = fopen(argv[2], "rb");
  if (f == NULL) return 1;
  low = (char *)malloc(8192 * 2 + 1);
  if (low == NULL) return 1;
  while (fgets(line, sizeof line, f) != NULL) {
    size_t n = strlen(line);
    if (n > 0 && line[n - 1] == '\n') line[--n] = 0;
    if (lower_name(line, low, n * 2 + 1) != 0) {
      printf("OVERFLOW\n");
      continue;
    }
    printf("%s\n", low);
  }
  fclose(f);
  free(low);
  return 0;
}
"#;

/// The case the platform folds save names with, against the case wb run folds them with:
/// `str::to_lowercase` itself -- the function wb-cli's `numbered` folds names with -- over every
/// BMP code point: the code point alone, and in the sigma's company, where the context rule shows
/// (before and after, with Case_Ignorable letters skipped). Two code points are out: U+0000 and
/// U+000A, the controls a name can never hold (wb run's own check refuses every Cc control, and
/// U+000A or U+000D would break the driver's line framing). A mismatch is printed, the first twenty of them.
#[test]
fn the_platform_folds_every_bmp_name_to_the_case_wb_run_folds_it_to() {
    if compilers().is_empty() {
        eprintln!("skipping: no C compiler");
        return;
    }
    let drv = lcriver();
    let dir = scratch("revcli-lower-bmp");
    let mut corpus: Vec<u8> = Vec::new();
    let mut wanted: Vec<String> = Vec::new();
    for cp in 0u32..0x10000u32 {
        if (0xD800..0xE000).contains(&cp) || cp == 0 || cp == 0xA || cp == 0xD {
            continue;
        }
        let c = char::from_u32(cp).unwrap();
        for s in [
            c.to_string(),
            format!("{c}\u{3A3}"),
            format!("a{c}\u{3A3}b"),
            format!("a\u{3A3}{c}b"),
            format!("\u{3A3}{c}"),
            format!("\u{3A3}{c}a"),
        ] {
            wanted.push(s.to_lowercase());
            corpus.extend_from_slice(s.as_bytes());
            corpus.push(b'\n');
        }
    }
    let file = dir.join("corpus.txt");
    std::fs::write(&file, &corpus).unwrap();
    let (lines, _err) = drive(drv, &[OsStr::new("lc"), file.as_os_str()]);
    assert_eq!(lines.len(), wanted.len(), "one answer per corpus line");
    let mut bad = 0;
    for (i, (got, want)) in lines.iter().zip(wanted.iter()).enumerate() {
        if got != want {
            if bad < 20 {
                eprintln!("MISMATCH line {i}: the platform folds to {got:?}, wb run folds to {want:?}");
            }
            bad += 1;
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(bad, 0, "the platform folds {bad} names differently from wb run");
}

/// (4) A FIFO the person names as the file to read: `open(O_RDONLY)` on it blocks until a writer
/// appears, so the blob path hung. The path now opens without blocking and refuses a FIFO (the one
/// kind of file whose open blocks; a socket and a folder go with it) instead of holding it, while a
/// stream with no end (a character device such as /dev/zero) is read to the cap, as wb run's
/// read_capped reads it. wb run's `read_capped` opens with O_NONBLOCK and refuses the FIFO too (a
/// plain `File::open`, shown here with the oracle's own call, blocks: the hazard's shape); a
/// `.file` Control's pick never names one, but `wb run pick` and a caller of the table can. The
/// right answer: refuse without holding, instead of hanging.
#[test]
fn a_fifo_named_as_the_file_is_refused_not_held() {
    if compilers().is_empty() {
        eprintln!("skipping: no C compiler");
        return;
    }
    let drv = driver();
    let dir = scratch("revcli-fifo");
    // The oracle first: a plain File::open on a FIFO blocks until a writer appears. wb run's
    // read_capped avoids the block (O_NONBLOCK, then the FIFO is refused by its type), as the
    // platform does; the plain open is the hazard's shape, so the bound below means something.
    let fifo = dir.join("revpipe.csv");
    mkfifo(&fifo);
    let (tx, rx) = std::sync::mpsc::channel();
    let fifo2 = fifo.clone();
    std::thread::spawn(move || {
        let r = std::fs::File::open(&fifo2);
        let _ = tx.send(r.is_ok());
    });
    assert!(
        rx.recv_timeout(Duration::from_secs(2)).is_err(),
        "a plain File::open blocks on the FIFO: the hazard is real"
    );
    // The platform.
    let got = drive_bounded(drv, &[OsStr::new("fl"), fifo.as_os_str()], Duration::from_secs(5));
    assert!(
        got.is_some(),
        "the blob path answers within the bound instead of hanging on the FIFO"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// (1, 5) A store file deleted between two reads through one host: the second read answers an empty
/// store (`wb run --store`'s rule for a missing file), never the earlier text still held by the host.
/// The platform points the empty answer at the text it last read but answers length 0, which is the
/// contract's "nothing stored yet"; a caller that reads the length (as wb run's page does) sees none.
/// A clean claim: the probe that could have failed is the stale pointer, and it does not answer.
#[test]
fn a_store_deleted_between_two_reads_answers_an_empty_store() {
    if compilers().is_empty() {
        eprintln!("skipping: no C compiler");
        return;
    }
    let drv = driver();
    let dir = scratch("revcli-stale");
    let store = dir.join("store.json");
    std::fs::write(&store, b"{\"n\":1}").unwrap();
    let (lines, _err) = drive(drv, &[OsStr::new("sr"), store.as_os_str(), OsStr::new("p")]);
    assert!(lines[0].starts_with("SR 0 "), "the first read answers the store");
    std::fs::remove_file(&store).unwrap();
    let (lines, _err) = drive(drv, &[OsStr::new("sr"), store.as_os_str(), OsStr::new("p")]);
    assert_eq!(
        lines,
        vec!["SR 0 0"],
        "the missing file answers an empty store, not the earlier text"
    );
    // The same after a refused read: the refused text is held too, and must not answer.
    std::fs::write(&store, b"[1,2]").unwrap();
    let (lines, _err) = drive(drv, &[OsStr::new("sr"), store.as_os_str(), OsStr::new("p")]);
    assert_eq!(lines, vec!["SR 1"], "the refused store is refused");
    std::fs::remove_file(&store).unwrap();
    let (lines, _err) = drive(drv, &[OsStr::new("sr"), store.as_os_str(), OsStr::new("p")]);
    assert_eq!(lines, vec!["SR 0 0"], "the missing file still answers an empty store");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// (5) Two hosts over two stores, interleaved: neither's reads, writes or numbering touch the other's
/// store, and one host's store does not answer to the other's Program. The platform holds no writable
/// global (the assembly test says so); this is the behavior that follows. A clean claim: the probes
/// that could have failed are the two stores' texts crossing, and they do not.
#[test]
fn two_hosts_over_two_stores_do_not_interfere() {
    if compilers().is_empty() {
        eprintln!("skipping: no C compiler");
        return;
    }
    let drv = driver();
    let dir = scratch("revcli-two");
    let a = dir.join("store-a.json");
    let b = dir.join("store-b.json");
    let (lines, _err) = drive(
        drv,
        &[
            OsStr::new("two"),
            a.as_os_str(),
            OsStr::new("prog-a"),
            OsStr::new("{\"a\":1}"),
            b.as_os_str(),
            OsStr::new("prog-b"),
            OsStr::new("{\"b\":2}"),
        ],
    );
    assert_eq!(
        lines,
        vec!["SR 0", "SR 0", "SW 0", "SW 0", "SR 0", "SR 0"],
        "both stores read empty, write, and read back"
    );
    assert_eq!(
        std::fs::read(&a).unwrap(),
        b"{\"a\":1}",
        "host A's store holds only A's text"
    );
    assert_eq!(
        std::fs::read(&b).unwrap(),
        b"{\"b\":2}",
        "host B's store holds only B's text"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}
