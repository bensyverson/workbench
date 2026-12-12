/* The canonical state hash in C: sha256 over the bytes bench_rt::binary writes for a state, read where
 * the state lies in the run's memory. The tables a program needs (bh_desc) are generated; this header
 * and hash.c are fixed. No allocation, no globals: the pending-work stack is the caller's. */
#ifndef BENCH_HASH_H
#define BENCH_HASH_H

#include <stddef.h>
#include <stdint.h>

/* What a node of the descriptor table is. A node is a place in a value: `off` is where its bytes start,
 * counted from the `at` of the enclosing value (a record's, a list item's, a box's contents). */
enum {
  BH_UNIT,   /* nothing */
  BH_INT,    /* w bytes at off, copied as they lie (the memory width is the encoded width) */
  BH_BOOL,   /* the low bit of the byte at off */
  BH_CHAR,   /* 4 bytes at off */
  BH_F64,    /* 8 bytes at off, every NaN folded to the quiet one */
  BH_F32,    /* 4 bytes at off, likewise */
  BH_ENUM,   /* the member index, w bytes at off, written as a LEB128; the n member names start at names[b] */
  BH_STR,    /* a pointer at off to [count][byte length][code points] then UTF-8: LEB128 length, the bytes */
  BH_BYTES,  /* a pointer at off to a list of u8: LEB128 length, the bytes (the same walk as BH_STR) */
  BH_SEQ,    /* n children, kids[a..a+n], each at the same `at`: a tuple, vector, unit */
  BH_RECORD, /* as BH_SEQ, and a record: its n field names start at names[off], in field order */
  BH_OPT,    /* presence byte at off, then child a at the same `at` */
  BH_UNION,  /* tag, w bytes at off; b cases; kids[a + tag] is the index of the case's list [1, the case's
                record node], and the b case names start at names[n]. A name's value (five cases named
                $int, $float, $string, $bool, $char, one field each) is written by its payload */
  BH_BOX,    /* a pointer at off to [count] then the contents at b: child a, with `at` the contents' */
  BH_LIST,   /* a pointer at off; items from n bytes into the block, b bytes apart, each child a (a set too) */
  BH_MAP,    /* a pointer at off; entries from n bytes in, b apart, each key kids[a] then value kids[a+1] */
  BH_INTX,   /* w bytes at off, n = 1 if signed, extended to 8 bytes: the integer of a name's value */
  BH_SET     /* as BH_LIST, a set: the hash walks it as a list; the JSON reader refuses a repeated member */
  /* BH_INT also carries its signed flag in n (the hash ignores it; the JSON reader ranges by it).
   * BH_INT, BH_F64 and BH_F32 name their range, if they have one, as a = 1 + an index into `ranges`.
   * BH_RECORD names its fields' defaults as b = 1 + an index into `defaults` (0: none). */
};

typedef struct {
  uint8_t kind;
  uint8_t w;
  uint16_t n;
  uint32_t off;
  uint32_t a;
  uint32_t b;
} bh_node;

/* A ranged number's bounds as f64 bits (the checker's `lo` and `hi`), and the range as the checker
 * shows it (an index into `names`). */
typedef struct {
  uint64_t lo;
  uint64_t hi;
  uint32_t show;
} bh_range;

/* One state type's table: static const, made by bench-export's desc.rs. `head` is "BNV", the format's
 * version and the type's schema, the bytes that open every canonical form. `sizes` is each node's value
 * size in memory, `tynames` each node's type as the checker shows it and `names` the field, case and
 * member names, for the JSON codec (c/json.c); the hash reads none of them. `derived` is per node: 0
 * when the node is not an `out <port> = <path>` field, else 1 + an index into `paths`, a pool of
 * absolute node indices — the field's path, each path ending in 0xFFFFFFFF, an empty path reading as
 * nothing. The JSON writer computes a derived field from its path (as bench-rt's `Rec::field` does);
 * the hash ignores both. `limits` is per node: a list's, set's or map's `max` plus one, 0 for no max.
 * `ranges` holds the ranged numbers' bounds. `defaults` holds each record's constant field defaults,
 * where the host could run them: per record a run of (field index, an index into `names` of the
 * default's JSON text) pairs ended by 0xFFFFFFFF, entered at the node's `b` - 1. The hash reads none
 * of these three. */
typedef struct {
  const bh_node *nodes;
  const uint32_t *kids;
  const uint8_t *head;
  uint32_t head_len;
  uint32_t root;
  const uint32_t *sizes;
  const uint32_t *tynames;
  const char *const *names;
  const uint32_t *derived;
  const uint32_t *paths;
  const uint32_t *limits;
  const bh_range *ranges;
  const uint32_t *defaults;
} bh_desc;

/* Pending work of the walk: the caller gives an array of these (a value nested d levels deep needs
 * about d of them; a chain whose link is its last field needs one). */
typedef struct {
  uint32_t node;
  uint32_t at;
  uint32_t i;
  uint32_t n;
  uint32_t base;
  uint32_t mode;
} bh_frame;

enum {
  BH_OK = 0,
  BH_BAD_MEMORY = 1, /* an address or block outside the memory */
  BH_BAD_VALUE = 2,  /* a null pointer, a tag past the cases */
  BH_STACK = 3       /* the frames ran out */
};

typedef struct {
  uint32_t h[8];
  uint64_t bytes;
  uint8_t buf[64];
  uint32_t used;
} bh_sha;

void bh_sha_init(bh_sha *s);
void bh_sha_update(bh_sha *s, const uint8_t *data, size_t n);
void bh_sha_final(bh_sha *s, uint8_t out[32]);

/* The sha256 of the canonical form of the value at address `at` of `mem` (`mem_len` bytes, addresses
 * as the run counts them), of the type `d` describes. Returns BH_OK and the digest, or the reason. */
int bh_state_hash(const bh_desc *d, const uint8_t *mem, uint32_t mem_len, uint32_t at, bh_frame *frames,
                  uint32_t cap, uint8_t out[32]);

#endif
