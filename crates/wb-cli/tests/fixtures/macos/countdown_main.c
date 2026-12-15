/* A main.c that draws the count as a bar and takes a key: the smallest use of every seam. */
#include "wb_macos.h"

void wb_macos_setup(wb_macos_config *config) {
  config->title = "Countdown";
  config->width = 32;
  config->height = 8;
}

void wb_macos_draw(wb_app_run *run, wb_canvas *canvas) {
  int32_t n = countdown_state(run).n;
  uint32_t x, y;
  for (y = 0; y < canvas->height; y++)
    for (x = 0; x < canvas->width; x++) {
      uint8_t *p = canvas->rgba + ((size_t)y * canvas->width + x) * 4;
      p[0] = (int32_t)x < n * 5 ? 255 : 0;
      p[1] = p[2] = 0;
      p[3] = 255;
    }
}

wb_status wb_macos_key(wb_app_run *run, const wb_key *key) {
  (void)run;
  (void)key;
  return WB_OK;
}

wb_status wb_macos_pointer(wb_app_run *run, const wb_pointer *pointer) {
  (void)run;
  (void)pointer;
  return WB_OK;
}
