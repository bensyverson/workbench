/* main.c of the reaction-diffusion dish as a Mac app: the canvas is the dish's own picture, 256 by 256, and a
 * drag with the left button paints. The Program's `px` is RGBA Bytes the platform's canvas takes whole. */
#include <string.h>

#include "wb_macos.h"

void wb_macos_setup(wb_macos_config *config) {
  config->title = "Reaction-diffusion";
  config->width = 256;
  config->height = 256;
  config->scale = WB_SCALE_NEAREST;
}

void wb_macos_draw(wb_app_run *run, wb_canvas *canvas) {
  dish_State state = dish_state(run);
  const uint8_t *px = dish_Bytes_data(run, state.px);
  uint32_t n = dish_Bytes_count(run, state.px);
  if (n == (size_t)canvas->width * canvas->height * 4) memcpy(canvas->rgba, px, n);
}

wb_status wb_macos_pointer(wb_app_run *run, const wb_pointer *p) {
  dish_vec2 at = {p->x, p->y};
  if (p->button != 0 && p->kind != WB_POINTER_UP) return WB_OK;
  if (p->kind == WB_POINTER_DOWN || p->kind == WB_POINTER_DRAG) return dish_give_paints(run, at, dish_DragPhase_preview);
  if (p->kind == WB_POINTER_UP) return dish_give_paints(run, at, dish_DragPhase_commit);
  return WB_OK;
}
