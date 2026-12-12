/* A stub of stage.h: fixed answers in the right shapes, so a main written against the draft links and
 * runs. A tap asks to focus at 2 m; a step with nothing given is idle. */
#include "../stage.h"
#include "stub.h"

struct stage_run {
  int due;
  int taps;
  int pushed;
  stage_Lens lens;
};

wb_status stage_open(void *buffer, size_t size, const wb_host *host, const wb_options *options,
                     stage_run **run) {
  (void)host;
  (void)options;
  if (run == NULL) return WB_BAD_CALL;
  stage_run *r = stub_place(buffer, size, STAGE_MEMORY_MIN);
  if (r == NULL) {
    *run = NULL;
    return WB_TOO_SMALL;
  }
  memset(r, 0, sizeof *r);
  stage_Lens lens = {70.0, 1.4, 1.5, 36.0};
  r->lens = lens;
  *run = r;
  return WB_OK;
}

wb_status stage_step(stage_run *run) {
  if (run == NULL) return WB_BAD_CALL;
  if (!run->due) {
    run->pushed = 0;
    return WB_IDLE;
  }
  run->pushed = run->taps;
  run->taps = 0;
  run->due = 0;
  return WB_OK;
}

wb_status stage_text(stage_run *run, wb_text *text) {
  if (run == NULL || text == NULL) return WB_BAD_CALL;
  *text = stub_text("stage: 3 shapes, focus 1.50 m, worst blur 0.0123");
  return WB_OK;
}

stage_State stage_state(const stage_run *run) {
  stage_State st = {run->lens, 0.0123, 0.0};
  return st;
}

wb_trap stage_trap(const stage_run *run) {
  (void)run;
  return stub_no_trap();
}

wb_status stage_close(stage_run *run) { return run == NULL ? WB_BAD_CALL : WB_OK; }

wb_status stage_set_lens(stage_run *run, double focal, double aperture, double focus, double sensor) {
  if (run == NULL) return WB_BAD_CALL;
  stage_Lens lens = {focal, aperture, focus, sensor};
  run->lens = lens;
  run->due = 1;
  return WB_OK;
}

wb_status stage_give_tap(stage_run *run, double x) {
  if (run == NULL) return WB_BAD_CALL;
  if (run->taps < 4) run->taps++;
  run->due = 1;
  (void)x;
  return WB_OK;
}

wb_status stage_give_look(stage_run *run, double value) {
  if (run == NULL) return WB_BAD_CALL;
  if (value < -1.0 || value > 1.0) return WB_REFUSED;
  run->due = 1;
  return WB_OK;
}

uint32_t stage_focusRequest_count(const stage_run *run) { return (uint32_t)run->pushed; }

stage_FocusRequest stage_focusRequest_at(const stage_run *run, uint32_t i) {
  stage_FocusRequest r = {i < (uint32_t)run->pushed ? 2.0 : 0.0};
  return r;
}
