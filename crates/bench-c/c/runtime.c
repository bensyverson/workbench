/* The runtime under the emitted functions: the context, the linear memory, the run block's accessors, the
 * chunk allocator and the scalar helpers whose meaning is bench-lir's ops.rs. It holds no state of its own:
 * everything mutable is in the Cx the host passes to every function, so a header that wraps the body in
 * open/init/step/close needs no globals. The emitter writes the BENCH_* and RB_* constants in front of
 * this text. Compile with -ffp-contract=off. -DBOUNDS checks every memory access and integer division
 * and turns a bad one into an internal error (the interpreter's LirError::Internal). */

#if defined(__clang__)
#pragma STDC FP_CONTRACT OFF /* a fused multiply-add changes bits; the flag says it for other compilers */
#endif

/* BFN: a helper, BFUNC: a Program function; either may go unused in one unit without a warning */
#if defined(__GNUC__) || defined(__clang__)
#define BFN static inline __attribute__((unused))
#define BFUNC static __attribute__((unused))
#else
#define BFN static inline
#define BFUNC static
#endif

typedef uint32_t u32;
typedef uint64_t u64;
typedef int32_t i32;
typedef int64_t i64;

/* The host owns `mem`: `mem_limit` bytes, zero until used. `mem_len` is the part in use (the run block,
 * the constants image, then the chunks). An internal error stores its text in `why` and jumps to `fail`,
 * which the host armed with setjmp before the first call. */
typedef struct Cx {
  uint8_t *mem;
  u32 mem_len;
  u32 mem_limit;
  u32 frames;     /* calls of the Program's functions now open, and their locals: the frame ceiling */
  u32 words;
  u32 last_enter; /* one more than the site of the latest Enter, 0 before any */
  const char *why;
  jmp_buf fail;
} Cx;

static _Noreturn void bench_die(Cx *x, const char *why) {
  x->why = why;
  longjmp(x->fail, 1);
}

/* The LIR's Halt: the run ends here, and the run block's trap record says why. A host that finds a
 * record of kind 0 (none) after the jump reports `why` as an internal error. */
BFN _Noreturn void bench_halt(Cx *x) { bench_die(x, "the region is out of memory"); }

BFN u64 bits_of_f64(double d) { u64 b; memcpy(&b, &d, 8); return b; }
BFN double f64_of_bits(u64 b) { double d; memcpy(&d, &b, 8); return d; }
BFN u32 bits_of_f32(float d) { u32 b; memcpy(&b, &d, 4); return b; }
BFN float f32_of_bits(u32 b) { float d; memcpy(&d, &b, 4); return d; }
#define F64C(b) f64_of_bits(b)
#define F32C(b) f32_of_bits(b)

/* ---- memory: addresses are u64 so that address + offset never wraps ---- */
#define A(a, off) ((u64)(a) + (u64)(off))

#ifdef BOUNDS
BFN void chk(Cx *x, u64 a, u64 n) {
  if (a < BENCH_GUARD || a + n > x->mem_len) bench_die(x, "an access outside memory");
}
#else
#define chk(x, a, n) ((void)(x), (void)(a), (void)(n))
#endif

