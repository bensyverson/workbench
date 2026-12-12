//! The JSON codec of a state type: `c/json.c` reads and writes a value by its type in bench-rt's JSON
//! forms (`c/json.h`). This module is the Rust side of that C: the two `include_str!` constants a host
//! compiles, and the driver source that reads a run's memory and writes each state's JSON, for the
//! tests and for a host that wants the codec without the page.
//!
//! The descriptor table the codec walks is the one `desc` makes (with the field, case and member names
//! `c/json.c` reads); [`driver`] lays it out between the driver's includes and its `main`.

/// `c/json.c`: the codec — `bj_write` and `bj_read`.
pub const JSON_C: &str = include_str!("../c/json.c");
/// `c/json.h`: what `JSON_C` and a generated descriptor table share.
pub const JSON_H: &str = include_str!("../c/json.h");

/// The driver's includes, ahead of the generated table (which names the `BH_*` kinds).
pub const DRIVER_HEAD: &str = r#"/* argv[1]: the dump; argv[2]: the max depth */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "json.h"
"#;

/// The driver's buffer sink, allocator and `main`, after the generated table.
pub const DRIVER_BODY: &str = r#"
typedef struct {
  char *buf;
  size_t len, cap;
  int overflow;
} bufsink;

static int buf_put(void *ctx, const char *text, size_t n) {
  bufsink *b = (bufsink *)ctx;
  if (b->len + n > b->cap) {
    size_t ncap = b->cap;
    while (b->len + n > ncap) ncap *= 2;
    char *next = realloc(b->buf, ncap);
    if (!next) {
      b->overflow = 1;
      return 1;
    }
    b->buf = next;
    b->cap = ncap;
  }
  memcpy(b->buf + b->len, text, n);
  b->len += n;
  return 0;
}

static void *malloc_alloc(void *ctx, size_t n) {
  (void)ctx;
  return malloc(n);
}

int main(int argc, char **argv) {
  FILE *f = fopen(argv[1], "rb");
  uint32_t max_depth = argc > 2 ? (uint32_t)atoi(argv[2]) : BJ_MAX_DEPTH;
  for (;;) {
    uint32_t hdr[2];
    uint8_t *mem;
    bufsink b;
    int r;
    if (fread(hdr, 4, 2, f) != 2) break;
    mem = malloc(hdr[1]);
    if (fread(mem, 1, hdr[1], f) != hdr[1]) return 2;
    b.cap = 1 << 16;
    b.buf = malloc(b.cap);
    b.len = 0;
    b.overflow = 0;
    r = bj_write(&st_desc, mem, hdr[1], hdr[0], max_depth, malloc_alloc, 0, buf_put, &b, 0, 0, 0);
    free(mem);
    if (r == 0 && !b.overflow) fwrite(b.buf, 1, b.len, stdout);
    else printf("E%d", r);
    printf("\n");
    free(b.buf);
  }
  return 0;
}
"#;

/// The read driver's includes, ahead of the generated table (which names the `BH_*` kinds).
pub const READ_DRIVER_HEAD: &str = r#"/* argv[1]: the text file (records of [len u32][text]); argv[2]: the max depth */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "json.h"
#include "hash.h"
"#;

/// The read driver's allocator, frame pool and `main`: each text is read into memory from the
/// caller's allocator and hashed with c/hash.c's walk, so a test compares the read-back value's
/// hash with the one the Rust side's session gives for the value it read.
pub const READ_DRIVER_BODY: &str = r#"
#define FRAMES (1u << 14)

static void *malloc_alloc(void *ctx, size_t n) {
  (void)ctx;
  return malloc(n);
}

int main(int argc, char **argv) {
  FILE *f = fopen(argv[1], "rb");
  uint32_t max_depth = argc > 2 ? (uint32_t)atoi(argv[2]) : BJ_MAX_DEPTH;
  bh_frame *frames = (bh_frame *)malloc(sizeof *frames * FRAMES);
  for (;;) {
    uint32_t len, err_off = 0, out_len = 0, root_at = 0;
    char *text, err[512];
    uint8_t *region = 0, digest[32];
    int rc;
    err[0] = 0;
    if (fread(&len, 4, 1, f) != 1) break;
    text = (char *)malloc((size_t)len + 1u);
    if (fread(text, 1, len, f) != len) return 2;
    text[len] = 0;
    rc = bj_read(&st_desc, text, len, max_depth, malloc_alloc, 0, &region, &out_len, &root_at, err,
                 sizeof err, &err_off);
    if (rc == BJ_OK) rc = bh_state_hash(&st_desc, region, out_len, root_at, frames, FRAMES, digest);
    if (rc == 0) {
      uint32_t i;
      for (i = 0; i < 32u; i++) printf("%02x", digest[i]);
    } else {
      printf("E%d", rc);
      if (err[0]) printf(" %s", err);
    }
    printf("\n");
    free(text);
    free(region);
  }
  free(frames);
  return 0;
}
"#;

/// The C source of a read-and-hash driver for the table named `name`.
pub fn read_driver(desc: &crate::desc::Desc, name: &str) -> String {
    format!(
        "{}
{}
{}",
        READ_DRIVER_HEAD,
        desc.to_c(name),
        READ_DRIVER_BODY
    )
}

/// The C source of a JSON driver for the table named `name`: its includes, the table, then its `main`.
pub fn driver(desc: &crate::desc::Desc, name: &str) -> String {
    format!("{}\n{}\n{}", DRIVER_HEAD, desc.to_c(name), DRIVER_BODY)
}
