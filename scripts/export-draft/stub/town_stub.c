/* A stub of town.h: fixed answers in the right shapes, so a main written against the draft links and
 * runs. Three days of each series. */
#include "../town.h"
#include "stub.h"

struct town_run {
  int open;
};

wb_status town_open(void *buffer, size_t size, const wb_host *host, const wb_options *options, town_run **run) {
  (void)host;
  (void)options;
  if (run == NULL) return WB_BAD_CALL;
  town_run *r = stub_place(buffer, size, TOWN_MEMORY_MIN);
  if (r == NULL) {
    *run = NULL;
    return WB_TOO_SMALL;
  }
  r->open = 1;
  *run = r;
  return WB_OK;
}

wb_status town_text(town_run *run, wb_text *text) {
  if (run == NULL || text == NULL) return WB_BAD_CALL;
  *text = stub_text("peak on day 1: 12 sick of 10000; 2 recovered by day 2");
  return WB_OK;
}

town_State town_state(const town_run *run) {
  (void)run;
  town_State st = {{1}, {2}, {3}, 1.0, 12.0, 2.0};
  return st;
}

town_Outbreak town_builder(const town_run *run) {
  (void)run;
  town_Outbreak p = {10000, 0.3, 0.1, 10, 160};
  return p;
}

wb_trap town_trap(const town_run *run) {
  (void)run;
  return stub_no_trap();
}

wb_status town_close(town_run *run) { return run == NULL ? WB_BAD_CALL : WB_OK; }

uint32_t town_list_f64_count(const town_run *run, town_list_f64 l) {
  (void)run;
  return l.at_ == 0 ? 0 : 3;
}

double town_list_f64_at(const town_run *run, town_list_f64 l, uint32_t i) {
  (void)run;
  return i < 3 ? (double)(l.at_ * 10 + i) : 0.0;
}