BFN u32 ld_u8(Cx *x, u64 a) { chk(x, a, 1); return x->mem[a]; }
BFN u32 ld_s8(Cx *x, u64 a) { chk(x, a, 1); return (u32)(i32)(int8_t)x->mem[a]; }
BFN u32 ld_u16(Cx *x, u64 a) { chk(x, a, 2); uint16_t v; memcpy(&v, x->mem + a, 2); return v; }
BFN u32 ld_s16(Cx *x, u64 a) { chk(x, a, 2); int16_t v; memcpy(&v, x->mem + a, 2); return (u32)(i32)v; }
BFN u32 ld_i32(Cx *x, u64 a) { chk(x, a, 4); u32 v; memcpy(&v, x->mem + a, 4); return v; }
BFN u64 ld_i64(Cx *x, u64 a) { chk(x, a, 8); u64 v; memcpy(&v, x->mem + a, 8); return v; }
BFN float ld_f32(Cx *x, u64 a) { chk(x, a, 4); float v; memcpy(&v, x->mem + a, 4); return v; }
BFN double ld_f64(Cx *x, u64 a) { chk(x, a, 8); double v; memcpy(&v, x->mem + a, 8); return v; }
BFN void st_8(Cx *x, u64 a, u32 v) { chk(x, a, 1); x->mem[a] = (uint8_t)v; }
BFN void st_16(Cx *x, u64 a, u32 v) { chk(x, a, 2); uint16_t t = (uint16_t)v; memcpy(x->mem + a, &t, 2); }
BFN void st_i32(Cx *x, u64 a, u32 v) { chk(x, a, 4); memcpy(x->mem + a, &v, 4); }
BFN void st_i64(Cx *x, u64 a, u64 v) { chk(x, a, 8); memcpy(x->mem + a, &v, 8); }
BFN void st_f32(Cx *x, u64 a, float v) { chk(x, a, 4); memcpy(x->mem + a, &v, 4); }
BFN void st_f64(Cx *x, u64 a, double v) { chk(x, a, 8); memcpy(x->mem + a, &v, 8); }
BFN void mem_copy(Cx *x, u32 d, u32 s, u32 n) { chk(x, d, n); chk(x, s, n); memmove(x->mem + d, x->mem + s, n); }
BFN void mem_fill(Cx *x, u32 d, u32 b, u32 n) { chk(x, d, n); memset(x->mem + d, (int)(b & 0xff), n); }

/* ---- the chunk allocator: Region::chunk ---- */
BFN u32 bench_chunk(Cx *x, u32 min) {
  u64 len = min > BENCH_MIN_CHUNK ? min : BENCH_MIN_CHUNK;
  len = (len + 15) & ~(u64)15;
  u64 at = ((u64)x->mem_len + 15) & ~(u64)15;
  u64 end = at + len;
  if (end > x->mem_limit) return 0; /* refused: the prelude's allocator records `memory` and halts */
  x->mem_len = (u32)end; /* the bytes between are zero: bench_begin clears what the last run used */
  return (u32)at;
}

/* ---- the run block (run_block.rs) ---- */
BFN u32 rb_get32(Cx *x, u32 off) { return ld_i32(x, RB_AT + off); }
BFN void rb_set32(Cx *x, u32 off, u32 v) { st_i32(x, RB_AT + off, v); }
BFN u64 rb_get64(Cx *x, u32 off) { return ld_i64(x, RB_AT + off); }
BFN void rb_set64(Cx *x, u32 off, u64 v) { st_i64(x, RB_AT + off, v); }
BFN void rb_trap(Cx *x, u32 kind, u32 site) { rb_set32(x, RB_TRAP_KIND, kind); rb_set32(x, RB_TRAP_SITE, site); }

/* The budget charges over the cells left. A stripped build (the emitter defines
 * BENCH_BUDGETS_STRIPPED) leaves them out: it never traps `cells`. */
#ifndef BENCH_BUDGETS_STRIPPED
BFN int rb_charge_now(Cx *x, u64 n, u32 site) {
  u64 left = rb_get64(x, RB_CELLS_LEFT);
  rb_set64(x, RB_CELLS_LEFT, left - n);
  if (n > left) { rb_trap(x, TRAP_CELLS, site); return 1; }
  return 0;
}
#endif
/* ---- the frame ceiling (the interpreter's MAX_FRAMES and MAX_STACK_WORDS) ----
 * Every function pushes on entry and pops before it returns. A call past either bound traps `depth`
 * at the latest Enter's site, from any depth, as the Halt does; with no Enter yet it is an internal
 * error. A trap's status return does not pop: the run is over, and bench_begin clears the counts. */
