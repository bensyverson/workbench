
typedef struct { u32 r0; u32 r1; u32 r2; u32 r3; u64 r4; double r5; float r6; u32 r7; u32 r8; u32 r9; } R_iiiildfiii;
BFUNC R_iiiildfiii f0_mem(Cx *x);

static const uint8_t bench_data[1] = {0};
#define BENCH_DATA_LEN 0u

/* Starts a run: the memory in use cleared, the run block's budgets set, the constants image placed.
 * The host owns x->mem (x->mem_limit zero bytes at least) and arms x->fail with setjmp first. */
BFN void bench_begin(Cx *x, u64 steps, u64 cells, u32 depth) {
  u64 start = ((u64)BENCH_DATA_BASE + BENCH_DATA_LEN + 15) & ~(u64)15;
  if (start < BENCH_DATA_BASE) start = BENCH_DATA_BASE;
  if (start > x->mem_limit) bench_die(x, "the region is out of memory");
  memset(x->mem, 0, x->mem_len);
  x->mem_len = (u32)start;
  x->frames = 0;
  x->words = 0;
  x->last_enter = 0;
  rb_set64(x, RB_STEPS_LEFT, steps);
  rb_set64(x, RB_CELLS_LEFT, cells);
  rb_set32(x, RB_DEPTH_LIMIT, depth);
  rb_set32(x, RB_HELD, 0xffffffffu);
  if (BENCH_DATA_LEN) memcpy(x->mem + BENCH_DATA_BASE, bench_data, BENCH_DATA_LEN);
}

/* f0 mem */
BFUNC R_iiiildfiii f0_mem(Cx *x) {
  (void)x;
  u32 l0 = 0;
  u32 l1 = 0;
  u32 l2 = 0;
  u32 l3 = 0;
  u32 l4 = 0;
  u64 l5 = 0;
  double l6 = 0.0;
  float l7 = 0.0;
  u32 l8 = 0;
  u32 l9 = 0;
  u32 l10 = 0;
  u32 l11 = 0;
  u32 l12 = 0;
  u32 l13 = 0;
  bench_push(x, 14u);
  l0 = bench_chunk(x, 100u);
  st_8(x, l0, 4294967295u);
  st_16(x, A(l0, 2u), 4294967294u);
  st_i32(x, A(l0, 4u), 4294967293u);
  st_i64(x, A(l0, 8u), UINT64_C(18446744073709551611));
  st_f64(x, A(l0, 16u), -0x1.4p1);
  st_f32(x, A(l0, 24u), 0x1.8p0f);
  l1 = ld_s8(x, l0);
  l2 = ld_u8(x, l0);
  l3 = ld_s16(x, A(l0, 2u));
  l4 = ld_u16(x, A(l0, 2u));
  l5 = ld_i64(x, A(l0, 8u));
  l6 = ld_f64(x, A(l0, 16u));
  l7 = ld_f32(x, A(l0, 24u));
  l8 = (l0 + 1u);
  l9 = (l0 + 0u);
  l10 = (l0 + 40u);
  mem_copy(x, l8, l9, 8u);
  mem_fill(x, l10, 427u, 3u);
  l11 = ld_i32(x, A(l0, 1u));
  l12 = ld_i32(x, A(l0, 5u));
  l13 = ld_i32(x, A(l0, 40u));
  { bench_pop(x, 14u); return (R_iiiildfiii){ l1, l2, l3, l4, l5, l6, l7, l11, l12, l13 }; }
}

