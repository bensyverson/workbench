/* The native host for the same units as the ESP32-C3 app: each `u<k>_main` once, its output between
 * `=== unit K begin|end` lines on stdout, then fbench.c; then, with stdout sent to /dev/null, each unit
 * again REPS times, printing the fastest entry call to stderr as `=== unit K end ns_min=<n>`. */
#include <mach/mach_time.h> /* macOS: a 24 MHz tick (about 42 ns) where CLOCK_MONOTONIC gives 1 us */
#include <stdint.h>
#include <stdio.h>
#include "spike_host.h"

#define SPIKE_UNIT(k, name) int u##k##_main(void);
#include "units.def"
#undef SPIKE_UNIT

typedef struct {
  int k;
  const char *name;
  int (*run)(void);
} Unit;

static const Unit units[] = {
#define SPIKE_UNIT(k, name) {k, name, u##k##_main},
#include "units.def"
#undef SPIKE_UNIT
};

#define REPS 200

uint64_t spike_now(void) {
  static mach_timebase_info_data_t tb;
  if (!tb.denom) mach_timebase_info(&tb);
  return mach_absolute_time() * tb.numer / tb.denom;
}

static uint64_t t0, t1;
void spike_t0(void) { t0 = spike_now(); }
void spike_t1(void) { t1 = spike_now(); }

int main(void) {
  size_t n = sizeof units / sizeof units[0];
  for (size_t i = 0; i < n; i++) {
    printf("=== unit %d begin\n", units[i].k);
    units[i].run();
    printf("=== unit %d end\n", units[i].k);
  }
  spike_fbench();
  fflush(stdout);
  if (!freopen("/dev/null", "w", stdout)) return 1;
  for (size_t i = 0; i < n; i++) {
    uint64_t best = UINT64_MAX;
    for (int r = 0; r < REPS; r++) {
      t0 = t1 = 0;
      units[i].run();
      if (t1 >= t0 && t1 - t0 < best) best = t1 - t0;
    }
    /* an internal error jumps past spike_t1: no time */
    if (best == UINT64_MAX) fprintf(stderr, "=== unit %d end ns_min=-\n", units[i].k);
    else fprintf(stderr, "=== unit %d end ns_min=%llu\n", units[i].k, (unsigned long long)best);
  }
  return 0;
}