BFN void bench_push(Cx *x, u32 words) {
  if (x->frames >= BENCH_MAX_FRAMES || (u64)x->words + words > BENCH_MAX_STACK_WORDS) {
    if (x->last_enter) rb_trap(x, TRAP_DEPTH, x->last_enter - 1);
    bench_die(x, "too many frames");
  }
  x->frames++;
  x->words += words;
}
BFN void bench_pop(Cx *x, u32 words) { x->frames--; x->words -= words; }

#ifndef BENCH_BUDGETS_STRIPPED
/* the LIR's Charge: held while a hold is open (saturating at i32::MAX), else counted; 1 on a trap */
BFN int rb_charge(Cx *x, u64 n, u32 site) {
  i32 held = (i32)rb_get32(x, RB_HELD);
  if (held >= 0) {
    u64 more = (u64)held + n;
    if (more < (u64)held || more > 0x7fffffffull) more = 0x7fffffffull;
    rb_set32(x, RB_HELD, (u32)more);
    return 0;
  }
  return rb_charge_now(x, n, site);
}
/* the LIR's Settle: closes the hold and charges what it held; 1 on a trap */
BFN int rb_settle(Cx *x, u32 site) {
  i32 held = (i32)rb_get32(x, RB_HELD);
  rb_set32(x, RB_HELD, 0xffffffffu);
  return rb_charge_now(x, held > 0 ? (u64)held : 0, site);
}
/* the LIR's Reserve: a cells trap when n more would pass the budget, counting nothing; 1 on a trap */
BFN int rb_reserve(Cx *x, u64 n, u32 site) {
  if (n <= rb_get64(x, RB_CELLS_LEFT)) return 0;
  rb_trap(x, TRAP_CELLS, site);
  return 1;
}
#endif

/* ---- scalar operations (ops.rs) ---- */
#if defined(__GNUC__) || defined(__clang__)
BFN u32 clz32(u32 v) { return v ? (u32)__builtin_clz(v) : 32; }
BFN u32 ctz32(u32 v) { return v ? (u32)__builtin_ctz(v) : 32; }
BFN u32 clz64(u64 v) { return v ? (u32)__builtin_clzll(v) : 64; }
BFN u32 ctz64(u64 v) { return v ? (u32)__builtin_ctzll(v) : 64; }
BFN u32 popcnt32(u32 v) { return (u32)__builtin_popcount(v); }
BFN u32 popcnt64(u64 v) { return (u32)__builtin_popcountll(v); }
#else
BFN u32 popcnt64(u64 v) { u32 n = 0; for (; v; v &= v - 1) n++; return n; }
BFN u32 popcnt32(u32 v) { return popcnt64(v); }
BFN u32 clz64(u64 v) { u32 n = 0; for (u64 m = (u64)1 << 63; m && !(v & m); m >>= 1) n++; return n; }
BFN u32 ctz64(u64 v) { u32 n = 0; for (u64 m = 1; m && !(v & m); m <<= 1) n++; return n; }
BFN u32 clz32(u32 v) { return v ? clz64(v) - 32 : 32; }
BFN u32 ctz32(u32 v) { return v ? ctz64(v) : 32; }
#endif
BFN u32 rotl32(u32 v, u32 n) { n &= 31; return n ? (v << n) | (v >> (32 - n)) : v; }
BFN u32 rotr32(u32 v, u32 n) { n &= 31; return n ? (v >> n) | (v << (32 - n)) : v; }
BFN u64 rotl64(u64 v, u64 n) { n &= 63; return n ? (v << n) | (v >> (64 - n)) : v; }
BFN u64 rotr64(u64 v, u64 n) { n &= 63; return n ? (v >> n) | (v << (64 - n)) : v; }

/* Integer division: the lowering rules out a zero divisor and the lowest value over -1 first, so under
 * BOUNDS either one is the interpreter's internal error, and otherwise the wasm result. */
