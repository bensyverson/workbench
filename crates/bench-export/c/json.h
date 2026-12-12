/* The JSON codec of a state type: read and write a value by its type (bench-rt's JSON forms).
 *
 * `bj_write` walks a descriptor table (c/hash.h) over the interpreter's memory and writes the value's
 * JSON in bench-rt's form: bench_rt::json::val_to_json over wb_base::json::canonical, so i64/u64 are
 * strings of digits past 2^53, floats are numbers with "nan"/"inf"/"-inf" for the non-finite, a union
 * is its case name with its fields, a record its field names, a map an array of [key, value] pairs,
 * and object keys sort by UTF-16 code unit. `bj_read` is the way back: it parses text (wb_base's strict
 * reader) and lays a value out in memory the C walker (c/hash.c) hashes as the value it came from.
 *
 * A refusal — bad text, a value that does not read as its type, a nest past the caller's bound — comes
 * back as a code and, for the text errors, the reason the Rust reader words it with (`$.lv: expected f64,
 * got "x"`, its path included) and the byte offset it stopped at. Nothing
 * here allocates except through the caller's allocator, holds no global state, and recurses no deeper
 * than the bound it is given. */
#ifndef BENCH_EXPORT_JSON_H
#define BENCH_EXPORT_JSON_H

#include "hash.h"

/* What a refusal is. BJ_BAD_TEXT carries the refusal's reason (the Rust reader's wording, or the
 * parse error's) and the byte offset; a value that parsed but does not read answers 0 for the offset.
 * BJ_STACK is a nest past the caller's bound; BJ_NO_MEM the allocator gave nothing; BJ_BAD_MEMORY a
 * pointer in the memory bj_write walks that does not name a value. */
enum {
  BJ_OK = 0,
  BJ_BAD_TEXT = 1,
  BJ_STACK = 2,
  BJ_NO_MEM = 3,
  BJ_BAD_MEMORY = 4
};

/* The deepest array or object nesting the codec accepts, wb_base::json::MAX_DEPTH. */
#define BJ_MAX_DEPTH 256u

/* Where bj_write sends its text: appends `n` bytes, returns 0 to continue or nonzero to stop. */
typedef int (*bj_sink)(void *ctx, const char *text, size_t n);

/* The arena bj_read builds a value in: takes `n` bytes (aligned to 8), returns a pointer or 0. */
typedef void *(*bj_alloc)(void *ctx, size_t n);

/* The value of the descriptor's root type as it lies at `at` in `mem` (of `mem_len` bytes), written in
 * bench-rt's JSON form. The value is held as a tree while it is written (objects sort their keys), so
 * `alloc` supplies that tree's memory and nothing here allocates otherwise. `max_depth` bounds nesting;
 * a nest past it is BJ_STACK. `err` receives the reason of a refusal (it may be 0). Returns BJ_OK or a
 * code above. */
int bj_write(const bh_desc *d, const uint8_t *mem, uint32_t mem_len, uint32_t at, uint32_t max_depth,
             bj_alloc alloc, void *actx, bj_sink sink, void *sctx, char *err, uint32_t err_len,
             uint32_t *err_off);

/* The value `text` (of `len` bytes) reads as, laid out in memory from `alloc`. On return `*out` names
 * the value's bytes and `*out_len` their length within the arena; `*root_at` is where the root value
 * lies (the address to hand the C walker). A refusal sets `*err_off` to the byte the text stopped at
 * (0 when the text parsed and the value did not read) and leaves `err` holding the reason; returns
 * BJ_OK or a code above. `max_depth` bounds nesting. */
int bj_read(const bh_desc *d, const char *text, size_t len, uint32_t max_depth, bj_alloc alloc, void *ctx,
            uint8_t **out, uint32_t *out_len, uint32_t *root_at, char *err, uint32_t err_len,
            uint32_t *err_off);

/* What a parsed text's root is (bj_parse's answer; the codec's value kinds, in their order). */
enum {
  BJ_ROOT_NULL = 0,
  BJ_ROOT_BOOL,
  BJ_ROOT_NUMBER,
  BJ_ROOT_STRING,
  BJ_ROOT_ARRAY,
  BJ_ROOT_OBJECT
};

/* The parse step bj_read runs first, without a type: `text` (`len` bytes) is parsed with the strict
 * reader and the root's kind answers in `*root_kind`, for a caller that must know a text is an
 * object (a store file, say) without a type to read it as. The tree is built in memory from
 * `alloc` (as bj_read's is: the caller owns it and frees it). A bad text answers BJ_BAD_TEXT with
 * the reason in `err` and the offset in `err_off`, as bj_read's text refusals do; nothing else is
 * refused, so a value that reads answers BJ_OK whatever its root. */
int bj_parse(const char *text, size_t len, uint32_t max_depth, bj_alloc alloc, void *ctx,
             uint32_t *root_kind, char *err, uint32_t err_len, uint32_t *err_off);

#endif
