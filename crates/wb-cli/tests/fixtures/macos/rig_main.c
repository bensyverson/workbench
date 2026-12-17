/* main.c of the rig: M moves the `depth` Control from the seam, so a test sees the panel's value follow. */
#include "wb_macos.h"

wb_status wb_macos_key(wb_app_run *run, const wb_key *key) {
  if (key->down && key->character == 'm') return rig_adjust_depth(run, 7);
  return WB_OK;
}