#ifdef BOUNDS
#define DIV_CHECK(x, b, bad) do { if ((b) == 0 || (bad)) bench_die((x), "an unguarded integer division"); } while (0)
#else
#define DIV_CHECK(x, b, bad) ((void)(x))
#endif
BFN u32 div_u32(Cx *x, u32 a, u32 b) { DIV_CHECK(x, b, 0); return b ? a / b : 0; }
BFN u32 rem_u32(Cx *x, u32 a, u32 b) { DIV_CHECK(x, b, 0); return b ? a % b : 0; }
BFN u64 div_u64(Cx *x, u64 a, u64 b) { DIV_CHECK(x, b, 0); return b ? a / b : 0; }
BFN u64 rem_u64(Cx *x, u64 a, u64 b) { DIV_CHECK(x, b, 0); return b ? a % b : 0; }
BFN u32 div_s32(Cx *x, u32 a, u32 b) {
  DIV_CHECK(x, b, a == 0x80000000u && b == 0xffffffffu);
  if (b == 0) return 0;
  return b == 0xffffffffu ? 0u - a : (u32)((i32)a / (i32)b);
}
BFN u32 rem_s32(Cx *x, u32 a, u32 b) {
  DIV_CHECK(x, b, 0);
  if (b == 0) return 0;
  return b == 0xffffffffu ? 0 : (u32)((i32)a % (i32)b);
}
BFN u64 div_s64(Cx *x, u64 a, u64 b) {
  DIV_CHECK(x, b, a == 0x8000000000000000ull && b == ~(u64)0);
  if (b == 0) return 0;
  return b == ~(u64)0 ? 0 - a : (u64)((i64)a / (i64)b);
}
BFN u64 rem_s64(Cx *x, u64 a, u64 b) {
  DIV_CHECK(x, b, 0);
  if (b == 0) return 0;
  return b == ~(u64)0 ? 0 : (u64)((i64)a % (i64)b);
}

/* wasm's min and max: a NaN gives the canonical NaN; -0 is below +0 */
BFN double wmin64(double a, double c) {
  if (a != a || c != c) return f64_of_bits(0x7ff8000000000000ull);
  if (a == 0.0 && c == 0.0) return (signbit(a) || signbit(c)) ? -0.0 : 0.0;
  return a < c ? a : c;
}
BFN double wmax64(double a, double c) {
  if (a != a || c != c) return f64_of_bits(0x7ff8000000000000ull);
  if (a == 0.0 && c == 0.0) return (signbit(a) && signbit(c)) ? -0.0 : 0.0;
  return a > c ? a : c;
}
BFN float wmin32(float a, float c) {
  if (a != a || c != c) return f32_of_bits(0x7fc00000u);
  if (a == 0.0f && c == 0.0f) return (signbit(a) || signbit(c)) ? -0.0f : 0.0f;
  return a < c ? a : c;
}
BFN float wmax32(float a, float c) {
  if (a != a || c != c) return f32_of_bits(0x7fc00000u);
  if (a == 0.0f && c == 0.0f) return (signbit(a) && signbit(c)) ? -0.0f : 0.0f;
  return a > c ? a : c;
}

/* a float to an integer saturates and NaN gives 0 (Rust's `as`, wasm's trunc_sat) */
BFN u32 f64_to_i32s(double v) {
  if (v != v) return 0;
  if (v >= 2147483648.0) return 0x7fffffffu;
  if (v <= -2147483648.0) return 0x80000000u;
  return (u32)(i32)v;
}
BFN u32 f64_to_i32u(double v) {
  if (v != v || v <= 0.0) return 0;
  if (v >= 4294967296.0) return 0xffffffffu;
  return (u32)v;
}
BFN u64 f64_to_i64s(double v) {
  if (v != v) return 0;
  if (v >= 9223372036854775808.0) return 0x7fffffffffffffffull;
  if (v <= -9223372036854775808.0) return 0x8000000000000000ull;
  return (u64)(i64)v;
}
BFN u64 f64_to_i64u(double v) {
  if (v != v || v <= 0.0) return 0;
  if (v >= 18446744073709551616.0) return ~(u64)0;
  return (u64)v;
}
