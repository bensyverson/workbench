/* platform_cli.c: the CLI platform of a C export (crates/bench-export/c/platform_cli.h says what it
 * holds and allocates): blobs from files held by their sha256, the store file in wb run --store's
 * form, saves into a folder with wb run --out's naming, and the clock. POSIX only (macOS and
 * Linux); no main here -- the person's main calls the wb_cli.h functions and the table.
 *
 * THE POSIX FEATURE MACRO, stated as the build's contract: _POSIX_C_SOURCE 200809L, defined below
 * before any include. It is what brings the POSIX calls in (open, read, rename, localtime_r, ...);
 * the file compiles warning-free under cc -std=c11 -Wall -Wextra -Werror with it (the tests check).
 * Nothing beyond POSIX is used: no tm_gmtoff (the zone offset is computed from localtime_r's own
 * fields, so a strict build on any libc sees the same), no weak symbols, no Linux-only call. */
#define _POSIX_C_SOURCE 200809L

#include "platform_cli.h"

#include <errno.h>
#include <fcntl.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/types.h>
#include <time.h>
#include <unistd.h>

#include "hash.h"
#include "json.h"

/* The forward declarations of the table's slots, defined below wb_cli_new. */
static int64_t cli_blob_size(void *ctx, const char *hash);
static int cli_blob_read(void *ctx, const char *hash, int64_t from, uint8_t *to, size_t count);
static int cli_store_read(void *ctx, const char *program, wb_text *json);
static int cli_store_write(void *ctx, const char *program, const char *json, size_t len);
static wb_outcome cli_save(void *ctx, const char *name, const char *media, const uint8_t *bytes, size_t len,
                           char *why, size_t why_cap);

/* An empty text for a store with nothing stored: the wb_text points somewhere, even at length 0. */
static const char wb_cli_empty[1] = "";

/* ---- the calendar: Howard Hinnant's days_from_civil, as wb_host's parse_instant has it ---- */

/* Division that rounds toward negative infinity, for the era arithmetic below (C's / truncates). */
static int64_t div_euclid(int64_t a, int64_t b) {
  int64_t q = a / b;
  if ((a % b != 0) && ((a < 0) != (b < 0))) q--;
  return q;
}

/* Days from 1970-01-01 to the civil date y-m-d (proleptic Gregorian). */
static int64_t days_from_civil(int64_t y, int64_t m, int64_t d) {
  int64_t era, yoe, doy, doe;
  y = (m <= 2) ? y - 1 : y;
  era = div_euclid(y, 400);
  yoe = y - era * 400;
  doy = (153 * ((m > 2) ? m - 3 : m + 9) + 2) / 5 + d - 1;
  doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
  return era * 146097 + doe - 719468;
}

static int days_in_month(int64_t y, int64_t m) {
  if (m == 2) return ((y % 4 == 0 && y % 100 != 0) || y % 400 == 0) ? 29 : 28;
  if (m == 4 || m == 6 || m == 9 || m == 11) return 30;
  return 31;
}

/* ---- the wb_cli itself ---- */

wb_cli *wb_cli_new(const char *store, const char *out) {
  wb_cli *cli = (wb_cli *)calloc(1, sizeof *cli);
  if (cli == NULL) return NULL;
  if (store != NULL) {
    cli->store = strdup(store);
    if (cli->store == NULL) {
      free(cli);
      return NULL;
    }
  }
  if (out != NULL) {
    cli->out = strdup(out);
    if (cli->out == NULL) {
      free(cli->store);
      free(cli);
      return NULL;
    }
  }
  cli->host.ctx = cli;
  cli->host.blob_size = cli_blob_size;
  cli->host.blob_read = cli_blob_read;
  /* A NULL out keeps the save slot NULL: wb.h says a NULL slot is a capability the host does not
   * offer, and every save is then answered WB_NOT_OFFERED (wb_cli.h: "NULL to refuse every save"). */
  if (out != NULL) cli->host.save = cli_save;
  if (store != NULL) {
    cli->host.store_read = cli_store_read;
    cli->host.store_write = cli_store_write;
  }
  return cli;
}

const wb_host *wb_cli_host(wb_cli *cli) { return cli == NULL ? NULL : &cli->host; }

