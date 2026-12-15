/* main.c of the CHIP-8 machine as a Mac app: its screen is a list of bools (64 by 32, or 128 by 64 in high
 * resolution), drawn as lit and dark pixels. The hex pad is the keyboard's left (1234 qwer asdf zxcv) from the
 * Program's own `.triggers(keys:)`: this file has no input code. */
#include "wb_macos.h"

void wb_macos_setup(wb_macos_config *config) {
  config->title = "CHIP-8";
  config->width = 64;
  config->height = 32;
  config->scale = WB_SCALE_NEAREST;
}

void wb_macos_draw(wb_app_run *run, wb_canvas *canvas) {
  machine_State state = machine_state(run);
  uint32_t n = machine_list_bool_count(run, state.pixels), w = n == 128 * 64 ? 128 : 64, h = n / w, i;
  if (n != 64 * 32 && n != 128 * 64) return;
  if ((canvas->width != w || canvas->height != h) && !wb_canvas_resize(canvas, w, h)) return;
  for (i = 0; i < n; i++) {
    uint8_t *p = canvas->rgba + (size_t)i * 4;
    bool lit = machine_list_bool_at(run, state.pixels, i);
    p[0] = lit ? 0xE8 : 0x10;
    p[1] = lit ? 0xF4 : 0x18;
    p[2] = lit ? 0xE0 : 0x14;
    p[3] = 255;
  }
}
