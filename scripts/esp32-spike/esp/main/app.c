/* The ESP32-C3 host: each unit's `u<k>_main` (bench-c's test host, renamed) runs once in a task of its own,
 * between `=== unit K begin` and `=== unit K end key=value...` lines; then fbench.c; then the chip resets,
 * which ends QEMU under -no-reboot. Measures: cycles of the entry call (esp_cpu_get_cycle_count), the
 * stack the call reached (FreeRTOS's high-water mark, before and after it) and the heap. */
#include <stdio.h>
#include <stdlib.h>
#include "esp_cpu.h"
#include "esp_heap_caps.h"
#include "esp_system.h"
#include "esp_timer.h"
#include "freertos/FreeRTOS.h"
#include "freertos/semphr.h"
#include "freertos/task.h"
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

#define TASK_STACK (32 * 1024)

static uint32_t c0, c1, hw0, hw1;
static int64_t us0, us1;

void spike_t0(void) {
  hw0 = uxTaskGetStackHighWaterMark(NULL);
  us0 = esp_timer_get_time();
  c0 = esp_cpu_get_cycle_count();
}

void spike_t1(void) {
  c1 = esp_cpu_get_cycle_count();
  us1 = esp_timer_get_time();
  hw1 = uxTaskGetStackHighWaterMark(NULL);
}

uint64_t spike_now(void) { return esp_cpu_get_cycle_count(); }

static SemaphoreHandle_t done;
static uint32_t task_hw;
static size_t largest; /* the largest free block once the task and its stack exist */

static void unit_task(void *arg) {
  const Unit *u = arg;
  largest = heap_caps_get_largest_free_block(MALLOC_CAP_8BIT);
  u->run();
  task_hw = uxTaskGetStackHighWaterMark(NULL);
  xSemaphoreGive(done);
  vTaskSuspend(NULL);
}

/* A known chain to calibrate the cycle counter against: 100,000 iterations of a 3-instruction loop. */
static void calibrate(void) {
  uint32_t n = 100000, a = 0;
  uint32_t t0 = esp_cpu_get_cycle_count();
  int64_t u0 = esp_timer_get_time();
  __asm__ volatile("1: addi %0, %0, 1\n addi %1, %1, -1\n bnez %1, 1b" : "+r"(a), "+r"(n));
  uint32_t t1 = esp_cpu_get_cycle_count();
  int64_t u1 = esp_timer_get_time();
  printf("=== calibrate loop_instructions=300000 cycles=%lu us=%lld\n", (unsigned long)(t1 - t0), (long long)(u1 - u0));
}

void app_main(void) {
  done = xSemaphoreCreateBinary();
  printf("=== heap free=%u largest=%u min_ever=%u\n", (unsigned)heap_caps_get_free_size(MALLOC_CAP_8BIT),
         (unsigned)heap_caps_get_largest_free_block(MALLOC_CAP_8BIT),
         (unsigned)heap_caps_get_minimum_free_size(MALLOC_CAP_8BIT));
  calibrate();
  calibrate();
  for (size_t i = 0; i < sizeof units / sizeof units[0]; i++) {
    const Unit *u = &units[i];
    printf("=== unit %d begin\n", u->k);
    c0 = c1 = hw0 = hw1 = 0;
    TaskHandle_t t;
    xTaskCreate(unit_task, "unit", TASK_STACK, (void *)u, 5, &t);
    xSemaphoreTake(done, portMAX_DELAY);
    vTaskDelete(t);
    /* an internal error jumps past spike_t1 (hw1 stays 0): no time, and only the task's peak */
    if (hw1)
      printf("=== unit %d end cycles=%lu us=%lld stack_before=%lu stack_call=%lu stack_peak=%lu largest_block=%u\n",
             u->k, (unsigned long)(c1 - c0), (long long)(us1 - us0), (unsigned long)(TASK_STACK - hw0),
             (unsigned long)(TASK_STACK - hw1), (unsigned long)(TASK_STACK - task_hw), (unsigned)largest);
    else
      printf("=== unit %d end cycles=- stack_peak=%lu largest_block=%u\n", u->k,
             (unsigned long)(TASK_STACK - task_hw), (unsigned)largest);
  }
  spike_fbench();
  printf("=== spike done\n");
  fflush(stdout);
  esp_restart();
}