void wb_cli_free(wb_cli *cli) {
  uint32_t i;
  if (cli == NULL) return;
  for (i = 0; i < cli->n_blobs; i++) free(cli->blobs[i].bytes);
  free(cli->blobs);
  for (i = 0; i < cli->n_taken; i++) free(cli->taken[i]);
  free(cli->taken);
  free(cli->kept);
  free(cli->store);
  free(cli->out);
  free(cli->store_owner);
  free(cli);
}

/* ---- the blobs: read once, held by their sha256 (hash.c's, the kit's one sha256) ---- */

/* The sha256 of the bytes as 64 lowercase hex digits and a NUL (a Blob's hash, [host.blob]). */
static void sha_hex(const uint8_t *bytes, int64_t len, char out[65]) {
  bh_sha s;
  uint8_t digest[32];
  static const char digits[] = "0123456789abcdef";
  int i;
  bh_sha_init(&s);
  bh_sha_update(&s, bytes, (size_t)len);
  bh_sha_final(&s, digest);
  for (i = 0; i < 32; i++) {
    out[2 * i] = digits[digest[i] >> 4];
    out[2 * i + 1] = digits[digest[i] & 15];
  }
  out[64] = 0;
}

static const wb_cli_blob *blob_find(const wb_cli *cli, const char *hash) {
  uint32_t i;
  if (hash == NULL) return NULL;
  for (i = 0; i < cli->n_blobs; i++) {
    if (strcmp(cli->blobs[i].hash, hash) == 0) return &cli->blobs[i];
  }
  return NULL;
}

static int64_t cli_blob_size(void *ctx, const char *hash) {
  const wb_cli_blob *b = blob_find((const wb_cli *)ctx, hash);
  return b == NULL ? -1 : b->size;
}

/* 'count' bytes from byte 'from' of the blob named 'hash': fewer at the end, none past it or for a
 * negative 'from', as bench_rt's blob store reads them ([host.blob-read]); nonzero when the host
 * holds no such blob. */
static int cli_blob_read(void *ctx, const char *hash, int64_t from, uint8_t *to, size_t count) {
  const wb_cli_blob *b = blob_find((const wb_cli *)ctx, hash);
  size_t n;
  if (b == NULL) return 1;
  if (from < 0 || count == 0) return 0;
  if (from >= b->size) return 0;
  n = (size_t)(b->size - from);
  if (n > count) n = count;
  if (to == NULL) return 1;
  memcpy(to, b->bytes + from, n);
  return 0;
}

