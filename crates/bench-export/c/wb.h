/* wb.h: what every exported Bench Program shares. The status a call answers, a trap, a view of text,
 * the host table, the options of a run, and the host package's records (Blob, WallTime). The same text
 * in every export; each Program's own header includes it.
 *
 * THE LIFETIME RULE (the one place it is stated). Everything read from a run, that is every wb_text
 * (from <p>_text or <p>_String_text) and every handle (<p>_String, <p>_list_*) read out of a state, stays
 * valid until the next call that runs the Program: <p>_step, <p>_text, <p>_close. Copy what you keep
 * past one. The calls that do not run it leave every read intact: <p>_give_*, <p>_set_*, <p>_state,
 * <p>_builder, <p>_trap and the accessors. A <p>_State you copied is plain C and stays yours, but the
 * handles inside it are the run's, so they follow the same rule.
 *
 * THE ORDER RULE. Gives to one input are queued in the order made, and a step applies them in that order,
 * each seeing what the ones before it did (an act pressed twice in one step acts twice). An input
 * marked "Up to N a step" takes its first N; the rest wait, still in order, for the steps after. A
 * give is WB_REFUSED when the input's queue is full (256 waiting), and loses nothing.
 *
 * THE BUDGETS. Each call of <p>_step runs under 10,000,000 steps, 10,000,000 cells and a call depth of 372,
 * counted afresh every step. A step that passes one traps (WB_TRAP_STEPS, _CELLS, _DEPTH) and the run is over,
 * however small the Program's own limits on its data are: a Program that works over a big value does it in
 * slices across steps, and its own comment says where one step's work can pass a budget.
 *
 * Shipped as C source beside every export (crates/bench-export/c/wb.h): the declarations are fixed, the
 * functions behind them are the export's. Proven by the paper dogfood (project/2026-12-12-stage-4-paper-dogfood-findings.md). */
#ifndef WB_H
#define WB_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

/* What a call did. Every function of a Program's header that can fail answers one. Which functions
 * answer which: WB_BAD_CALL by any of them; WB_IDLE and WB_NOT_KEPT by <p>_step alone; WB_TOO_SMALL by
 * <p>_open alone; WB_REFUSED by <p>_give_*, <p>_set_* and <p>_adjust_* alone. */
typedef enum wb_status {
  WB_OK = 0,    /* The call did what it says. For a give: the input is queued for the next step. It says
                   nothing of what the Program makes of it (a Program may answer in its state: a
                   `problem`, a `said`). */
  WB_IDLE,      /* step: nothing was due, so no instant ran. Only a Program on a demand clock answers it,
                   when nothing was given or set; a Program on a tick or frame clock (csv, habits) never. */
  WB_TRAPPED,   /* The Program trapped. The run is over: <program>_trap says where, and only that and
                   <program>_close still work. */
  WB_REFUSED,   /* give or set: the value does not fit its port's type (a number out of its range, text
                   past its length, text that is not UTF-8, a file the input does not accept or the host
                   does not hold, a file over 128 MiB or one past 256 MiB for all a run is given).
                   Nothing changed. A rule of the Program itself (a duplicate name, a file past the size
                   the Program takes) is never a refusal: it is in the state. */
  WB_NOT_KEPT,  /* step: the instant ran, but the kept values (persist fields) were not written: the store
                   refused them, or they pass 64 KiB as JSON. The next step that changes one tries again. */
  WB_TOO_SMALL, /* open: the buffer is smaller than <PROGRAM>_MEMORY_MIN. *run is then NULL. */
  WB_BAD_CALL   /* Any function: the run cannot take this call. A null pointer, or a call after WB_TRAPPED
                   other than <program>_trap and <program>_close; or a step whose value input has no default and was
                   never set (wb-run's N023 stops its run the same way). */
} wb_status;

/* What stopped a Program: the language's trap names, in bench-rt's order. */
typedef enum wb_trap_kind {
  WB_TRAP_NONE = 0,
  WB_TRAP_INDEX,
  WB_TRAP_OVERFLOW,
  WB_TRAP_DIVISION_BY_ZERO,
  WB_TRAP_CONVERSION,
  WB_TRAP_CAPACITY,
  WB_TRAP_NEGATIVE_EXPONENT,
  WB_TRAP_STEPS,
  WB_TRAP_DEPTH,
  WB_TRAP_CELLS,
  WB_TRAP_NAME_TYPE,
  WB_TRAP_UNSET,
  WB_TRAP_MEMORY,  /* the run filled its buffer */
  WB_TRAP_INTERNAL /* not the Program's: a fault in the exported C (report it) */
} wb_trap_kind;

