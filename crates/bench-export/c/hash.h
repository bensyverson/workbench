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
  BH_ENUM,   /* the member index, w bytes at off, written as a LEB128 */
  BH_STR,    /* a pointer at off to [count][byte length][code points] then UTF-8: LEB128 length, the bytes */
  BH_BYTES,  /* a pointer at off to a list of u8: LEB128 length, the bytes (the same walk as BH_STR) */
  BH_SEQ,    /* n children, kids[a..a+n], each at the same `at`: a record, tuple, vector, unit */
  BH_OPT,    /* presence byte at off, then child a at the same `at` */
  BH_UNION,  /* tag, w bytes at off; b cases; kids[a + tag] is the index of the case's list [count, children...] */
  BH_BOX,    /* a pointer at off to [count] then the contents at b: child a, with `at` the contents' */
  BH_LIST,   /* a pointer at off; items from n bytes into the block, b bytes apart, each child a (a set too) */
  BH_MAP,    /* a pointer at off; entries from n bytes in, b apart, each key kids[a] then value kids[a+1] */
  BH_INTX    /* w bytes at off, n = 1 if signed, extended to 8 bytes: the integer of a name's value */
};

typedef struct {
  uint8_t kind;
  uint8_t w;
  uint16_t n;
  uint32_t off;
  uint32_t a;
  uint32_t b;
} bh_node;

/* One state type's table: static const, made by bench-export's desc.rs. `head` is "BNV", the format's
 * version and the type's schema, the bytes that open every canonical form. */
typedef struct {
  const bh_node *nodes;
  const uint32_t *kids;
  const uint8_t *head;
  uint32_t head_len;
  uint32_t root;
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