int wb_cli_file(wb_cli *cli, const char *path, wb_Blob *blob, const char **name) {
  struct stat st;
  int fd;
  int have_size;
  uint8_t *buf = NULL;
  size_t cap = 0, len = 0;
  int err = 0;
  char hash[65];
  const wb_cli_blob *held;
  if (cli == NULL || path == NULL || blob == NULL || name == NULL) return 1;
  fd = open(path, O_RDONLY);
  if (fd < 0) {
    fprintf(stderr, "cannot read '%s': %s\n", path, strerror(errno));
    return 1;
  }
  have_size = fstat(fd, &st) == 0 && S_ISREG(st.st_mode);
  /* A file over the blob cap is refused whole before a byte is read, with its true size named. */
  if (have_size && (int64_t)st.st_size > WB_CLI_BLOB_CAP) {
    close(fd);
    fprintf(stderr,
            "N028 a blob of %lld bytes is over the cap of %lld bytes for one blob; hold a smaller file, or take "
            "part of it\n",
            (long long)(int64_t)st.st_size, (long long)WB_CLI_BLOB_CAP);
    return 1;
  }
  /* Read the file: at most the cap plus one byte, so a stream with no end, or a file that grows
   * while read, is judged without being held ([host.blob-cap], as wb run reads a pick). */
  {
    size_t limit = (size_t)WB_CLI_BLOB_CAP + 1;
    while (len < limit) {
      size_t want;
      ssize_t got; /* read's answer: -1 on an error, so it is signed or the check never fires */
      if (len == cap) {
        uint8_t *next;
        cap = cap ? cap * 2 : 65536;
        if (cap > limit) cap = limit;
        next = (uint8_t *)realloc(buf, cap);
        if (next == NULL) {
          err = ENOMEM;
          break;
        }
        buf = next;
      }
      want = cap - len;
      got = read(fd, buf + len, want);
      if (got < 0) {
        if (errno == EINTR) continue;
        err = errno;
        break;
      }
      if (got == 0) break; /* the end */
      len += (size_t)got;
    }
  }
  close(fd);
  if (err != 0) {
    free(buf);
    fprintf(stderr, "cannot read '%s': %s\n", path, strerror(err));
    return 1;
  }
  if (len > (size_t)WB_CLI_BLOB_CAP) {
    free(buf);
    fprintf(stderr,
            "N028 a blob of %zu bytes is over the cap of %lld bytes for one blob; hold a smaller file, or take "
            "part of it\n",
            len, (long long)WB_CLI_BLOB_CAP);
    return 1;
  }
  sha_hex(buf, (int64_t)len, hash);
  held = blob_find(cli, hash);
  if (held == NULL) {
    /* A record's blobs weigh at most the record cap together; the new file joins them whole or
     * not at all ([host.blob-cap]: refused whole, never partly). */
    if (cli->blob_bytes + (int64_t)len > WB_CLI_RECORD_CAP) {
      free(buf);
      fprintf(stderr,
              "N028 %lld bytes of blobs would be in the record (it holds %lld already), over the cap of %lld "
              "bytes for all of a record's blobs\n",
              (long long)(cli->blob_bytes + (int64_t)len), (long long)cli->blob_bytes,
              (long long)WB_CLI_RECORD_CAP);
      return 1;
    }
    {
      wb_cli_blob entry;
      if (cli->n_blobs == cli->cap_blobs) {
        uint32_t ncap = cli->cap_blobs ? cli->cap_blobs * 2 : 4;
        wb_cli_blob *next = (wb_cli_blob *)realloc(cli->blobs, (size_t)ncap * sizeof *next);
        if (next == NULL) {
          free(buf);
          fprintf(stderr, "cannot hold the blob of '%s': out of memory\n", path);
          return 1;
        }
        cli->blobs = next;
        cli->cap_blobs = ncap;
      }
      entry.bytes = buf; /* the bytes read are the bytes held */
      entry.size = (int64_t)len;
      memcpy(entry.hash, hash, 65);
      cli->blobs[cli->n_blobs++] = entry;
      cli->blob_bytes += (int64_t)len;
      buf = NULL;
    }
  } else {
    free(buf);
  }
  blob->size = (int64_t)len;
  memcpy(blob->hash, hash, 65);
  {
    const char *slash = strrchr(path, '/');
    *name = slash == NULL ? path : slash + 1;
  }
  return 0;
}

/* ---- the store: one JSON file in wb run --store's form, written atomically ---- */

/* The arena bj_parse builds a store's tree in: one buffer, freed in one piece after the call. */
typedef struct {
  uint8_t *base;
  size_t len, cap;
} bump;

static void *bump_alloc(void *ctx, size_t n) {
  bump *b = (bump *)ctx;
  size_t want = (n + 7u) & ~(size_t)7u;
  if (b->len + want > b->cap) {
    size_t ncap = b->cap ? b->cap * 2 : 65536;
    uint8_t *next;
    while (ncap < b->len + want) ncap *= 2;
    next = (uint8_t *)realloc(b->base, ncap);
    if (next == NULL) return NULL;
    b->base = next;
    b->cap = ncap;
  }
  {
    uint8_t *p = b->base + b->len;
    b->len += want;
    return p;
  }
}

/* One store file is one Program's (a wb_cli holds one): the first Program to ask claims it, and
 * another name is refused rather than read or written over (two Programs never share one store). */
static int claim_store(wb_cli *cli, const char *program) {
  if (cli->store_owner == NULL) {
    cli->store_owner = strdup(program);
    if (cli->store_owner == NULL) {
      fprintf(stderr, "the store '%s' cannot be kept: out of memory\n", cli->store);
      return 0;
    }
    return 1;
  }
  if (strcmp(cli->store_owner, program) != 0) {
    fprintf(stderr, "the store '%s' belongs to the Program '%s'; give each Program its own store\n", cli->store,
            cli->store_owner);
    return 0;
  }
  return 1;
}

