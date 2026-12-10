/* What an emitted unit's host gives it in the spike: brackets around the entry call (the host reads its
 * clock and stack there), and a clock for fbench.c. Native: nanoseconds; ESP32-C3: CPU cycles. */
#pragma once
#include <stdint.h>

void spike_t0(void);
void spike_t1(void);
uint64_t spike_now(void);
void spike_fbench(void);
