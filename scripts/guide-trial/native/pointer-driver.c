/* Stands where the platform's pointer would be, for the reaction-diffusion check: it owns the three seams, calls the leg's
 * (renamed by pointer-shim.h; a seam the leg left out is a no-op here, so a leg with no pointer code paints nothing and
 * the check says so), and once the run has drawn a few pictures, presses the left button on the lower left of the canvas,
 * drags, and lets go, as a person's hand would. Each event is the leg's to turn into a give, between steps. */
#include <stdio.h>
#include <stdlib.h>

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
    /* where the dish stands on the canvas, as WB_DRIVE=x,y,side says; else the whole canvas */
    double left = 0, top = 0, side = canvas->width, x, y, step;
    const char *drive = getenv("WB_DRIVE");
    int i;
    if (drive && sscanf(drive, "%lf,%lf,%lf", &left, &top, &side) != 3) left = top = 0, side = canvas->width;
    x = left + side * 0.25, y = top + side * 0.75, step = side / 64.0;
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