static int cli_store_read(void *ctx, const char *program, wb_text *json) {
  wb_cli *cli = (wb_cli *)ctx;
  int fd;
  json->utf8 = NULL;
  json->len = 0;
  if (program == NULL) return 1;
  if (!claim_store(cli, program)) return 1;
  fd = open(cli->store, O_RDONLY);
  if (fd < 0) {
    if (errno == ENOENT) {
      /* A missing file is an empty store (wb run --store's own rule). */
      json->utf8 = cli->kept == NULL ? wb_cli_empty : (const char *)cli->kept;
      return 0;
    }
    fprintf(stderr, "cannot read the store '%s': %s\n", cli->store, strerror(errno));
    return 1;
  }
  {
    uint8_t *buf = NULL;
    size_t cap = 0, len = 0;
    int err = 0;
    for (;;) {
      size_t want;
      ssize_t got; /* read's answer: -1 on an error, so it is signed or the check never fires */
      if (len == cap) {
        uint8_t *next;
        cap = cap ? cap * 2 : 65536;
        next = (uint8_t *)realloc(buf, cap);
        if (next == NULL) {
          err = ENOMEM;
          break;
        }
        buf = next;
      }
      want = cap - len;
      got = read(fd, buf + len, want);
      if (got < 0) {
        if (errno == EINTR) continue;
        err = errno;
        break;
      }
      if (got == 0) break;
      len += (size_t)got;
    }
    close(fd);
    if (err != 0) {
      free(buf);
      fprintf(stderr, "cannot read the store '%s': %s\n", cli->store, strerror(err));
      return 1;
    }
    free(cli->kept);
    cli->kept = buf;
    cli->kept_len = (uint32_t)len;
    cli->kept_cap = cap;
  }
  /* The store's form is wb run --store's: one JSON object. A text that is not one is refused and
   * left as it is (so nothing is ever written over a store this host could not read). */
  {
    uint32_t kind = 0;
    bump b;
    int r;
    b.base = NULL;
    b.len = 0;
    b.cap = 0;
    r = bj_parse((const char *)cli->kept, cli->kept_len, BJ_MAX_DEPTH, bump_alloc, &b, &kind, NULL, 0, NULL);
    free(b.base);
    if (r != BJ_OK || kind != BJ_ROOT_OBJECT) {
      fprintf(stderr, "the store '%s' is not a JSON object; it was not changed\n", cli->store);
      return 1;
    }
  }
  json->utf8 = (const char *)cli->kept;
  json->len = cli->kept_len;
  return 0;
}

static int cli_store_write(void *ctx, const char *program, const char *json, size_t len) {
  wb_cli *cli = (wb_cli *)ctx;
  char *temp;
  int fd;
  size_t wrote = 0;
  int err = 0;
  if (program == NULL || json == NULL) return 1;
  if (!claim_store(cli, program)) return 1;
  /* Beside the file first, then in its place, as wb run --store writes: a crash between the
   * write and the rename leaves the store as it was. */
  temp = (char *)malloc(strlen(cli->store) + 6);
  if (temp == NULL) {
    fprintf(stderr, "cannot write the store '%s': out of memory\n", cli->store);
    return 1;
  }
  sprintf(temp, "%s.part", cli->store);
  fd = open(temp, O_WRONLY | O_CREAT | O_TRUNC, 0666);
  if (fd < 0) {
    fprintf(stderr, "cannot write the store '%s': %s. Name a file in a folder that exists.\n", cli->store,
            strerror(errno));
    free(temp);
    return 1;
  }
  while (wrote < len) {
    ssize_t k = write(fd, json + wrote, len - wrote);
    if (k < 0) {
      if (errno == EINTR) continue;
      err = (int)errno;
      break;
    }
    if (k == 0) {
      err = ENOSPC;
      break;
    }
    wrote += (size_t)k;
  }
  close(fd);
  if (err != 0 || rename(temp, cli->store) != 0) {
    int e = err != 0 ? err : errno;
    unlink(temp);
    fprintf(stderr, "cannot write the store '%s': %s. Name a file in a folder that exists.\n", cli->store,
            strerror(e));
    free(temp);
    return 1;
  }
  free(temp);
  return 0;
}

