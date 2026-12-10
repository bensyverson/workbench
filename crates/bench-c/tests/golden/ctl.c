
typedef struct { u32 r0; u32 r1; u32 r2; } R_iii;
BFUNC R_iii f0_ctl(Cx *x, u32 l0);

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

/* f0 ctl */
BFUNC R_iii f0_ctl(Cx *x, u32 l0) {
  (void)x;
  u32 l1 = 0;
  u32 l2 = 0;
  u32 l3 = 0;
  u32 l4 = 0;
  u32 l5 = 0;
  bench_push(x, 6u);
  {
    Ll1: ;
    {
      l1 = (l1 + 1u);
      l3 = (u32)(l1 > l0);
      if (l3) goto Lb0;
      l2 = (l2 + l1);
      l3 = (u32)(l2 >= 50u);
      if (l3) goto Lb0;
      goto Ll1;
    }
  }
  Lb0: ;
  {
    {
      {
        switch (l0) {
          case 0u: goto Lb4;
          case 1u: goto Lb3;
          default: goto Lb2;
        }
      }
      Lb4: ;
      l4 = 10u;
      goto Lb2;
    }
    Lb3: ;
    l4 = 20u;
  }
  Lb2: ;
  if (l2) {
    l5 = (l0 ? l2 : 7u);
  } else {
    l5 = 99u;
  }
  { bench_pop(x, 6u); return (R_iii){ l2, l4, l5 }; }
}

