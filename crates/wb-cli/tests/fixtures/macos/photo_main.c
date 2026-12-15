/* main.c of the photo filter as a Mac app: the original and the result side by side on one canvas, at the picture's
 * own size (the canvas is resized when a picture is opened). The sliders, the toggle, Reset and Save are the panel's,
 * generated from the Program's Controls: this file has no input code. */
#include <string.h>

#include "wb_macos.h"

void wb_macos_setup(wb_macos_config *config) {
  config->title = "Photo filter";
  config->width = 512;
  config->height = 256;
  config->scale = WB_SCALE_LINEAR;
}

void wb_macos_draw(wb_app_run *run, wb_canvas *canvas) {
  photo_State st = photo_state(run);
  uint32_t w = (uint32_t)st.width, h = (uint32_t)st.height, y;
  size_t row = (size_t)w * 4;
  if (w == 0 || h == 0) return;
  if (photo_Bytes_count(run, st.original) != row * h || photo_Bytes_count(run, st.shown) != row * h) return;
  if ((canvas->width != w * 2 || canvas->height != h) && !wb_canvas_resize(canvas, w * 2, h)) return;
  {
    const uint8_t *a = photo_Bytes_data(run, st.original), *b = photo_Bytes_data(run, st.shown);
    for (y = 0; y < h; y++) {
      memcpy(canvas->rgba + (size_t)y * w * 8, a + y * row, row);
      memcpy(canvas->rgba + (size_t)y * w * 8 + row, b + y * row, row);
    }
  }
}