/* ---- the saves: wb run --out's folder, naming and write ---- */

/* A name a file can have everywhere: no folder, no control character, and an extension
 * ([host.save]; wb-core's own rule, checked as ASCII -- the run refuses before the host is asked,
 * and a C1 character in a name is the page's concern). */
static int name_problem(const char *name) {
  const char *dot;
  if (strpbrk(name, "/\\") != NULL) return 1;
  {
    const uint8_t *p;
    for (p = (const uint8_t *)name; *p != 0; p++) {
      if (*p < 0x20 || *p == 0x7F) return 1;
    }
  }
  dot = strrchr(name, '.');
  return !(dot != NULL && dot != name && dot[1] != '\0');
}

/* Each missing folder of 'path' in turn (wb run --out makes the folder if it is not there); an
 * existing folder is fine, an existing file is not. */
static int mkdir_p(const char *path) {
  char *copy;
  size_t i;
  if (path == NULL || path[0] == '\0') return 1;
  copy = strdup(path);
  if (copy == NULL) return 1;
  for (i = 1; i <= strlen(copy); i++) {
    if (copy[i] == '/' || copy[i] == '\0') {
      char saved = copy[i];
      struct stat st;
      copy[i] = '\0';
      if (mkdir(copy, 0777) != 0) {
        if (errno != EEXIST || stat(copy, &st) != 0 || !S_ISDIR(st.st_mode)) {
          free(copy);
          return 1;
        }
      }
      copy[i] = saved;
    }
  }
  free(copy);
  return 0;
}

/* Takes 'name' for this host's numbering: 1 when it is new (kept, lowercased -- a folder that folds
 * case holds one file for both), 0 when the host has written it already, -1 out of memory. */
static int take_name(wb_cli *cli, const char *name) {
  char *low = strdup(name);
  uint32_t i;
  if (low == NULL) return -1;
  for (i = 0; i < strlen(name); i++) {
    if (low[i] >= 'A' && low[i] <= 'Z') low[i] = (char)(low[i] - 'A' + 'a');
  }
  for (i = 0; i < cli->n_taken; i++) {
    if (strcmp(cli->taken[i], low) == 0) {
      free(low);
      return 0;
    }
  }
  if (cli->n_taken == cli->cap_taken) {
    uint32_t ncap = cli->cap_taken ? cli->cap_taken * 2 : 4;
    char **next = (char **)realloc(cli->taken, (size_t)ncap * sizeof *next);
    if (next == NULL) {
      free(low);
      return -1;
    }
    cli->taken = next;
    cli->cap_taken = ncap;
  }
  cli->taken[cli->n_taken++] = low;
  return 1;
}

/* The name 'name' is written under: itself the first time this host writes it, 'stem-2.ext',
 * 'stem-3.ext', ... after, skipping any name this host has written already (a number the Program's
 * own saves took too), as wb run --out's numbering does. The candidate is built in 'scratch' (of
 * 'cap' bytes); it answers NULL when the candidate does not fit or memory gave out. */
static const char *numbered(wb_cli *cli, const char *name, char *scratch, size_t cap) {
  const char *dot = strrchr(name, '.');
  size_t stem_len = strlen(name);
  const char *ext = "";
  uint32_t n;
  if (dot != NULL && dot != name) {
    stem_len = (size_t)(dot - name);
    ext = dot;
  }
  if (take_name(cli, name) == 1) return name;
  for (n = 2;; n++) {
    int w = snprintf(scratch, cap, "%.*s-%u%s", (int)stem_len, name, n, ext);
    int t;
    if (w < 0 || (size_t)w >= cap) return NULL;
    t = take_name(cli, scratch);
    if (t == 1) return scratch;
    if (t == -1) return NULL;
  }
}

static void put_why(char *why, size_t cap, const char *fmt, ...) {
  va_list ap;
  if (why == NULL || cap == 0) return;
  va_start(ap, fmt);
  vsnprintf(why, cap, fmt, ap);
  va_end(ap);
}

