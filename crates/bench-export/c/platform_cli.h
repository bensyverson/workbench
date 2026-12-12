/* platform_cli.h: what the CLI platform (platform_cli.c) holds. Shipped beside the export like
 * wb_cli.h; only platform_cli.c and a test that looks inside include it — wb_cli.h is the public
 * face, and struct wb_cli stays opaque there.
 *
 * THE ALLOCATION, all of it (the library hides none beyond this). wb_cli_new takes the wb_cli and
 * the two paths. wb_cli_file takes each blob's bytes and its entry, held by hash until wb_cli_free.
 * store_read takes the store file's text, kept until the next store call or wb_cli_free. The saves'
 * numbering takes each name it has written, lowercased, until wb_cli_free. store_read's JSON check
 * builds a tree in a buffer freed before the call answers. Every failure path frees what it took;
 * nothing else allocates, and no file-scope mutable object exists (the tests read the assembly). */
#ifndef WB_CLI_PLATFORM_H
#define WB_CLI_PLATFORM_H

#include <stddef.h>
#include <stdint.h>

#include "wb_cli.h"

/* The caps of bench/HOST.md [host.blob-cap]: one blob, and a record's blobs together. A file past
 * either is refused whole, with the size and the cap named (N028), and held nowhere. */
#define WB_CLI_BLOB_CAP ((int64_t)128 * 1024 * 1024)     /* 134217728 bytes */
#define WB_CLI_RECORD_CAP ((int64_t)256 * 1024 * 1024)   /* 268435456 bytes */

/* The cap of bench/HOST.md [host.persist-size]: a store document past it is not written, and the
 * store keeps what it had (the run gates it before asking; the platform refuses it too). */
#define WB_CLI_STORE_CAP ((size_t)64 * 1024)             /* 65536 bytes */

/* One blob held by hash: its 64 hex digits, its bytes and their length. */
typedef struct {
  char hash[65];
  uint8_t *bytes;
  int64_t size;
} wb_cli_blob;

struct wb_cli {
  wb_host host;          /* the table wb_cli_host answers; ctx is the wb_cli */
  char *store;           /* the store file's path, or NULL: nothing is kept */
  char *out;             /* the saves' folder, or NULL: every save is refused */
  char *store_owner;     /* the Program name the store first answered to (one store, one Program) */
  wb_cli_blob *blobs;    /* the blobs held, found by hash */
  uint32_t n_blobs, cap_blobs;
  int64_t blob_bytes;    /* what the distinct blobs weigh together, for the record's cap */
  char **taken;          /* the names saved so far, lowercased: the numbering skips them */
  uint32_t n_taken, cap_taken;
  uint8_t *kept;         /* the text store_read last answered, valid until the next store call */
  size_t kept_len, kept_cap; /* the length is the file's own, not one a 32-bit count can hold */
};

#endif