/* Where a Program trapped. Every string is static: it outlives the run. */
typedef struct wb_trap {
  wb_trap_kind kind;    /* WB_TRAP_NONE when the run has not trapped */
  const char *name;     /* the kind as the language names it: "index", "overflow", ... ("" for none) */
  const char *file;     /* the .bench file, as the export saw its path */
  uint32_t line;        /* 1 and up */
  uint32_t column;      /* 1 and up, in characters */
  const char *function; /* the Bench function the trap is in */
} wb_trap;

/* Text the run holds: UTF-8, `len` bytes, NOT ending in a NUL (print it with "%.*s", (int)len, utf8;
 * add your own newline). Valid as the lifetime rule at the top says. */
typedef struct wb_text {
  const char *utf8;
  size_t len;
} wb_text;

/* The host package's Blob: bytes the host holds and never changes, named by their sha256. */
typedef struct wb_Blob {
  int64_t size;   /* in bytes */
  char hash[65];  /* 64 lowercase hex digits and a NUL */
} wb_Blob;

/* The host package's WallTime: the wall clock and the person's zone. A Program that counts days reads
 * the zone's calendar day: day = floor((epochMs + offsetMinutes * 60000) / 86400000), the whole days
 * since 1970-01-01 (so 2026-12-12 is day 20799, whatever the hour or zone that shows 12 December).
 * wb_cli_now() gives the clock's reading, wb_cli_date() a chosen date. */
typedef struct wb_WallTime {
  int64_t epochMs;       /* milliseconds since 1970-01-01T00:00Z */
  int32_t offsetMinutes; /* the zone's offset from UTC, east positive (-300 is five hours behind) */
} wb_WallTime;

/* How the host answered a request (the outcome a Program's step receives). */
typedef enum wb_outcome {
  WB_DONE = 0,
  WB_NOT_OFFERED, /* refused: the host does not do this */
  WB_DECLINED,    /* refused: the person said no */
  WB_TOO_LARGE,   /* refused: past a limit of the host */
  WB_FAILED       /* tried and failed; the reason is written into `why` */
} wb_outcome;

/* A picture the host decodes or encodes (the host package's Picture): rows of pixels, top row first,
 * four bytes a pixel (red, green, blue, alpha, not premultiplied), width * height * 4 bytes. */
typedef struct wb_picture {
  uint32_t width, height;
  uint8_t *rgba; /* a block from malloc that whoever receives the picture frees (see the decode slot) */
} wb_picture;

/* The file formats `encode` writes (the host package's PictureFormat, in its order). */
typedef enum wb_picture_format { WB_PICTURE_PNG = 0, WB_PICTURE_JPEG } wb_picture_format;

/* Where a run writes text it streams (its record): appends `len` bytes; answers 0 to go on. */
typedef int (*wb_sink)(void *ctx, const char *text, size_t len);

/* What the Program asks of the world outside it, filled by the caller and passed to open. It must
 * outlive the run. A NULL function means the host does not offer that capability: the Program still
 * runs, as HOST.md says of a place without it. Every function gets `ctx` first. */