static wb_outcome cli_save(void *ctx, const char *name, const char *media, const uint8_t *bytes, size_t len,
                           char *why, size_t why_cap) {
  wb_cli *cli = (wb_cli *)ctx;
  wb_outcome outcome = WB_FAILED;
  char *scratch, *target, *temp = NULL;
  const char *file;
  int fd = -1;
  size_t wrote = 0;
  int err = 0;
  (void)media; /* the folder's file is the person's by its name and bytes; the media class is the page's */
  if (name == NULL || (bytes == NULL && len > 0)) {
    put_why(why, why_cap, "the save has no name, or the bytes are not held");
    return WB_FAILED;
  }
  if (name_problem(name)) {
    put_why(why, why_cap, "the file name \"%s\" needs an extension and no /, \\ or control character", name);
    return WB_FAILED;
  }
  if (mkdir_p(cli->out)) {
    put_why(why, why_cap, "cannot make the folder '%s'", cli->out);
    return WB_FAILED;
  }
  scratch = (char *)malloc(strlen(name) + 32);
  if (scratch == NULL) {
    put_why(why, why_cap, "out of memory");
    return WB_FAILED;
  }
  file = numbered(cli, name, scratch, strlen(name) + 32);
  if (file == NULL) {
    free(scratch);
    put_why(why, why_cap, "out of memory");
    return WB_FAILED;
  }
  target = (char *)malloc(strlen(cli->out) + strlen(file) + 2);
  if (target == NULL) {
    free(scratch);
    put_why(why, why_cap, "out of memory");
    return WB_FAILED;
  }
  sprintf(target, "%s/%s", cli->out, file);
  /* The bytes go into a new file of the folder first, then in their place, so a file that was
   * there -- a person's, or a link out of the folder -- is not written (wb run --out's write). */
  {
    uint32_t n = 0;
    temp = (char *)malloc(strlen(cli->out) + 48);
    if (temp == NULL) {
      err = ENOMEM;
    }
    for (; fd < 0 && temp != NULL;) {
      snprintf(temp, strlen(cli->out) + 48, "%s/.wb-save-%d-%u", cli->out, (int)getpid(), n);
      fd = open(temp, O_WRONLY | O_CREAT | O_EXCL, 0666);
      if (fd >= 0) break;
      if (errno != EEXIST) {
        err = errno;
        break;
      }
      n++;
    }
  }
  if (fd < 0 || temp == NULL) {
    if (fd >= 0) close(fd);
    if (err == 0) err = ENOMEM;
    if (temp != NULL) unlink(temp);
    put_why(why, why_cap, "cannot write '%s': %s", target, strerror(err));
    outcome = WB_FAILED;
    goto done;
  }
  while (wrote < len) {
    ssize_t k = write(fd, bytes + wrote, len - wrote);
    if (k < 0) {
      if (errno == EINTR) continue;
      err = (int)errno;
      break;
    }
    if (k == 0) {
      err = ENOSPC;
      break;
    }
    wrote += (size_t)k;
  }
  close(fd);
  if (err != 0 || rename(temp, target) != 0) {
    int e = err != 0 ? err : errno;
    unlink(temp);
    put_why(why, why_cap, "cannot write '%s': %s", target, strerror(e));
    outcome = WB_FAILED;
    goto done;
  }
  outcome = WB_DONE;
done:
  free(temp);
  free(target);
  free(scratch);
  return outcome;
}

/* ---- the clock ---- */

wb_WallTime wb_cli_now(void) {
  wb_WallTime now;
  time_t t = time(NULL);
  struct tm local;
  now.epochMs = (int64_t)t * 1000;
  now.offsetMinutes = 0;
  if (localtime_r(&t, &local) == NULL) return now; /* the clock without a zone: UTC */
  /* The zone's offset from what the machine's own calendar says: the local fields read as UTC,
   * minus the instant. No tm_gmtoff, so a strict POSIX build on any libc sees the same. */
  {
    int64_t fields = days_from_civil((int64_t)local.tm_year + 1900, (int64_t)local.tm_mon + 1,
                                     (int64_t)local.tm_mday) *
                        86400 +
                    local.tm_hour * 3600 + local.tm_min * 60 + local.tm_sec;
    now.offsetMinutes = (int32_t)((fields - (int64_t)t) / 60);
  }
  return now;
}

