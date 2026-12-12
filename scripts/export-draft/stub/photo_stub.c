/* A stub of photo.h: fixed answers in the right shapes, so a main written against the draft links and
 * runs. A 2x1 picture once a file is given. */
#include "../photo.h"
#include "stub.h"

struct photo_run {
  int given;
  uint8_t pixels[8];
};

wb_status photo_open(void *buffer, size_t size, const wb_host *host, const wb_options *options,
                     photo_run **run) {
  (void)host;
  (void)options;
  if (run == NULL) return WB_BAD_CALL;
  photo_run *r = stub_place(buffer, size, PHOTO_MEMORY_MIN);
  if (r == NULL) {
    *run = NULL;
    return WB_TOO_SMALL;
  }
  memset(r, 0, sizeof *r);
  *run = r;
  return WB_OK;
}

wb_status photo_step(photo_run *run) { return run == NULL ? WB_BAD_CALL : WB_OK; }

wb_status photo_text(photo_run *run, wb_text *text) {
  if (run == NULL || text == NULL) return WB_BAD_CALL;
  *text = stub_text("a.png 2x1 brightness 40 contrast 0 blur 0 gray false  ");
  return WB_OK;
}

photo_State photo_state(const photo_run *run) {
  photo_State st;
  memset(&st, 0, sizeof st);
  if (run->given) {
    st.blob.has = true;
    st.blob.value = stub_blob();
    st.name.at_ = 1;
    st.width = 2;
    st.height = 1;
    st.original.at_ = 1;
    st.shown.at_ = 1;
    st.look.bright = 40;
  }
  return st;
}

wb_trap photo_trap(const photo_run *run) {
  (void)run;
  return stub_no_trap();
}

wb_status photo_close(photo_run *run) { return run == NULL ? WB_BAD_CALL : WB_OK; }

wb_status photo_give_source(photo_run *run, const char *name, const char *media, const wb_Blob *blob) {
  (void)media;
  if (run == NULL || name == NULL || blob == NULL) return WB_BAD_CALL;
  run->given = 1;
  return WB_OK;
}

static wb_status ranged(photo_run *run, int32_t value, int32_t lo, int32_t hi) {
  if (run == NULL) return WB_BAD_CALL;
  return value < lo || value > hi ? WB_REFUSED : WB_OK;
}

wb_status photo_give_brightness(photo_run *run, int32_t value) { return ranged(run, value, -100, 100); }
wb_status photo_give_contrast(photo_run *run, int32_t value) { return ranged(run, value, -100, 100); }
wb_status photo_give_blur(photo_run *run, int32_t value) { return ranged(run, value, 0, 30); }
wb_status photo_give_gray(photo_run *run, bool value) {
  (void)value;
  return run == NULL ? WB_BAD_CALL : WB_OK;
}
wb_status photo_give_reset(photo_run *run) { return run == NULL ? WB_BAD_CALL : WB_OK; }
wb_status photo_give_save(photo_run *run) { return run == NULL ? WB_BAD_CALL : WB_OK; }

wb_text photo_String_text(const photo_run *run, photo_String s) {
  (void)run;
  return stub_text(s.at_ == 1 ? "a.png" : "");
}

uint32_t photo_Bytes_count(const photo_run *run, photo_Bytes b) {
  (void)run;
  return b.at_ == 0 ? 0 : 8;
}

const uint8_t *photo_Bytes_data(const photo_run *run, photo_Bytes b) {
  return b.at_ == 0 ? NULL : run->pixels;
}
