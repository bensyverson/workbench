
typedef struct { float r0; u32 r1; double r2; u64 r3; u32 r4; u64 r5; double r6; float r7; u32 r8; float r9; u32 r10; } R_fidlildfifi;
BFUNC R_fidlildfifi f0_conv(Cx *x, u32 l0, u64 l1, float l2, double l3);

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

/* f0 conv */
BFUNC R_fidlildfifi f0_conv(Cx *x, u32 l0, u64 l1, float l2, double l3) {
  (void)x;
  float l4 = 0.0;
  u32 l5 = 0;
  double l6 = 0.0;
  u64 l7 = 0;
  u32 l8 = 0;
  u64 l9 = 0;
  double l10 = 0.0;
  float l11 = 0.0;
  u32 l12 = 0;
  float l13 = 0.0;
  u32 l14 = 0;
  bench_push(x, 15u);
  l4 = f32_of_bits(l0);
  l5 = bits_of_f32(l2);
  l6 = f64_of_bits(l1);
  l7 = bits_of_f64(l3);
  l8 = (u32)l1;
  l9 = (u64)(i64)(i32)l0;
  l10 = (double)l0;
  l11 = (float)l3;
  l12 = f64_to_i32u((double)l2);
  l13 = (float)l1;
  l14 = (l0 ? l0 : 3u);
  { bench_pop(x, 15u); return (R_fidlildfifi){ l4, l5, l6, l7, l8, l9, l10, l11, l12, l13, l14 }; }
}

