/* The runtime under the emitted C: the linear memory, the run block, the scalar helpers whose
 * meaning is bench-lir's ops.rs, and the chunk allocator (bench-lir's Region::chunk). The emitter
 * writes the constants (DATA_BASE, the run block's offsets) in front of this file. */
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>

typedef uint32_t u32;
typedef uint64_t u64;
typedef int32_t i32;
typedef int64_t i64;

static inline u64 bits_of_f64(double d) { u64 b; memcpy(&b, &d, 8); return b; }
static inline double f64_of_bits(u64 b) { double d; memcpy(&d, &b, 8); return d; }
#define F64C(b) f64_of_bits(b)

/* ---- the child's channel to the parent: a failure the interpreter would call internal ---- */
static void send_all(const void *p, size_t n);
static void die_internal(const char *msg) {
  /* reply type 9, a length, the text; then stop: the parent reports an internal error */
  u32 hdr[2] = {9, (u32)strlen(msg)};
  send_all(hdr, 8);
  send_all(msg, strlen(msg));
  exit(3);
}

/* ---- memory: one block, zero until used, as bench-lir's Region ---- */
#define MLIMIT (1u << 30)
static uint8_t *M;
static u32 MLEN;

#ifdef BOUNDS
static inline void chk(u32 a, u32 n) {
  if (a < GUARD || (u64)a + n > MLEN) die_internal("an access outside memory");
}
#else
#define chk(a, n) ((void)0)
#endif

static inline u32 ld_u8(u32 a) { chk(a, 1); return M[a]; }
static inline u32 ld_s8(u32 a) { chk(a, 1); return (u32)(i32)(int8_t)M[a]; }
static inline u32 ld_u16(u32 a) { chk(a, 2); uint16_t v; memcpy(&v, M + a, 2); return v; }
static inline u32 ld_s16(u32 a) { chk(a, 2); int16_t v; memcpy(&v, M + a, 2); return (u32)(i32)v; }
static inline u32 ld_i32(u32 a) { chk(a, 4); u32 v; memcpy(&v, M + a, 4); return v; }
static inline u64 ld_i64(u32 a) { chk(a, 8); u64 v; memcpy(&v, M + a, 8); return v; }
static inline double ld_f64(u32 a) { chk(a, 8); double v; memcpy(&v, M + a, 8); return v; }
static inline void st_8(u32 a, u32 v) { chk(a, 1); M[a] = (uint8_t)v; }
static inline void st_16(u32 a, u32 v) { chk(a, 2); uint16_t x = (uint16_t)v; memcpy(M + a, &x, 2); }
static inline void st_i32(u32 a, u32 v) { chk(a, 4); memcpy(M + a, &v, 4); }
static inline void st_i64(u32 a, u64 v) { chk(a, 8); memcpy(M + a, &v, 8); }
static inline void st_f64(u32 a, double v) { chk(a, 8); memcpy(M + a, &v, 8); }
static inline void mem_copy(u32 d, u32 s, u32 n) { chk(d, n); chk(s, n); memmove(M + d, M + s, n); }
static inline void mem_fill(u32 d, u32 b, u32 n) { chk(d, n); memset(M + d, (int)(b & 0xff), n); }

/* ---- the chunk allocator: Region::chunk ---- */
#define MAX_CHUNKS 4096
static u32 CHUNK_AT[MAX_CHUNKS], CHUNK_LEN[MAX_CHUNKS];
static u32 NCHUNKS;

static u32 rt_chunk(u32 min) {
  u64 len = min > (64u << 10) ? min : (64u << 10);
  len = (len + 15) & ~(u64)15;
  u64 at = ((u64)MLEN + 15) & ~(u64)15;
  u64 end = at + len;
  if (end > MLIMIT || NCHUNKS >= MAX_CHUNKS) die_internal("the region is out of memory");
  MLEN = (u32)end; /* the bytes between are zero: the memory is cleared at each run's start */
  CHUNK_AT[NCHUNKS] = (u32)at;
  CHUNK_LEN[NCHUNKS++] = (u32)len;
  return (u32)at;
}

/* ---- the run block (run_block.rs) ---- */
static inline u32 rb_get32(u32 off) { return ld_i32(RB_AT + off); }
static inline void rb_set32(u32 off, u32 v) { st_i32(RB_AT + off, v); }
static inline u64 rb_get64(u32 off) { return ld_i64(RB_AT + off); }
static inline void rb_set64(u32 off, u64 v) { st_i64(RB_AT + off, v); }
static inline void rb_trap(u32 kind, u32 site) { rb_set32(RB_TRAP_KIND, kind); rb_set32(RB_TRAP_SITE, site); }

