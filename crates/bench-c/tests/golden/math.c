
typedef struct { double r0; double r1; double r2; double r3; double r4; double r5; } R_dddddd;
BFUNC R_dddddd f0_m(Cx *x, double l0, double l1, double l2);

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

/* f0 m */
BFUNC R_dddddd f0_m(Cx *x, double l0, double l1, double l2) {
  (void)x;
  double l3 = 0.0;
  double l4 = 0.0;
  double l5 = 0.0;
  double l6 = 0.0;
  double l7 = 0.0;
  double l8 = 0.0;
  bench_push(x, 9u);
  l3 = bm_sin(l0);
  l4 = bm_pow(l0, l1);
  l5 = bm_hypot3(l0, l1, l2);
  l6 = bm_fmod(l0, l1);
  l7 = bm_round_half_even(l0);
  l8 = bm_atan2(l0, l1);
  { bench_pop(x, 9u); return (R_dddddd){ l3, l4, l5, l6, l7, l8 }; }
}

