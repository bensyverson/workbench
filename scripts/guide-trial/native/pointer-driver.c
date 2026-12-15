/* Stands where the platform's pointer would be, for the reaction-diffusion check: it owns the three seams, calls the leg's
 * (renamed by pointer-shim.h; a seam the leg left out is a no-op here, so a leg with no pointer code paints nothing and
 * the check says so), and once the run has drawn a few pictures, presses the left button on the lower left of the canvas,
 * drags, and lets go, as a person's hand would. Each event is the leg's to turn into a give, between steps. */
#include "wb_macos.h"

__attribute__((weak)) void leg_setup(wb_macos_config *config) { (void)config; }
__attribute__((weak)) void leg_draw(wb_app_run *run, wb_canvas *canvas) { (void)run; (void)canvas; }
__attribute__((weak)) wb_status leg_pointer(wb_app_run *run, const wb_pointer *pointer) {
  (void)run;
  (void)pointer;
  return WB_OK;
}
void leg_setup(wb_macos_config *config);
void leg_draw(wb_app_run *run, wb_canvas *canvas);
wb_status leg_pointer(wb_app_run *run, const wb_pointer *pointer);

void wb_macos_setup(wb_macos_config *config) { leg_setup(config); }
wb_status wb_macos_pointer(wb_app_run *run, const wb_pointer *pointer) { return leg_pointer(run, pointer); }

void wb_macos_draw(wb_app_run *run, wb_canvas *canvas) {
  static int draws = 0;
  leg_draw(run, canvas);
  if (++draws != 3) return;
  {
    double x = canvas->width * 0.25, y = canvas->height * 0.75, step = canvas->width / 64.0;
    int i;
    wb_pointer p = {WB_POINTER_DOWN, 0, x, y, true, 0};
    leg_pointer(run, &p);
    p.kind = WB_POINTER_DRAG;
    for (i = 0; i < 6; i++) {
      p.x = x + step * (i + 1);
      leg_pointer(run, &p);
    }
    p.kind = WB_POINTER_UP;
    leg_pointer(run, &p);
  }
}
