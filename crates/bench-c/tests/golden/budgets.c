
typedef struct { u32 s; u32 r0; } R_si;
BFUNC R_si f0_spin(Cx *x, u32 l0);
BFUNC R_si f1_down(Cx *x, u32 l0);
BFUNC R_si f2_cells(Cx *x, u32 l0, u32 l1, u32 l2);
BFUNC R_si f3_idx(Cx *x, u32 l0, u32 l1);
BFUNC R_si f4_outer(Cx *x, u32 l0, u32 l1);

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

/* f0 spin */
BFUNC R_si f0_spin(Cx *x, u32 l0) {
  (void)x;
  u32 l1 = 0;
  u32 l2 = 0;
  bench_push(x, 3u);
  {
    Ll1: ;
    {
      l2 = (u32)(l1 >= l0);
      if (l2) goto Lb0;
      { /* tick s0 steps in spin @0:3..9 line 1 */
        u64 left = rb_get64(x, RB_STEPS_LEFT);
        rb_set64(x, RB_STEPS_LEFT, left - 1);
        if (left == 0) { rb_trap(x, 7u, 0u); return (R_si){ .s = 2 }; }
      }
      l1 = (l1 + 1u);
      goto Ll1;
    }
  }
  Lb0: ;
  { bench_pop(x, 3u); return (R_si){ 0, l1 }; }
}

/* f1 down */
BFUNC R_si f1_down(Cx *x, u32 l0) {
  (void)x;
  u32 l1 = 0;
  u32 l2 = 0;
  u32 l3 = 0;
  (void)l2;
  bench_push(x, 4u);
  { /* enter s1 depth in down @0:3..9 line 1 */
    x->last_enter = 2u;
    u32 depth = rb_get32(x, RB_DEPTH);
    if ((u64)depth + 1 > rb_get32(x, RB_DEPTH_LIMIT)) { rb_trap(x, 8u, 1u); return (R_si){ .s = 2 }; }
    rb_set32(x, RB_DEPTH, depth + 1);
    if (rb_get32(x, RB_PEAK) < depth + 1) rb_set32(x, RB_PEAK, depth + 1);
  }
  if (l0) {
    l3 = (l0 - 1u);
    {
      R_si t = f1_down(x, l3);
      if (t.s == 2) return (R_si){ .s = 2 };
      l2 = t.s;
      l1 = t.r0;
    }
  }
  {
    u32 depth = rb_get32(x, RB_DEPTH);
    if (depth == 0) bench_die(x, "leave below depth 0");
    rb_set32(x, RB_DEPTH, depth - 1);
  }
  { bench_pop(x, 4u); return (R_si){ 0, l1 }; }
}

/* f2 cells */
BFUNC R_si f2_cells(Cx *x, u32 l0, u32 l1, u32 l2) {
  (void)x;
  bench_push(x, 3u);
  rb_set32(x, RB_HELD, 0u);
  if (rb_charge(x, (u64)l0, 2u)) return (R_si){ .s = 2 }; /* charge s2 cells in cells @0:3..9 line 1 */
  if (rb_charge(x, (u64)l1, 2u)) return (R_si){ .s = 2 }; /* charge s2 cells in cells @0:3..9 line 1 */
  if (rb_settle(x, 2u)) return (R_si){ .s = 2 }; /* settle s2 cells in cells @0:3..9 line 1 */
  if (rb_reserve(x, (u64)l2, 2u)) return (R_si){ .s = 2 }; /* reserve s2 cells in cells @0:3..9 line 1 */
  if (rb_charge(x, (u64)l0, 2u)) return (R_si){ .s = 2 }; /* charge s2 cells in cells @0:3..9 line 1 */
  { bench_pop(x, 3u); return (R_si){ 0, l0 }; }
}

/* f3 idx */
BFUNC R_si f3_idx(Cx *x, u32 l0, u32 l1) {
  (void)x;
  u32 l2 = 0;
  u32 l3 = 0;
  bench_push(x, 4u);
  l2 = (u32)(l0 >= l1);
  if (l2) { rb_trap(x, 1u, 3u); return (R_si){ .s = 2 }; } /* s3 index in idx @0:3..9 line 1 */
  l3 = (u32)(l0 == 3u);
  if (l3) {
    { bench_pop(x, 4u); return (R_si){ 1, l0 }; }
  }
  { bench_pop(x, 4u); return (R_si){ 0, l0 }; }
}

/* f4 outer */
BFUNC R_si f4_outer(Cx *x, u32 l0, u32 l1) {
  (void)x;
  u32 l2 = 0;
  u32 l3 = 0;
  (void)l3;
  bench_push(x, 4u);
  {
    R_si t = f3_idx(x, l0, l1);
    if (t.s == 2) return (R_si){ .s = 2 };
    l2 = t.s;
    l3 = t.r0;
  }
  { bench_pop(x, 4u); return (R_si){ 0, l2 }; }
}

