/* wb.h: what every exported Bench Program shares. The status a call answers, a trap, a view of text,
 * the host table, the options of a run, and the host package's records (Blob, WallTime). The same text
 * in every export; each Program's own header includes it.
 *
 * DRAFT (scripts/export-draft, 2026-12-12): hand-written, nothing implements it yet. */
#ifndef WB_H
#define WB_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

/* What a call did. Every function of a Program's header that can fail answers one. */
typedef enum wb_status {
  WB_OK = 0,    /* The call did what it says. */
  WB_IDLE,      /* step: nothing was due, so no instant ran (a Program on a demand clock with no input waiting). */
  WB_TRAPPED,   /* The Program trapped. The run is over: <program>_trap says where, and only that and
                   <program>_close still work. */
  WB_REFUSED,   /* give or set: the value does not fit its port (a number out of its range, text that is not
                   UTF-8, a file the input does not accept or the host does not hold). Nothing changed. */
  WB_NOT_KEPT,  /* step: the instant ran, but the kept values (persist fields) were not written: the store
                   refused them, or they pass 64 KiB as JSON. The next step that changes one tries again. */
  WB_TOO_SMALL, /* open: the buffer is smaller than <PROGRAM>_MEMORY_MIN. */
  WB_BAD_CALL   /* The run cannot take this call: a null pointer, or a call after WB_TRAPPED other than
                   <program>_trap and <program>_close. */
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

/* Text the run holds: UTF-8, `len` bytes, NOT ending in a NUL (print it with "%.*s", (int)len, utf8).
 * It stays valid until the next call that runs the Program (open, step, text) or close. */
typedef struct wb_text {
  const char *utf8;
  size_t len;
} wb_text;

/* The host package's Blob: bytes the host holds and never changes, named by their sha256. */
typedef struct wb_Blob {
  int64_t size;   /* in bytes */
  char hash[65];  /* 64 lowercase hex digits and a NUL */
} wb_Blob;

/* The host package's WallTime: the wall clock and the person's zone. */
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
} wb_host;

/* How a run starts. Pass NULL to open for all zero: seed 0, no record. */
typedef struct wb_options {
  uint32_t seed;     /* the seed of the Program's Rng */
  wb_sink record;    /* NULL, or where the run streams its record (a wb-run-record that `wb play
                        --replay` reads); the record is whole once close has returned */
  void *record_ctx;  /* passed to `record` */
} wb_options;

#endif
