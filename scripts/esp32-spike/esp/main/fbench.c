/* The cost of one operation, as a dependent chain of N in a loop: integer, f32 and f64 arithmetic (soft
 * float on the C3, which has no float unit) and bench-math's functions. Each step reads its second operand
 * from a volatile (so no compiler folds the chain); the u32_add row is the loop, the load and one add, the
 * floor to subtract. Prints `fbench <op> <n> <ticks>`; ticks are spike_now's. */
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include "bench_math.h"
#include "spike_host.h"

static volatile double vd_a = 1.0000001, vd_b = 0.9999999;
static volatile float vf_a = 1.0000001f, vf_b = 0.9999999f;
static volatile uint32_t vu_a = 12345, vu_b = 7;
static volatile uint64_t vq_a = 1234567890123ull, vq_b = 7;
static volatile double sink_d;
static volatile float sink_f;
static volatile uint64_t sink_q;

#define CHAIN(op, T, A, B, SINK, N, STEP)                                     \
  static void op(void) {                                                      \
    T a = A;                                                                  \
    uint64_t t0 = spike_now();                                                \
    for (int i = 0; i < (N); i++) {                                           \
      T b = B;                                                                \
      STEP;                                                                   \
    }                                                                         \
    uint64_t t1 = spike_now();                                                \
    SINK = a;                                                                 \
    printf("fbench %s %d %llu\n", #op, (N), (unsigned long long)(t1 - t0));   \
  }

CHAIN(u32_add, uint32_t, vu_a, vu_b, sink_q, 20000, a = a + b)
CHAIN(u32_mul, uint32_t, vu_a, vu_b, sink_q, 20000, a = a * b + 1)
CHAIN(u32_div, uint32_t, vu_a, vu_b, sink_q, 20000, a = (a / b) + 0x10000000u)
CHAIN(u64_add, uint64_t, vq_a, vq_b, sink_q, 20000, a = a + b)
CHAIN(u64_mul, uint64_t, vq_a, vq_b, sink_q, 20000, a = a * b + 1)
CHAIN(u64_div, uint64_t, vq_a, vq_b, sink_q, 20000, a = (a / b) + 0x1000000000000ull)
CHAIN(f32_add, float, vf_a, vf_b, sink_f, 20000, a = a + b)
CHAIN(f32_mul, float, vf_a, vf_b, sink_f, 20000, a = a * b)
CHAIN(f32_div, float, vf_a, vf_b, sink_f, 20000, a = a / b)
CHAIN(f32_sqrt, float, vf_a, vf_b, sink_f, 20000, a = sqrtf(a) + b)
CHAIN(f64_add, double, vd_a, vd_b, sink_d, 20000, a = a + b)
CHAIN(f64_mul, double, vd_a, vd_b, sink_d, 20000, a = a * b)
CHAIN(f64_div, double, vd_a, vd_b, sink_d, 20000, a = a / b)
CHAIN(f64_sqrt, double, vd_a, vd_b, sink_d, 20000, a = sqrt(a) + b)
CHAIN(f64_floor, double, vd_a, vd_b, sink_d, 20000, a = floor(a) + b)
CHAIN(f64_i32_round_trip, double, vd_a, vd_b, sink_d, 20000, a = (double)((int32_t)a + i) * b)
CHAIN(bm_sin_, double, vd_a, vd_b, sink_d, 2000, a = bm_sin(a) + b)
CHAIN(bm_exp_, double, vd_a, vd_b, sink_d, 2000, a = bm_exp(a * 1e-3) + b)
CHAIN(bm_log_, double, vd_a, vd_b, sink_d, 2000, a = bm_log(a) + b + 1.0)
CHAIN(bm_pow_, double, vd_a, vd_b, sink_d, 2000, a = bm_pow(a, b) + b)

void spike_fbench(void) {
  u32_add(); u32_mul(); u32_div(); u64_add(); u64_mul(); u64_div();
  f32_add(); f32_mul(); f32_div(); f32_sqrt();
  f64_add(); f64_mul(); f64_div(); f64_sqrt(); f64_floor(); f64_i32_round_trip();
  bm_sin_(); bm_exp_(); bm_log_(); bm_pow_();
}