/* One field of 'text' at 'from', 'len' digits, with the separator 'sep' at 'sep_at' when not 0. */
static int time_digits(const char *text, size_t from, size_t len, char sep, size_t sep_at) {
  size_t i;
  if (sep != '\0' && text[sep_at] != sep) return 0;
  for (i = 0; i < len; i++) {
    if (text[from + i] < '0' || text[from + i] > '9') return 0;
  }
  return 1;
}

static int time_field(const char *text, size_t from, size_t len) {
  int64_t v = 0;
  size_t i;
  for (i = 0; i < len; i++) v = v * 10 + (text[from + i] - '0');
  return (int)v; /* the callers bound the fields before reading them further */
}

int wb_cli_time(const char *text, wb_WallTime *time) {
  size_t len;
  int64_t year, month, day, hour, minute, second;
  int32_t offset = 0;
  int64_t secs;
  if (text == NULL || time == NULL) return 1;
  len = strlen(text);
  /* wb run --now's form, exactly as wb_host::parse_instant reads it: 20 bytes with 'Z', 25 with
   * a +-hh:mm zone, plain text, the shape below and nothing looser. */
  if (len != 20 && len != 25) return 1;
  {
    size_t i;
    for (i = 0; i < len; i++) {
      if ((unsigned char)text[i] >= 0x80) return 1;
    }
  }
  if (!time_digits(text, 0, 4, '\0', 0) || text[4] != '-' || !time_digits(text, 5, 2, '-', 4) ||
      text[7] != '-' || !time_digits(text, 8, 2, '-', 7) || text[10] != 'T' ||
      !time_digits(text, 11, 2, 'T', 10) || text[13] != ':' || !time_digits(text, 14, 2, ':', 13) ||
      text[16] != ':' || !time_digits(text, 17, 2, ':', 16)) {
    return 1;
  }
  year = time_field(text, 0, 4);
  month = time_field(text, 5, 2);
  day = time_field(text, 8, 2);
  hour = time_field(text, 11, 2);
  minute = time_field(text, 14, 2);
  second = time_field(text, 17, 2);
  if (month < 1 || month > 12 || day < 1 || day > days_in_month(year, month)) return 1;
  if (hour > 23 || minute > 59 || second > 59) return 1;
  if (len == 20) {
    if (text[19] != 'Z') return 1;
  } else {
    int64_t h, m;
    if (text[19] != '+' && text[19] != '-') return 1;
    if (!time_digits(text, 20, 2, '\0', 0) || text[22] != ':' || !time_digits(text, 23, 2, '\0', 0)) return 1;
    h = time_field(text, 20, 2);
    m = time_field(text, 23, 2);
    if (h > 23 || m > 59) return 1;
    offset = (int32_t)(h * 60 + m);
    if (text[19] == '-') offset = -offset;
  }
  secs = days_from_civil(year, month, day) * 86400 + hour * 3600 + minute * 60 + second;
  time->epochMs = (secs - (int64_t)offset * 60) * 1000;
  time->offsetMinutes = offset;
  return 0;
}

int wb_cli_date(const char *text, wb_WallTime *time) {
  size_t i;
  int64_t year, month, day;
  if (text == NULL || time == NULL) return 1;
  if (strlen(text) != 10) return 1;
  for (i = 0; i < 10; i++) {
    if ((unsigned char)text[i] >= 0x80) return 1;
  }
  if (!time_digits(text, 0, 4, '\0', 0) || text[4] != '-' || !time_digits(text, 5, 2, '-', 4) ||
      text[7] != '-' || !time_digits(text, 8, 2, '-', 7)) {
    return 1;
  }
  year = time_field(text, 0, 4);
  month = time_field(text, 5, 2);
  day = time_field(text, 8, 2);
  if (month < 1 || month > 12 || day < 1 || day > days_in_month(year, month)) return 1;
  /* That day's noon in zone UTC (offsetMinutes 0), so a Program that reads the calendar day reads
   * that date, whatever the machine's zone. */
  time->epochMs = (days_from_civil(year, month, day) * 86400 + 43200) * 1000;
  time->offsetMinutes = 0;
  return 0;
}
