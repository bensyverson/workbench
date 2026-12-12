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
  uint8_t *buf = NULL;
  size_t cap = 0, len = 0;
  int err = 0;
  char hash[65];
  const wb_cli_blob *held;
  if (cli == NULL || path == NULL || blob == NULL || name == NULL) return 1;
  /* O_NONBLOCK: a FIFO planted as the file answers at once instead of blocking until a writer
   * appears (wb run's read opens the same way). */
  fd = open(path, O_RDONLY | O_NONBLOCK);
  if (fd < 0) {
    fprintf(stderr, "cannot read '%s': %s\n", path, strerror(errno));
    return 1;
  }
  /* Only a file or a device is read: a FIFO would hang the read (it is the one kind of file whose
   * open blocks, and wb run's read refuses it too), a socket is not a file to hold, and a folder
   * cannot be read. A stream with no end (a character device such as /dev/zero) is not refused
   * here: it is read below, judged against the cap without being held ([host.blob-cap], as wb run
   * reads a pick). */
  if (fstat(fd, &st) != 0 || !(S_ISREG(st.st_mode) || S_ISCHR(st.st_mode) || S_ISBLK(st.st_mode))) {
    close(fd);
    fprintf(stderr, "cannot read '%s': it is not a regular file\n", path);
    return 1;
  }
  /* A regular file over the blob cap is refused whole before a byte is read, with its true size
   * named; a device's st_size says nothing of what a read answers (a stream with no end never
   * ends, an empty one ends at once), so a character or block device goes to the read below, up
   * to the cap, as wb run's read_capped reads it. */
  if (S_ISREG(st.st_mode) && (int64_t)st.st_size > WB_CLI_BLOB_CAP) {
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

/* ---- the name's shape and case: wb run's file rules, and the case its numbering folds names
 * with ---- */

/* The BMP's lowercase mapping as runs of constant delta, sorted by 'from': a code point in
 * [from, to] lowercases to itself plus 'delta' (Unicode 18.0.0's Default Case Conversion,
 * measured from rustc 1.100.1's own str::to_lowercase over every BMP code point -- the very
 * function wb run's save numbering folds names with). The one BMP code point whose lowercase is
 * more than one character, U+0130, is special-cased below the table. */
typedef struct {
  uint16_t from, to;
  int32_t delta; /* the mapping's step; some are past what a short holds (measured) */
} wb_lwr_run;

static const wb_lwr_run wb_lwr_runs[] = {
  {0x41,0x5A,32}, {0xC0,0xD6,32}, {0xD8,0xDE,32}, {0x100,0x100,1}, 
  {0x102,0x102,1}, {0x104,0x104,1}, {0x106,0x106,1}, {0x108,0x108,1}, 
  {0x10A,0x10A,1}, {0x10C,0x10C,1}, {0x10E,0x10E,1}, {0x110,0x110,1}, 
  {0x112,0x112,1}, {0x114,0x114,1}, {0x116,0x116,1}, {0x118,0x118,1}, 
  {0x11A,0x11A,1}, {0x11C,0x11C,1}, {0x11E,0x11E,1}, {0x120,0x120,1}, 
  {0x122,0x122,1}, {0x124,0x124,1}, {0x126,0x126,1}, {0x128,0x128,1}, 
  {0x12A,0x12A,1}, {0x12C,0x12C,1}, {0x12E,0x12E,1}, {0x132,0x132,1}, 
  {0x134,0x134,1}, {0x136,0x136,1}, {0x139,0x139,1}, {0x13B,0x13B,1}, 
  {0x13D,0x13D,1}, {0x13F,0x13F,1}, {0x141,0x141,1}, {0x143,0x143,1}, 
  {0x145,0x145,1}, {0x147,0x147,1}, {0x14A,0x14A,1}, {0x14C,0x14C,1}, 
  {0x14E,0x14E,1}, {0x150,0x150,1}, {0x152,0x152,1}, {0x154,0x154,1}, 
  {0x156,0x156,1}, {0x158,0x158,1}, {0x15A,0x15A,1}, {0x15C,0x15C,1}, 
  {0x15E,0x15E,1}, {0x160,0x160,1}, {0x162,0x162,1}, {0x164,0x164,1}, 
  {0x166,0x166,1}, {0x168,0x168,1}, {0x16A,0x16A,1}, {0x16C,0x16C,1}, 
  {0x16E,0x16E,1}, {0x170,0x170,1}, {0x172,0x172,1}, {0x174,0x174,1}, 
  {0x176,0x176,1}, {0x178,0x178,-121}, {0x179,0x179,1}, {0x17B,0x17B,1}, 
  {0x17D,0x17D,1}, {0x181,0x181,210}, {0x182,0x182,1}, {0x184,0x184,1}, 
  {0x186,0x186,206}, {0x187,0x187,1}, {0x189,0x18A,205}, {0x18B,0x18B,1}, 
  {0x18E,0x18E,79}, {0x18F,0x18F,202}, {0x190,0x190,203}, {0x191,0x191,1}, 
  {0x193,0x193,205}, {0x194,0x194,207}, {0x196,0x196,211}, {0x197,0x197,209}, 
  {0x198,0x198,1}, {0x19C,0x19C,211}, {0x19D,0x19D,213}, {0x19F,0x19F,214}, 
  {0x1A0,0x1A0,1}, {0x1A2,0x1A2,1}, {0x1A4,0x1A4,1}, {0x1A6,0x1A6,218}, 
  {0x1A7,0x1A7,1}, {0x1A9,0x1A9,218}, {0x1AC,0x1AC,1}, {0x1AE,0x1AE,218}, 
  {0x1AF,0x1AF,1}, {0x1B1,0x1B2,217}, {0x1B3,0x1B3,1}, {0x1B5,0x1B5,1}, 
  {0x1B7,0x1B7,219}, {0x1B8,0x1B8,1}, {0x1BC,0x1BC,1}, {0x1C4,0x1C4,2}, 
  {0x1C5,0x1C5,1}, {0x1C7,0x1C7,2}, {0x1C8,0x1C8,1}, {0x1CA,0x1CA,2}, 
  {0x1CB,0x1CB,1}, {0x1CD,0x1CD,1}, {0x1CF,0x1CF,1}, {0x1D1,0x1D1,1}, 
  {0x1D3,0x1D3,1}, {0x1D5,0x1D5,1}, {0x1D7,0x1D7,1}, {0x1D9,0x1D9,1}, 
  {0x1DB,0x1DB,1}, {0x1DE,0x1DE,1}, {0x1E0,0x1E0,1}, {0x1E2,0x1E2,1}, 
  {0x1E4,0x1E4,1}, {0x1E6,0x1E6,1}, {0x1E8,0x1E8,1}, {0x1EA,0x1EA,1}, 
  {0x1EC,0x1EC,1}, {0x1EE,0x1EE,1}, {0x1F1,0x1F1,2}, {0x1F2,0x1F2,1}, 
  {0x1F4,0x1F4,1}, {0x1F6,0x1F6,-97}, {0x1F7,0x1F7,-56}, {0x1F8,0x1F8,1}, 
  {0x1FA,0x1FA,1}, {0x1FC,0x1FC,1}, {0x1FE,0x1FE,1}, {0x200,0x200,1}, 
  {0x202,0x202,1}, {0x204,0x204,1}, {0x206,0x206,1}, {0x208,0x208,1}, 
  {0x20A,0x20A,1}, {0x20C,0x20C,1}, {0x20E,0x20E,1}, {0x210,0x210,1}, 
  {0x212,0x212,1}, {0x214,0x214,1}, {0x216,0x216,1}, {0x218,0x218,1}, 
  {0x21A,0x21A,1}, {0x21C,0x21C,1}, {0x21E,0x21E,1}, {0x220,0x220,-130}, 
  {0x222,0x222,1}, {0x224,0x224,1}, {0x226,0x226,1}, {0x228,0x228,1}, 
  {0x22A,0x22A,1}, {0x22C,0x22C,1}, {0x22E,0x22E,1}, {0x230,0x230,1}, 
  {0x232,0x232,1}, {0x23A,0x23A,10795}, {0x23B,0x23B,1}, {0x23D,0x23D,-163}, 
  {0x23E,0x23E,10792}, {0x241,0x241,1}, {0x243,0x243,-195}, {0x244,0x244,69}, 
  {0x245,0x245,71}, {0x246,0x246,1}, {0x248,0x248,1}, {0x24A,0x24A,1}, 
  {0x24C,0x24C,1}, {0x24E,0x24E,1}, {0x370,0x370,1}, {0x372,0x372,1}, 
  {0x376,0x376,1}, {0x37F,0x37F,116}, {0x386,0x386,38}, {0x388,0x38A,37}, 
  {0x38C,0x38C,64}, {0x38E,0x38F,63}, {0x391,0x3A1,32}, {0x3A3,0x3AB,32}, 
  {0x3CF,0x3CF,8}, {0x3D8,0x3D8,1}, {0x3DA,0x3DA,1}, {0x3DC,0x3DC,1}, 
  {0x3DE,0x3DE,1}, {0x3E0,0x3E0,1}, {0x3E2,0x3E2,1}, {0x3E4,0x3E4,1}, 
  {0x3E6,0x3E6,1}, {0x3E8,0x3E8,1}, {0x3EA,0x3EA,1}, {0x3EC,0x3EC,1}, 
  {0x3EE,0x3EE,1}, {0x3F4,0x3F4,-60}, {0x3F7,0x3F7,1}, {0x3F9,0x3F9,-7}, 
  {0x3FA,0x3FA,1}, {0x3FD,0x3FF,-130}, {0x400,0x40F,80}, {0x410,0x42F,32}, 
  {0x460,0x460,1}, {0x462,0x462,1}, {0x464,0x464,1}, {0x466,0x466,1}, 
  {0x468,0x468,1}, {0x46A,0x46A,1}, {0x46C,0x46C,1}, {0x46E,0x46E,1}, 
  {0x470,0x470,1}, {0x472,0x472,1}, {0x474,0x474,1}, {0x476,0x476,1}, 
  {0x478,0x478,1}, {0x47A,0x47A,1}, {0x47C,0x47C,1}, {0x47E,0x47E,1}, 
  {0x480,0x480,1}, {0x48A,0x48A,1}, {0x48C,0x48C,1}, {0x48E,0x48E,1}, 
  {0x490,0x490,1}, {0x492,0x492,1}, {0x494,0x494,1}, {0x496,0x496,1}, 
  {0x498,0x498,1}, {0x49A,0x49A,1}, {0x49C,0x49C,1}, {0x49E,0x49E,1}, 
  {0x4A0,0x4A0,1}, {0x4A2,0x4A2,1}, {0x4A4,0x4A4,1}, {0x4A6,0x4A6,1}, 
  {0x4A8,0x4A8,1}, {0x4AA,0x4AA,1}, {0x4AC,0x4AC,1}, {0x4AE,0x4AE,1}, 
  {0x4B0,0x4B0,1}, {0x4B2,0x4B2,1}, {0x4B4,0x4B4,1}, {0x4B6,0x4B6,1}, 
  {0x4B8,0x4B8,1}, {0x4BA,0x4BA,1}, {0x4BC,0x4BC,1}, {0x4BE,0x4BE,1}, 
  {0x4C0,0x4C0,15}, {0x4C1,0x4C1,1}, {0x4C3,0x4C3,1}, {0x4C5,0x4C5,1}, 
  {0x4C7,0x4C7,1}, {0x4C9,0x4C9,1}, {0x4CB,0x4CB,1}, {0x4CD,0x4CD,1}, 
  {0x4D0,0x4D0,1}, {0x4D2,0x4D2,1}, {0x4D4,0x4D4,1}, {0x4D6,0x4D6,1}, 
  {0x4D8,0x4D8,1}, {0x4DA,0x4DA,1}, {0x4DC,0x4DC,1}, {0x4DE,0x4DE,1}, 
  {0x4E0,0x4E0,1}, {0x4E2,0x4E2,1}, {0x4E4,0x4E4,1}, {0x4E6,0x4E6,1}, 
  {0x4E8,0x4E8,1}, {0x4EA,0x4EA,1}, {0x4EC,0x4EC,1}, {0x4EE,0x4EE,1}, 
  {0x4F0,0x4F0,1}, {0x4F2,0x4F2,1}, {0x4F4,0x4F4,1}, {0x4F6,0x4F6,1}, 
  {0x4F8,0x4F8,1}, {0x4FA,0x4FA,1}, {0x4FC,0x4FC,1}, {0x4FE,0x4FE,1}, 
  {0x500,0x500,1}, {0x502,0x502,1}, {0x504,0x504,1}, {0x506,0x506,1}, 
  {0x508,0x508,1}, {0x50A,0x50A,1}, {0x50C,0x50C,1}, {0x50E,0x50E,1}, 
  {0x510,0x510,1}, {0x512,0x512,1}, {0x514,0x514,1}, {0x516,0x516,1}, 
  {0x518,0x518,1}, {0x51A,0x51A,1}, {0x51C,0x51C,1}, {0x51E,0x51E,1}, 
  {0x520,0x520,1}, {0x522,0x522,1}, {0x524,0x524,1}, {0x526,0x526,1}, 
  {0x528,0x528,1}, {0x52A,0x52A,1}, {0x52C,0x52C,1}, {0x52E,0x52E,1}, 
  {0x531,0x556,48}, {0x10A0,0x10C5,7264}, {0x10C7,0x10C7,7264}, {0x10CD,0x10CD,7264}, 
  {0x13A0,0x13EF,38864}, {0x13F0,0x13F5,8}, {0x1C89,0x1C89,1}, {0x1C90,0x1CBA,-3008}, 
  {0x1CBD,0x1CBF,-3008}, {0x1E00,0x1E00,1}, {0x1E02,0x1E02,1}, {0x1E04,0x1E04,1}, 
  {0x1E06,0x1E06,1}, {0x1E08,0x1E08,1}, {0x1E0A,0x1E0A,1}, {0x1E0C,0x1E0C,1}, 
  {0x1E0E,0x1E0E,1}, {0x1E10,0x1E10,1}, {0x1E12,0x1E12,1}, {0x1E14,0x1E14,1}, 
  {0x1E16,0x1E16,1}, {0x1E18,0x1E18,1}, {0x1E1A,0x1E1A,1}, {0x1E1C,0x1E1C,1}, 
  {0x1E1E,0x1E1E,1}, {0x1E20,0x1E20,1}, {0x1E22,0x1E22,1}, {0x1E24,0x1E24,1}, 
  {0x1E26,0x1E26,1}, {0x1E28,0x1E28,1}, {0x1E2A,0x1E2A,1}, {0x1E2C,0x1E2C,1}, 
  {0x1E2E,0x1E2E,1}, {0x1E30,0x1E30,1}, {0x1E32,0x1E32,1}, {0x1E34,0x1E34,1}, 
  {0x1E36,0x1E36,1}, {0x1E38,0x1E38,1}, {0x1E3A,0x1E3A,1}, {0x1E3C,0x1E3C,1}, 
  {0x1E3E,0x1E3E,1}, {0x1E40,0x1E40,1}, {0x1E42,0x1E42,1}, {0x1E44,0x1E44,1}, 
  {0x1E46,0x1E46,1}, {0x1E48,0x1E48,1}, {0x1E4A,0x1E4A,1}, {0x1E4C,0x1E4C,1}, 
  {0x1E4E,0x1E4E,1}, {0x1E50,0x1E50,1}, {0x1E52,0x1E52,1}, {0x1E54,0x1E54,1}, 
  {0x1E56,0x1E56,1}, {0x1E58,0x1E58,1}, {0x1E5A,0x1E5A,1}, {0x1E5C,0x1E5C,1}, 
  {0x1E5E,0x1E5E,1}, {0x1E60,0x1E60,1}, {0x1E62,0x1E62,1}, {0x1E64,0x1E64,1}, 
  {0x1E66,0x1E66,1}, {0x1E68,0x1E68,1}, {0x1E6A,0x1E6A,1}, {0x1E6C,0x1E6C,1}, 
  {0x1E6E,0x1E6E,1}, {0x1E70,0x1E70,1}, {0x1E72,0x1E72,1}, {0x1E74,0x1E74,1}, 
  {0x1E76,0x1E76,1}, {0x1E78,0x1E78,1}, {0x1E7A,0x1E7A,1}, {0x1E7C,0x1E7C,1}, 
  {0x1E7E,0x1E7E,1}, {0x1E80,0x1E80,1}, {0x1E82,0x1E82,1}, {0x1E84,0x1E84,1}, 
  {0x1E86,0x1E86,1}, {0x1E88,0x1E88,1}, {0x1E8A,0x1E8A,1}, {0x1E8C,0x1E8C,1}, 
  {0x1E8E,0x1E8E,1}, {0x1E90,0x1E90,1}, {0x1E92,0x1E92,1}, {0x1E94,0x1E94,1}, 
  {0x1E9E,0x1E9E,-7615}, {0x1EA0,0x1EA0,1}, {0x1EA2,0x1EA2,1}, {0x1EA4,0x1EA4,1}, 
  {0x1EA6,0x1EA6,1}, {0x1EA8,0x1EA8,1}, {0x1EAA,0x1EAA,1}, {0x1EAC,0x1EAC,1}, 
  {0x1EAE,0x1EAE,1}, {0x1EB0,0x1EB0,1}, {0x1EB2,0x1EB2,1}, {0x1EB4,0x1EB4,1}, 
  {0x1EB6,0x1EB6,1}, {0x1EB8,0x1EB8,1}, {0x1EBA,0x1EBA,1}, {0x1EBC,0x1EBC,1}, 
  {0x1EBE,0x1EBE,1}, {0x1EC0,0x1EC0,1}, {0x1EC2,0x1EC2,1}, {0x1EC4,0x1EC4,1}, 
  {0x1EC6,0x1EC6,1}, {0x1EC8,0x1EC8,1}, {0x1ECA,0x1ECA,1}, {0x1ECC,0x1ECC,1}, 
  {0x1ECE,0x1ECE,1}, {0x1ED0,0x1ED0,1}, {0x1ED2,0x1ED2,1}, {0x1ED4,0x1ED4,1}, 
  {0x1ED6,0x1ED6,1}, {0x1ED8,0x1ED8,1}, {0x1EDA,0x1EDA,1}, {0x1EDC,0x1EDC,1}, 
  {0x1EDE,0x1EDE,1}, {0x1EE0,0x1EE0,1}, {0x1EE2,0x1EE2,1}, {0x1EE4,0x1EE4,1}, 
  {0x1EE6,0x1EE6,1}, {0x1EE8,0x1EE8,1}, {0x1EEA,0x1EEA,1}, {0x1EEC,0x1EEC,1}, 
  {0x1EEE,0x1EEE,1}, {0x1EF0,0x1EF0,1}, {0x1EF2,0x1EF2,1}, {0x1EF4,0x1EF4,1}, 
  {0x1EF6,0x1EF6,1}, {0x1EF8,0x1EF8,1}, {0x1EFA,0x1EFA,1}, {0x1EFC,0x1EFC,1}, 
  {0x1EFE,0x1EFE,1}, {0x1F08,0x1F0F,-8}, {0x1F18,0x1F1D,-8}, {0x1F28,0x1F2F,-8}, 
  {0x1F38,0x1F3F,-8}, {0x1F48,0x1F4D,-8}, {0x1F59,0x1F59,-8}, {0x1F5B,0x1F5B,-8}, 
  {0x1F5D,0x1F5D,-8}, {0x1F5F,0x1F5F,-8}, {0x1F68,0x1F6F,-8}, {0x1F88,0x1F8F,-8}, 
  {0x1F98,0x1F9F,-8}, {0x1FA8,0x1FAF,-8}, {0x1FB8,0x1FB9,-8}, {0x1FBA,0x1FBB,-74}, 
  {0x1FBC,0x1FBC,-9}, {0x1FC8,0x1FCB,-86}, {0x1FCC,0x1FCC,-9}, {0x1FD8,0x1FD9,-8}, 
  {0x1FDA,0x1FDB,-100}, {0x1FE8,0x1FE9,-8}, {0x1FEA,0x1FEB,-112}, {0x1FEC,0x1FEC,-7}, 
  {0x1FF8,0x1FF9,-128}, {0x1FFA,0x1FFB,-126}, {0x1FFC,0x1FFC,-9}, {0x2126,0x2126,-7517}, 
  {0x212A,0x212A,-8383}, {0x212B,0x212B,-8262}, {0x2132,0x2132,28}, {0x2160,0x216F,16}, 
  {0x2183,0x2183,1}, {0x24B6,0x24CF,26}, {0x2C00,0x2C2F,48}, {0x2C60,0x2C60,1}, 
  {0x2C62,0x2C62,-10743}, {0x2C63,0x2C63,-3814}, {0x2C64,0x2C64,-10727}, {0x2C67,0x2C67,1}, 
  {0x2C69,0x2C69,1}, {0x2C6B,0x2C6B,1}, {0x2C6D,0x2C6D,-10780}, {0x2C6E,0x2C6E,-10749}, 
  {0x2C6F,0x2C6F,-10783}, {0x2C70,0x2C70,-10782}, {0x2C72,0x2C72,1}, {0x2C75,0x2C75,1}, 
  {0x2C7E,0x2C7F,-10815}, {0x2C80,0x2C80,1}, {0x2C82,0x2C82,1}, {0x2C84,0x2C84,1}, 
  {0x2C86,0x2C86,1}, {0x2C88,0x2C88,1}, {0x2C8A,0x2C8A,1}, {0x2C8C,0x2C8C,1}, 
  {0x2C8E,0x2C8E,1}, {0x2C90,0x2C90,1}, {0x2C92,0x2C92,1}, {0x2C94,0x2C94,1}, 
  {0x2C96,0x2C96,1}, {0x2C98,0x2C98,1}, {0x2C9A,0x2C9A,1}, {0x2C9C,0x2C9C,1}, 
  {0x2C9E,0x2C9E,1}, {0x2CA0,0x2CA0,1}, {0x2CA2,0x2CA2,1}, {0x2CA4,0x2CA4,1}, 
  {0x2CA6,0x2CA6,1}, {0x2CA8,0x2CA8,1}, {0x2CAA,0x2CAA,1}, {0x2CAC,0x2CAC,1}, 
  {0x2CAE,0x2CAE,1}, {0x2CB0,0x2CB0,1}, {0x2CB2,0x2CB2,1}, {0x2CB4,0x2CB4,1}, 
  {0x2CB6,0x2CB6,1}, {0x2CB8,0x2CB8,1}, {0x2CBA,0x2CBA,1}, {0x2CBC,0x2CBC,1}, 
  {0x2CBE,0x2CBE,1}, {0x2CC0,0x2CC0,1}, {0x2CC2,0x2CC2,1}, {0x2CC4,0x2CC4,1}, 
  {0x2CC6,0x2CC6,1}, {0x2CC8,0x2CC8,1}, {0x2CCA,0x2CCA,1}, {0x2CCC,0x2CCC,1}, 
  {0x2CCE,0x2CCE,1}, {0x2CD0,0x2CD0,1}, {0x2CD2,0x2CD2,1}, {0x2CD4,0x2CD4,1}, 
  {0x2CD6,0x2CD6,1}, {0x2CD8,0x2CD8,1}, {0x2CDA,0x2CDA,1}, {0x2CDC,0x2CDC,1}, 
  {0x2CDE,0x2CDE,1}, {0x2CE0,0x2CE0,1}, {0x2CE2,0x2CE2,1}, {0x2CEB,0x2CEB,1}, 
  {0x2CED,0x2CED,1}, {0x2CF2,0x2CF2,1}, {0xA640,0xA640,1}, {0xA642,0xA642,1}, 
  {0xA644,0xA644,1}, {0xA646,0xA646,1}, {0xA648,0xA648,1}, {0xA64A,0xA64A,1}, 
  {0xA64C,0xA64C,1}, {0xA64E,0xA64E,1}, {0xA650,0xA650,1}, {0xA652,0xA652,1}, 
  {0xA654,0xA654,1}, {0xA656,0xA656,1}, {0xA658,0xA658,1}, {0xA65A,0xA65A,1}, 
  {0xA65C,0xA65C,1}, {0xA65E,0xA65E,1}, {0xA660,0xA660,1}, {0xA662,0xA662,1}, 
  {0xA664,0xA664,1}, {0xA666,0xA666,1}, {0xA668,0xA668,1}, {0xA66A,0xA66A,1}, 
  {0xA66C,0xA66C,1}, {0xA680,0xA680,1}, {0xA682,0xA682,1}, {0xA684,0xA684,1}, 
  {0xA686,0xA686,1}, {0xA688,0xA688,1}, {0xA68A,0xA68A,1}, {0xA68C,0xA68C,1}, 
  {0xA68E,0xA68E,1}, {0xA690,0xA690,1}, {0xA692,0xA692,1}, {0xA694,0xA694,1}, 
  {0xA696,0xA696,1}, {0xA698,0xA698,1}, {0xA69A,0xA69A,1}, {0xA722,0xA722,1}, 
  {0xA724,0xA724,1}, {0xA726,0xA726,1}, {0xA728,0xA728,1}, {0xA72A,0xA72A,1}, 
  {0xA72C,0xA72C,1}, {0xA72E,0xA72E,1}, {0xA732,0xA732,1}, {0xA734,0xA734,1}, 
  {0xA736,0xA736,1}, {0xA738,0xA738,1}, {0xA73A,0xA73A,1}, {0xA73C,0xA73C,1}, 
  {0xA73E,0xA73E,1}, {0xA740,0xA740,1}, {0xA742,0xA742,1}, {0xA744,0xA744,1}, 
  {0xA746,0xA746,1}, {0xA748,0xA748,1}, {0xA74A,0xA74A,1}, {0xA74C,0xA74C,1}, 
  {0xA74E,0xA74E,1}, {0xA750,0xA750,1}, {0xA752,0xA752,1}, {0xA754,0xA754,1}, 
  {0xA756,0xA756,1}, {0xA758,0xA758,1}, {0xA75A,0xA75A,1}, {0xA75C,0xA75C,1}, 
  {0xA75E,0xA75E,1}, {0xA760,0xA760,1}, {0xA762,0xA762,1}, {0xA764,0xA764,1}, 
  {0xA766,0xA766,1}, {0xA768,0xA768,1}, {0xA76A,0xA76A,1}, {0xA76C,0xA76C,1}, 
  {0xA76E,0xA76E,1}, {0xA779,0xA779,1}, {0xA77B,0xA77B,1}, {0xA77D,0xA77D,-35332}, 
  {0xA77E,0xA77E,1}, {0xA780,0xA780,1}, {0xA782,0xA782,1}, {0xA784,0xA784,1}, 
  {0xA786,0xA786,1}, {0xA78B,0xA78B,1}, {0xA78D,0xA78D,-42280}, {0xA790,0xA790,1}, 
  {0xA792,0xA792,1}, {0xA796,0xA796,1}, {0xA798,0xA798,1}, {0xA79A,0xA79A,1}, 
  {0xA79C,0xA79C,1}, {0xA79E,0xA79E,1}, {0xA7A0,0xA7A0,1}, {0xA7A2,0xA7A2,1}, 
  {0xA7A4,0xA7A4,1}, {0xA7A6,0xA7A6,1}, {0xA7A8,0xA7A8,1}, {0xA7AA,0xA7AA,-42308}, 
  {0xA7AB,0xA7AB,-42319}, {0xA7AC,0xA7AC,-42315}, {0xA7AD,0xA7AD,-42305}, {0xA7AE,0xA7AE,-42308}, 
  {0xA7B0,0xA7B0,-42258}, {0xA7B1,0xA7B1,-42282}, {0xA7B2,0xA7B2,-42261}, {0xA7B3,0xA7B3,928}, 
  {0xA7B4,0xA7B4,1}, {0xA7B6,0xA7B6,1}, {0xA7B8,0xA7B8,1}, {0xA7BA,0xA7BA,1}, 
  {0xA7BC,0xA7BC,1}, {0xA7BE,0xA7BE,1}, {0xA7C0,0xA7C0,1}, {0xA7C2,0xA7C2,1}, 
  {0xA7C4,0xA7C4,-48}, {0xA7C5,0xA7C5,-42307}, {0xA7C6,0xA7C6,-35384}, {0xA7C7,0xA7C7,1}, 
  {0xA7C9,0xA7C9,1}, {0xA7CB,0xA7CB,-42343}, {0xA7CC,0xA7CC,1}, {0xA7CE,0xA7CE,1}, 
  {0xA7D0,0xA7D0,1}, {0xA7D2,0xA7D2,1}, {0xA7D4,0xA7D4,1}, {0xA7D6,0xA7D6,1}, 
  {0xA7D8,0xA7D8,1}, {0xA7DA,0xA7DA,1}, {0xA7DC,0xA7DC,-42561}, {0xA7DD,0xA7DD,-42342}, 
  {0xA7E2,0xA7E2,-42342}, {0xA7F5,0xA7F5,1}, {0xAB6C,0xAB6D,-33}, {0xFF21,0xFF3A,32}, 
};

/* The Cased property's BMP ranges as flat pairs, sorted (2704 code points in 97 ranges); measured
 * from the same toolchain, the sigma rule's own neighbor check as its oracle. */
static const uint16_t wb_cased[] = {
  0x41, 0x5A, 0x61, 0x7A, 0xAA, 0xAA, 0xB5, 0xB5,
  0xBA, 0xBA, 0xC0, 0xD6, 0xD8, 0xF6, 0xF8, 0x1BA,
  0x1BC, 0x1BF, 0x1C4, 0x293, 0x296, 0x2AF, 0x370, 0x373,
  0x376, 0x377, 0x37B, 0x37D, 0x37F, 0x37F, 0x386, 0x386,
  0x388, 0x38A, 0x38C, 0x38C, 0x38E, 0x3A1, 0x3A3, 0x3F5,
  0x3F7, 0x481, 0x48A, 0x52F, 0x531, 0x556, 0x560, 0x588,
  0x10A0, 0x10C5, 0x10C7, 0x10C7, 0x10CD, 0x10CD, 0x10D0, 0x10FA,
  0x10FD, 0x10FF, 0x13A0, 0x13F5, 0x13F8, 0x13FD, 0x1C80, 0x1C8A,
  0x1C90, 0x1CBA, 0x1CBD, 0x1CBF, 0x1D00, 0x1D2B, 0x1D6B, 0x1D77,
  0x1D79, 0x1D9A, 0x1E00, 0x1F15, 0x1F18, 0x1F1D, 0x1F20, 0x1F45,
  0x1F48, 0x1F4D, 0x1F50, 0x1F57, 0x1F59, 0x1F59, 0x1F5B, 0x1F5B,
  0x1F5D, 0x1F5D, 0x1F5F, 0x1F7D, 0x1F80, 0x1FB4, 0x1FB6, 0x1FBC,
  0x1FBE, 0x1FBE, 0x1FC2, 0x1FC4, 0x1FC6, 0x1FCC, 0x1FD0, 0x1FD3,
  0x1FD6, 0x1FDB, 0x1FE0, 0x1FEC, 0x1FF2, 0x1FF4, 0x1FF6, 0x1FFC,
  0x2102, 0x2102, 0x2107, 0x2107, 0x210A, 0x2113, 0x2115, 0x2115,
  0x2119, 0x211D, 0x2124, 0x2124, 0x2126, 0x2126, 0x2128, 0x2128,
  0x212A, 0x212D, 0x212F, 0x2134, 0x2139, 0x2139, 0x213C, 0x213F,
  0x2145, 0x2149, 0x214E, 0x214E, 0x2160, 0x217F, 0x2183, 0x2184,
  0x24B6, 0x24E9, 0x2C00, 0x2C7B, 0x2C7E, 0x2CE4, 0x2CEB, 0x2CEE,
  0x2CF2, 0x2CF3, 0x2D00, 0x2D25, 0x2D27, 0x2D27, 0x2D2D, 0x2D2D,
  0xA640, 0xA66D, 0xA680, 0xA69B, 0xA722, 0xA76F, 0xA771, 0xA787,
  0xA78B, 0xA78E, 0xA790, 0xA7DD, 0xA7E2, 0xA7E2, 0xA7F5, 0xA7F6,
  0xA7FA, 0xA7FA, 0xAB30, 0xAB5A, 0xAB60, 0xAB68, 0xAB6C, 0xAB6D,
  0xAB70, 0xABBF, 0xFB00, 0xFB06, 0xFB13, 0xFB17, 0xFF21, 0xFF3A,
  0xFF41, 0xFF5A,
};

/* The Case_Ignorable property's BMP ranges as flat pairs, sorted (1541 code points in 289
 * ranges); the same measurement. */
static const uint16_t wb_case_ignorable[] = {
  0x27, 0x27, 0x2E, 0x2E, 0x3A, 0x3A, 0x5E, 0x5E,
  0x60, 0x60, 0xA8, 0xA8, 0xAD, 0xAD, 0xAF, 0xAF,
  0xB4, 0xB4, 0xB7, 0xB8, 0x2B0, 0x36F, 0x374, 0x375,
  0x37A, 0x37A, 0x384, 0x385, 0x387, 0x387, 0x483, 0x489,
  0x558, 0x559, 0x55F, 0x55F, 0x58B, 0x58C, 0x591, 0x5BD,
  0x5BF, 0x5BF, 0x5C1, 0x5C2, 0x5C4, 0x5C5, 0x5C7, 0x5C9,
  0x5F4, 0x5F4, 0x600, 0x605, 0x610, 0x61A, 0x61C, 0x61C,
  0x640, 0x640, 0x64B, 0x65F, 0x670, 0x670, 0x6D6, 0x6DD,
  0x6DF, 0x6E8, 0x6EA, 0x6ED, 0x70F, 0x70F, 0x711, 0x711,
  0x730, 0x74A, 0x7A6, 0x7B0, 0x7EB, 0x7F5, 0x7FA, 0x7FA,
  0x7FD, 0x7FD, 0x816, 0x82D, 0x859, 0x85B, 0x888, 0x888,
  0x890, 0x891, 0x897, 0x89F, 0x8C9, 0x902, 0x93A, 0x93A,
  0x93C, 0x93C, 0x941, 0x948, 0x94D, 0x94D, 0x951, 0x957,
  0x962, 0x963, 0x971, 0x971, 0x981, 0x981, 0x9BC, 0x9BC,
  0x9C1, 0x9C4, 0x9CD, 0x9CD, 0x9E2, 0x9E3, 0x9FE, 0x9FE,
  0xA01, 0xA02, 0xA3C, 0xA3C, 0xA41, 0xA42, 0xA47, 0xA48,
  0xA4B, 0xA4D, 0xA51, 0xA51, 0xA70, 0xA71, 0xA75, 0xA75,
  0xA81, 0xA82, 0xABC, 0xABC, 0xAC1, 0xAC5, 0xAC7, 0xAC8,
  0xACD, 0xACD, 0xAE2, 0xAE3, 0xAFA, 0xAFF, 0xB01, 0xB01,
  0xB3C, 0xB3C, 0xB3F, 0xB3F, 0xB41, 0xB44, 0xB4D, 0xB4D,
  0xB53, 0xB56, 0xB62, 0xB63, 0xB82, 0xB82, 0xBC0, 0xBC0,
  0xBCD, 0xBCD, 0xC00, 0xC00, 0xC04, 0xC04, 0xC3C, 0xC3C,
  0xC3E, 0xC40, 0xC46, 0xC48, 0xC4A, 0xC4D, 0xC55, 0xC56,
  0xC62, 0xC63, 0xC81, 0xC81, 0xCBC, 0xCBC, 0xCBF, 0xCBF,
  0xCC6, 0xCC6, 0xCCC, 0xCCD, 0xCE2, 0xCE3, 0xD00, 0xD01,
  0xD3B, 0xD3C, 0xD41, 0xD44, 0xD4D, 0xD4D, 0xD62, 0xD63,
  0xD81, 0xD81, 0xDCA, 0xDCA, 0xDD2, 0xDD4, 0xDD6, 0xDD6,
  0xE31, 0xE31, 0xE34, 0xE3A, 0xE46, 0xE4E, 0xEB1, 0xEB1,
  0xEB4, 0xEBC, 0xEC6, 0xEC6, 0xEC8, 0xECE, 0xF18, 0xF19,
  0xF35, 0xF35, 0xF37, 0xF37, 0xF39, 0xF39, 0xF71, 0xF7E,
  0xF80, 0xF84, 0xF86, 0xF87, 0xF8D, 0xF97, 0xF99, 0xFBC,
  0xFC6, 0xFC6, 0x102D, 0x1030, 0x1032, 0x1037, 0x1039, 0x103A,
  0x103D, 0x103E, 0x1058, 0x1059, 0x105E, 0x1060, 0x1071, 0x1074,
  0x1082, 0x1082, 0x1085, 0x1086, 0x108D, 0x108D, 0x109D, 0x109D,
  0x10FC, 0x10FC, 0x135D, 0x135F, 0x1712, 0x1714, 0x1732, 0x1733,
  0x1752, 0x1753, 0x1772, 0x1773, 0x17B4, 0x17B5, 0x17B7, 0x17BD,
  0x17C6, 0x17C6, 0x17C9, 0x17D3, 0x17D7, 0x17D7, 0x17DD, 0x17DD,
  0x180B, 0x180F, 0x1843, 0x1843, 0x1885, 0x1886, 0x18A9, 0x18A9,
  0x1920, 0x1922, 0x1927, 0x1928, 0x1932, 0x1932, 0x1939, 0x193B,
  0x1A17, 0x1A18, 0x1A1B, 0x1A1B, 0x1A56, 0x1A56, 0x1A58, 0x1A5E,
  0x1A60, 0x1A60, 0x1A62, 0x1A62, 0x1A65, 0x1A6C, 0x1A73, 0x1A7C,
  0x1A7F, 0x1A7F, 0x1AA7, 0x1AA7, 0x1AB0, 0x1AF0, 0x1B00, 0x1B03,
  0x1B34, 0x1B34, 0x1B36, 0x1B3A, 0x1B3C, 0x1B3C, 0x1B42, 0x1B42,
  0x1B6B, 0x1B73, 0x1B80, 0x1B81, 0x1BA2, 0x1BA5, 0x1BA8, 0x1BA9,
  0x1BAB, 0x1BAD, 0x1BE6, 0x1BE6, 0x1BE8, 0x1BE9, 0x1BED, 0x1BED,
  0x1BEF, 0x1BF1, 0x1C2C, 0x1C33, 0x1C36, 0x1C37, 0x1C78, 0x1C7D,
  0x1CD0, 0x1CD2, 0x1CD4, 0x1CE0, 0x1CE2, 0x1CE8, 0x1CED, 0x1CED,
  0x1CF4, 0x1CF4, 0x1CF8, 0x1CF9, 0x1D2C, 0x1D6A, 0x1D78, 0x1D78,
  0x1D9B, 0x1DFF, 0x1FBD, 0x1FBD, 0x1FBF, 0x1FC1, 0x1FCD, 0x1FCF,
  0x1FDD, 0x1FDF, 0x1FED, 0x1FEF, 0x1FFD, 0x1FFE, 0x200B, 0x200F,
  0x2018, 0x2019, 0x2024, 0x2024, 0x2027, 0x2027, 0x202A, 0x202E,
  0x2060, 0x2064, 0x2066, 0x206F, 0x2071, 0x2071, 0x207F, 0x207F,
  0x208F, 0x209F, 0x20D0, 0x20F0, 0x2C7C, 0x2C7D, 0x2CEF, 0x2CF1,
  0x2D6F, 0x2D6F, 0x2D7F, 0x2D7F, 0x2DE0, 0x2DFF, 0x2E2F, 0x2E2F,
  0x3005, 0x3005, 0x302A, 0x302D, 0x3031, 0x3035, 0x303B, 0x303B,
  0x3099, 0x309E, 0x30FC, 0x30FE, 0xA015, 0xA015, 0xA4F8, 0xA4FD,
  0xA60C, 0xA60C, 0xA66F, 0xA672, 0xA674, 0xA67D, 0xA67F, 0xA67F,
  0xA69C, 0xA69F, 0xA6F0, 0xA6F1, 0xA700, 0xA721, 0xA770, 0xA770,
  0xA788, 0xA78A, 0xA7F1, 0xA7F4, 0xA7F8, 0xA7F9, 0xA802, 0xA802,
  0xA806, 0xA806, 0xA80B, 0xA80B, 0xA825, 0xA826, 0xA82C, 0xA82C,
  0xA8C4, 0xA8C5, 0xA8E0, 0xA8F1, 0xA8FF, 0xA8FF, 0xA926, 0xA92D,
  0xA947, 0xA951, 0xA980, 0xA982, 0xA9B3, 0xA9B3, 0xA9B6, 0xA9B9,
  0xA9BC, 0xA9BD, 0xA9CF, 0xA9CF, 0xA9E5, 0xA9E6, 0xAA29, 0xAA2E,
  0xAA31, 0xAA32, 0xAA35, 0xAA36, 0xAA43, 0xAA43, 0xAA4C, 0xAA4C,
  0xAA70, 0xAA70, 0xAA7C, 0xAA7C, 0xAAB0, 0xAAB0, 0xAAB2, 0xAAB4,
  0xAAB7, 0xAAB8, 0xAABE, 0xAABF, 0xAAC1, 0xAAC1, 0xAADD, 0xAADD,
  0xAAEC, 0xAAED, 0xAAF3, 0xAAF4, 0xAAF6, 0xAAF6, 0xAB5B, 0xAB5F,
  0xAB69, 0xAB6B, 0xABE5, 0xABE5, 0xABE8, 0xABE8, 0xABED, 0xABED,
  0xFB1E, 0xFB1E, 0xFBB2, 0xFBC2, 0xFE00, 0xFE0F, 0xFE13, 0xFE13,
  0xFE20, 0xFE2F, 0xFE52, 0xFE52, 0xFE55, 0xFE55, 0xFEFF, 0xFEFF,
  0xFF07, 0xFF07, 0xFF0E, 0xFF0E, 0xFF1A, 0xFF1A, 0xFF3E, 0xFF3E,
  0xFF40, 0xFF40, 0xFF70, 0xFF70, 0xFF9E, 0xFF9F, 0xFFE3, 0xFFE3,
  0xFFF9, 0xFFFB,
};


/* Whether a code point lies in a sorted flat pair table of ranges: {from0, to0, from1, ...}. */
static int in_ranges(const uint16_t *ranges, size_t count, uint32_t cp) {
  size_t lo = 0, hi = count / 2;
  while (lo < hi) {
    size_t mid = (lo + hi) / 2;
    if (cp < ranges[2 * mid]) hi = mid;
    else if (cp > ranges[2 * mid + 1]) lo = mid + 1;
    else return 1;
  }
  return 0;
}

static int cp_is_cased(uint32_t cp) {
  return in_ranges(wb_cased, sizeof wb_cased / sizeof *wb_cased, cp);
}

static int cp_is_case_ignorable(uint32_t cp) {
  return in_ranges(wb_case_ignorable, sizeof wb_case_ignorable / sizeof *wb_case_ignorable, cp);
}

/* The run of the mapping table that holds 'cp', or 0 when the code point lowercases to itself. */
static int lwr_of(uint32_t cp, uint32_t *out_cp) {
  size_t lo = 0, hi = sizeof wb_lwr_runs / sizeof *wb_lwr_runs;
  while (lo < hi) {
    size_t mid = (lo + hi) / 2;
    const wb_lwr_run *r = &wb_lwr_runs[mid];
    if (cp < r->from) hi = mid;
    else if (cp > r->to) lo = mid + 1;
    else {
      *out_cp = (uint32_t)((int64_t)cp + r->delta);
      return 1;
    }
  }
  return 0;
}

/* Decodes the UTF-8 sequence at 'at' of 's' (of 'n' bytes) into *cp and its length in *adv: 0 when
 * the bytes are not a well-formed sequence -- overlong forms, surrogates and past U+10FFFF are not
 * UTF-8, and a Bench String's never are (wb run's own check reads a name as a &str). */
static int utf8_seq(const char *s, size_t n, size_t at, uint32_t *cp, size_t *adv) {
  uint8_t b0 = (uint8_t)s[at];
  uint32_t v;
  size_t need, i;
  if (b0 == 0) return 0; /* the NUL is not part of a name */
  if (b0 < 0x80u) {
    *cp = b0;
    *adv = 1;
    return 1;
  }
  if (b0 >= 0xc2u && b0 <= 0xdfu) {
    v = b0 & 0x1fu;
    need = 1;
  } else if (b0 >= 0xe0u && b0 <= 0xefu) {
    v = b0 & 0x0fu;
    need = 2;
  } else if (b0 >= 0xf0u && b0 <= 0xf4u) {
    v = b0 & 0x07u;
    need = 3;
  } else {
    return 0;
  }
  if (at + need >= n) return 0; /* the sequence is cut short */
  for (i = 1; i <= need; i++) {
    uint8_t b = (uint8_t)s[at + i];
    if ((b & 0xc0u) != 0x80u) return 0;
    v = (v << 6) | (b & 0x3fu);
  }
  if (need == 1 && v < 0x80u) return 0; /* overlong */
  /* overlong, or a surrogate: neither is UTF-8 */
  if (need == 2 && (v < 0x800u || (v >= 0xd800u && v <= 0xdfffu))) return 0;
  if (v < 0x10000u && need == 3) return 0; /* overlong */
  if (v > 0x10ffffu) return 0;
  *cp = v;
  *adv = need + 1;
  return 1;
}

/* Appends 'cp' as UTF-8 at the end of 'out' (of 'cap' bytes, *len the length): 0 when it fits. */
static int put_cp(char *out, size_t cap, size_t *len, uint32_t cp) {
  uint8_t seq[4];
  size_t n = 0, i;
  if (cp < 0x80u) {
    seq[n++] = (uint8_t)cp;
  } else if (cp < 0x800u) {
    seq[n++] = (uint8_t)(0xc0u | (cp >> 6));
    seq[n++] = (uint8_t)(0x80u | (cp & 0x3fu));
  } else if (cp < 0x10000u) {
    seq[n++] = (uint8_t)(0xe0u | (cp >> 12));
    seq[n++] = (uint8_t)(0x80u | ((cp >> 6) & 0x3fu));
    seq[n++] = (uint8_t)(0x80u | (cp & 0x3fu));
  } else {
    seq[n++] = (uint8_t)(0xf0u | (cp >> 18));
    seq[n++] = (uint8_t)(0x80u | ((cp >> 12) & 0x3fu));
    seq[n++] = (uint8_t)(0x80u | ((cp >> 6) & 0x3fu));
    seq[n++] = (uint8_t)(0x80u | (cp & 0x3fu));
  }
  if (*len + n >= cap) return 1;
  for (i = 0; i < n; i++) out[(*len)++] = (char)seq[i];
  return 0;
}

/* 'name' folded to the case wb run's save numbering folds names with: the BMP's measured mapping
 * above, the one two-character lowercase (U+0130), and the Greek sigma's context rule -- 'Σ'
 * becomes 'ς' only word-final, a Cased letter before it (Case_Ignorable ones skipped) and no Cased
 * letter after (the same rule Rust's str::to_lowercase applies, which is what wb run folds with).
 * The folded name is written to 'out' (of 'cap' bytes); 0 when it fits, 1 when it does not. A name
 * that is not well-formed UTF-8 is refused here too (1): the run's name check never lets one this
 * far, and a caller of the table alone gets the same answer. */
static int lower_name(const char *name, char *out, size_t cap) {
  size_t n = strlen(name), at = 0, len = 0;
  uint32_t last = 0; /* the last code point seen that is not Case_Ignorable; have_last says any */
  int have_last = 0;
  if (cap == 0) return n != 0;
  out[0] = 0;
  while (at < n) {
    uint32_t cp;
    size_t adv;
    if (!utf8_seq(name, n, at, &cp, &adv)) return 1;
    if (cp == 0x3a3u) {
      /* The sigma: final only when a Cased letter precedes it and none follows. The letter before
       * is 'last' as it stands; the sigma itself joins the chain only after this test. */
      uint32_t next = 0;
      size_t j = at + adv;
      int have_next = 0;
      int final_sigma;
      while (j < n) {
        uint32_t c2;
        size_t a2;
        if (!utf8_seq(name, n, j, &c2, &a2)) return 1;
        j += a2;
        if (!cp_is_case_ignorable(c2)) {
          next = c2;
          have_next = 1;
          break;
        }
      }
      final_sigma = have_last && cp_is_cased(last) && !(have_next && cp_is_cased(next));
      if (put_cp(out, cap, &len, final_sigma ? 0x3c2u : 0x3c3u)) return 1;
      at += adv;
      last = cp;
      have_last = 1;
      continue;
    }
    if (!cp_is_case_ignorable(cp)) {
      last = cp;
      have_last = 1;
    }
    if (cp == 0x130u) {
      /* The one BMP code point whose lowercase is two characters: 'i' and the combining dot. */
      if (put_cp(out, cap, &len, 0x69u) || put_cp(out, cap, &len, 0x307u)) return 1;
    } else {
      uint32_t low;
      if (!lwr_of(cp, &low)) low = cp;
      if (put_cp(out, cap, &len, low)) return 1;
    }
    at += adv;
  }
  out[len] = 0;
  return 0;
}

/* A name a file can have everywhere: no folder, no control character (Unicode Cc, as wb run's own
 * check reads it -- char::is_control), well-formed UTF-8, and an extension with a non-empty stem
 * ([host.save]; wb-core's name_problem, line for line). */
static int name_problem(const char *name) {
  const char *dot;
  size_t n = strlen(name), at = 0;
  if (strpbrk(name, "/\\") != NULL) return 1;
  while (at < n) {
    uint32_t cp;
    size_t adv;
    if (!utf8_seq(name, n, at, &cp, &adv)) return 1;
    if (cp <= 0x1fu || (cp >= 0x7fu && cp <= 0x9fu)) return 1; /* the Cc controls */
    at += adv;
  }
  dot = strrchr(name, '.');
  return !(dot != NULL && dot != name && dot[1] != '\0');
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
    cli->kept_len = len;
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
  /* [host.persist-size]: a document past the cap is not written, and the store keeps what it had.
   * The run gates this before asking (c/session.c); the platform refuses it too, so a caller of
   * the table alone gets the same answer -- a few lines of defense in depth. */
  if (len > WB_CLI_STORE_CAP) {
    fprintf(stderr,
            "the document is %zu bytes of JSON, past the cap of %zu: it is not written and the store keeps what it had\n",
            len, (size_t)WB_CLI_STORE_CAP);
    return 1;
  }
  /* Beside the file first, then in its place, as wb run --store writes: a crash between the
   * write and the rename leaves the store as it was. */
  temp = (char *)malloc(strlen(cli->store) + 6);
  if (temp == NULL) {
    fprintf(stderr, "cannot write the store '%s': out of memory\n", cli->store);
    return 1;
  }
  sprintf(temp, "%s.part", cli->store);
  /* The temp is made new (O_EXCL), so a symlink planted at its name is refused, never written
   * through, and a FIFO planted there answers EEXIST at once instead of hanging the write until a
   * reader appears (wb run's own write shares both hazards; the platform answers). A regular temp
   * of an earlier crash is replaced with a new file: unlink never follows a link, and the remake
   * is O_EXCL, so nothing is written through either way. Anything else planted there is refused
   * and left as it is. */
  fd = open(temp, O_WRONLY | O_CREAT | O_EXCL, 0666);
  if (fd < 0 && errno == EEXIST) {
    struct stat st;
    if (lstat(temp, &st) == 0 && S_ISREG(st.st_mode) && unlink(temp) == 0) {
      fd = open(temp, O_WRONLY | O_CREAT | O_EXCL, 0666);
    }
  }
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

/* Takes 'name' for this host's numbering: 1 when it is new (kept, folded to the case wb run folds
 * names with -- a folder that folds case holds one file for both), 0 when the host has written it
 * already, -1 out of memory. */
static int take_name(wb_cli *cli, const char *name) {
  char *low;
  uint32_t i;
  size_t cap = strlen(name) * 2 + 1; /* the folding grows a name at most half again (U+0130) */
  low = (char *)malloc(cap);
  if (low == NULL) return -1;
  if (lower_name(name, low, cap) != 0) {
    free(low);
    return -1;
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
