
typedef struct { u32 r0; } R_i;
BFUNC R_i f0_rt_alloc(Cx *x, u32 l0);
BFUNC void f1_rt_free(Cx *x, u32 l0);
BFUNC void f2_rt_dup(Cx *x, u32 l0);
BFUNC void f3_rt_drop(Cx *x, u32 l0, u32 l1);
BFUNC R_i f4_rt_grow(Cx *x, u32 l0, u32 l1, u32 l2, u32 l3);
BFUNC void f5_rt_walk_push(Cx *x, u32 l0, u32 l1, u32 l2, u32 l3);
BFUNC R_i f6_rt_alloc_raw(Cx *x, u32 l0);
BFUNC void f7_rt_free_raw(Cx *x, u32 l0, u32 l1);
BFUNC R_i f8_rt_unique_0(Cx *x, u32 l0);
BFUNC R_i f9_heap(Cx *x);

static const uint8_t bench_data[4] = {
  1,2,3,250,
};
#define BENCH_DATA_LEN 4u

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

/* f0 rt_alloc */
BFUNC R_i f0_rt_alloc(Cx *x, u32 l0) {
  (void)x;
  (void)l0;
  bench_push(x, 1u);
  { bench_pop(x, 1u); return (R_i){ 0u }; }
}

/* f1 rt_free */
BFUNC void f1_rt_free(Cx *x, u32 l0) {
  (void)x;
  (void)l0;
  bench_push(x, 1u);
  { bench_pop(x, 1u); return; }
}

/* f2 rt_dup */
BFUNC void f2_rt_dup(Cx *x, u32 l0) {
  (void)x;
  (void)l0;
  bench_push(x, 1u);
  { bench_pop(x, 1u); return; }
}

/* f3 rt_drop */
BFUNC void f3_rt_drop(Cx *x, u32 l0, u32 l1) {
  (void)x;
  (void)l0;
  (void)l1;
  bench_push(x, 2u);
  { bench_pop(x, 2u); return; }
}

/* f4 rt_grow */
BFUNC R_i f4_rt_grow(Cx *x, u32 l0, u32 l1, u32 l2, u32 l3) {
  (void)x;
  (void)l0;
  (void)l1;
  (void)l2;
  (void)l3;
  bench_push(x, 4u);
  { bench_pop(x, 4u); return (R_i){ 0u }; }
}

/* f5 rt_walk_push */
BFUNC void f5_rt_walk_push(Cx *x, u32 l0, u32 l1, u32 l2, u32 l3) {
  (void)x;
  (void)l0;
  (void)l1;
  (void)l2;
  (void)l3;
  bench_push(x, 4u);
  { bench_pop(x, 4u); return; }
}

/* f6 rt_alloc_raw */
BFUNC R_i f6_rt_alloc_raw(Cx *x, u32 l0) {
  (void)x;
  (void)l0;
  bench_push(x, 1u);
  { bench_pop(x, 1u); return (R_i){ 0u }; }
}

/* f7 rt_free_raw */
BFUNC void f7_rt_free_raw(Cx *x, u32 l0, u32 l1) {
  (void)x;
  (void)l0;
  (void)l1;
  bench_push(x, 2u);
  { bench_pop(x, 2u); return; }
}

/* f8 rt_unique_0 */
BFUNC R_i f8_rt_unique_0(Cx *x, u32 l0) {
  (void)x;
  (void)l0;
  bench_push(x, 1u);
  { bench_pop(x, 1u); return (R_i){ 0u }; }
}

/* f9 heap */
BFUNC R_i f9_heap(Cx *x) {
  (void)x;
  u32 l0 = 0;
  u32 l1 = 0;
  bench_push(x, 2u);
  l0 = f0_rt_alloc(x, 24u).r0;
  f2_rt_dup(x, l0);
  l1 = f8_rt_unique_0(x, l0).r0;
  f3_rt_drop(x, l0, 0u);
  { bench_pop(x, 2u); return (R_i){ l1 }; }
}