typedef struct wb_host {
  void *ctx;

  /* Blobs: the bytes of a File given to the Program. NULL: no File can be given. `hash` is 64 lowercase
   * hex digits and a NUL. blob_size answers the size in bytes, or -1 when the host holds no such blob.
   * blob_read copies `count` bytes from byte `from` into `to` and answers 0, or nonzero on failure. */
  int64_t (*blob_size)(void *ctx, const char *hash);
  int (*blob_read)(void *ctx, const char *hash, int64_t from, uint8_t *to, size_t count);

  /* The store: the Program's kept values (persist fields), one JSON object per Program, by field name,
   * in the form `wb run --store` reads and writes. NULL: nothing is kept.
   * store_read sets `json` to the object stored under `program` (len 0: nothing stored yet), which stays
   * valid until the host's next call, and answers 0; nonzero means the store cannot be read, and then
   * nothing is kept this run. store_write replaces the object stored under `program` and answers 0. */
  int (*store_read)(void *ctx, const char *program, wb_text *json);
  int (*store_write)(void *ctx, const char *program, const char *json, size_t len);

  /* Saves: a file the Program gives the person. NULL: every save is answered WB_NOT_OFFERED.
   * `name` has its extension and no folder; `media` is a media type. On WB_FAILED, write the reason
   * (UTF-8, at most `why_cap` bytes with its NUL) into `why`. */
  wb_outcome (*save)(void *ctx, const char *name, const char *media, const uint8_t *bytes, size_t len,
                     char *why, size_t why_cap);

  /* Pictures: PNG and JPEG by the content of the bytes (HOST.md [host.decode]). NULL: the Program's
   * request is answered .refused(.notOffered) (WB_NOT_OFFERED).
   * decode reads the file `bytes` (`len` of them) and, on WB_DONE, sets `out` to the picture with its
   * longer side at most `fit` (0 keeps the size), a JPEG turned by its EXIF orientation; `out->rgba` is
   * a block from malloc that the caller frees. WB_TOO_LARGE: past 67108864 pixels (2^26), or past the
   * blob cap (134217728 bytes, 128 MiB, of pixels — so a picture kept at its size holds at most 33554432
   * pixels). WB_FAILED: no PNG or JPEG the codec reads, the reason in `why`.
   * encode writes `picture` as a file of `format` (`quality` 1 to 100, JPEG only; JPEG keeps no alpha,
   * a clear pixel is written over black) and, on WB_DONE, sets `*out` to a malloc'd block of `*out_len`
   * bytes that the caller frees. WB_TOO_LARGE past 67108864 pixels (2^26); WB_FAILED when `rgba` is not
   * width * height * 4 bytes or the writer fails. Neither call keeps anything after it returns. */
  wb_outcome (*decode)(void *ctx, const uint8_t *bytes, size_t len, uint32_t fit, wb_picture *out,
                       char *why, size_t why_cap);
  wb_outcome (*encode)(void *ctx, const wb_picture *picture, wb_picture_format format, int quality,
                       uint8_t **out, size_t *out_len, char *why, size_t why_cap);
} wb_host;

/* Where a run says something in words that is no failure of a call: `code` is the diagnostic's own as `wb run`
 * prints it (N027: a kept value dropped for not reading as its field's type now; N028: a file refused for its
 * size) or the capability's name (`host.store`: kept values not read or not written), `message` the sentence.
 * Both are valid for the call only. */
typedef void (*wb_note)(void *ctx, const char *code, const char *message);

/* How a run starts. Pass NULL to open for all zero: seed 0, no record, no notes. */
typedef struct wb_options {
  uint32_t seed;     /* the seed of the Program's Rng */
  wb_sink record;    /* NULL, or where the run streams its record (a wb-run-record that `wb play
                        --replay` reads); the record is whole once close has returned. The run holds
                        the text of its inputs in its own buffer until then (about 100 bytes each, and
                        what an input's value takes) and 6 KiB to hash its state: give it room, or a
                        step traps WB_TRAP_MEMORY, and the record ends at the last step that committed,
                        with no stop (a replay has no buffer to fill). A saved file's outcome is an input too, and the run
                        also keeps each different file until close: a save costs its bytes rounded up to
                        a power of two, plus 1 to 2 KiB (a 3,000-byte file, about 5 KiB; on a small
                        device, a few tens of saves can fill the buffer). The same bytes saved again are
                        kept once. A Program that decodes or encodes pictures is recorded too: a
                        decoded picture's pixels, the pixels an Encode was given and the file it made are
                        kept the same way, each at its own size, until close (a 12 megapixel photo is 48
                        MB: a session of one open and one save holds about two of them, 100 MB, more in
                        the run's buffer than the same run with no record; measured, the README's
                        "The record"). The same picture or file is kept once. */
  void *record_ctx;  /* passed to `record` */
  wb_note note;      /* NULL, or where the run says what it dropped or refused */
  void *note_ctx;    /* passed to `note` */
  int buffer_zeroed; /* nonzero: the caller promises every byte of the buffer it hands to open is zero (from
                        `calloc` or `mmap`), so open clears only the run object and writes only what the
                        snapshot and `init` need, and a large buffer stays unmapped past what the run uses
                        (a 1 GiB clear takes 48 ms and makes all of it resident). Zero, or no options, clears
                        the whole buffer. Break the promise and the run is wrong, not just slow: the allocator
                        relies on zero past what it used, so a block it hands out holds the stale bytes. */
} wb_options;

#endif