static inline int rb_charge_now(u64 n, u32 site) {
  u64 left = rb_get64(RB_CELLS_LEFT);
  rb_set64(RB_CELLS_LEFT, left - n);
  if (n > left) { rb_trap(TRAP_CELLS, site); return 1; }
  return 0;
}
/* the LIR's Charge: held while a hold is open (saturating at i32::MAX), else counted; 1 on a trap */
static inline int rb_charge(u64 n, u32 site) {
  i32 held = (i32)rb_get32(RB_HELD);
  if (held >= 0) {
    u64 more = (u64)held + n;
    if (more < (u64)held || more > 0x7fffffffull) more = 0x7fffffffull;
    rb_set32(RB_HELD, (u32)more);
    return 0;
  }
  return rb_charge_now(n, site);
}

/* ---- scalar operations (ops.rs) ---- */
static inline u32 clz32(u32 x) { return x ? (u32)__builtin_clz(x) : 32; }
static inline u32 ctz32(u32 x) { return x ? (u32)__builtin_ctz(x) : 32; }
static inline u32 clz64(u64 x) { return x ? (u32)__builtin_clzll(x) : 64; }
static inline u32 ctz64(u64 x) { return x ? (u32)__builtin_ctzll(x) : 64; }
static inline u32 rotl32(u32 x, u32 n) { n &= 31; return n ? (x << n) | (x >> (32 - n)) : x; }
static inline u32 rotr32(u32 x, u32 n) { n &= 31; return n ? (x >> n) | (x << (32 - n)) : x; }
static inline u64 rotl64(u64 x, u64 n) { n &= 63; return n ? (x << n) | (x >> (64 - n)) : x; }
static inline u64 rotr64(u64 x, u64 n) { n &= 63; return n ? (x >> n) | (x << (64 - n)) : x; }
static inline u32 rem_s32(u32 a, u32 b) { return b == 0xffffffffu ? 0 : (u32)((i32)a % (i32)b); }
static inline u64 rem_s64(u64 a, u64 b) { return b == ~(u64)0 ? 0 : (u64)((i64)a % (i64)b); }
static inline u32 div_s32(u32 a, u32 b) { return b == 0xffffffffu ? (u32)(0u - a) : (u32)((i32)a / (i32)b); }
static inline u64 div_s64(u64 a, u64 b) { return b == ~(u64)0 ? (0 - a) : (u64)((i64)a / (i64)b); }
static inline double wmin(double a, double c) {
  if (a != a || c != c) return f64_of_bits(0x7ff8000000000000ull);
  if (a == 0.0 && c == 0.0) return (signbit(a) || signbit(c)) ? -0.0 : 0.0;
  return a < c ? a : c;
}
static inline double wmax(double a, double c) {
  if (a != a || c != c) return f64_of_bits(0x7ff8000000000000ull);
  if (a == 0.0 && c == 0.0) return (signbit(a) && signbit(c)) ? -0.0 : 0.0;
  return a > c ? a : c;
}
/* a float to an integer saturates and NaN gives 0 (Rust's `as`, wasm's trunc_sat) */
static inline u32 f64_to_i32s(double x) {
  if (x != x) return 0;
  if (x >= 2147483648.0) return 0x7fffffffu;
  if (x <= -2147483648.0) return 0x80000000u;
  return (u32)(i32)x;
}
static inline u32 f64_to_i32u(double x) {
  if (x != x || x <= 0.0) return 0;
  if (x >= 4294967296.0) return 0xffffffffu;
  return (u32)x;
}
static inline u64 f64_to_i64s(double x) {
  if (x != x) return 0;
  if (x >= 9223372036854775808.0) return 0x7fffffffffffffffull;
  if (x <= -9223372036854775808.0) return 0x8000000000000000ull;
  return (u64)(i64)x;
}
static inline u64 f64_to_i64u(double x) {
  if (x != x || x <= 0.0) return 0;
  if (x >= 18446744073709551616.0) return ~(u64)0;
  return (u64)x;
}

/* bench-math (bmath.c) */
double bm_sin(double), bm_cos(double), bm_exp(double), bm_sign(double), bm_hypot3(double, double, double);

/* the primitive bridge: the parent runs it (rt_main.c) */
static u32 rt_prim(u32 prim, u32 site, u32 args, u32 result);
