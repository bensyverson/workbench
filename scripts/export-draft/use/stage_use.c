/* Calls every function of stage.h once and prints what each answered (check.sh holds the names printed
 * to the header's prototypes). Included twice: the guard must hold. */
#include "../stage.h"
#include "../stage.h"

#include <stdio.h>

static _Alignas(16) unsigned char buffer[STAGE_MEMORY_MIN + 64];

int main(void) {
  stage_run *run = NULL;
  printf("stage_open %d\n", (int)stage_open(buffer, sizeof buffer, NULL, NULL, &run));
  printf("stage_set_lens %d\n", (int)stage_set_lens(run, 50.0, 2.0, 3.0, 36.0));
  printf("stage_give_tap %d\n", (int)stage_give_tap(run, 0.25));
  printf("stage_give_look %d\n", (int)stage_give_look(run, 0.5));
  printf("stage_step %d\n", (int)stage_step(run));
  printf("stage_focusRequest_count %u\n", stage_focusRequest_count(run));
  printf("stage_focusRequest_at %g\n", stage_focusRequest_at(run, 0).distance);
  wb_text text;
  printf("stage_text %d \"%.*s\"\n", (int)stage_text(run, &text), (int)text.len, text.utf8);
  stage_State st = stage_state(run);
  printf("stage_state focal=%g\n", st.lens.focal);
  printf("stage_trap kind=%d\n", (int)stage_trap(run).kind);
  printf("stage_step again %d (idle is %d)\n", (int)stage_step(run), (int)WB_IDLE);
  printf("stage_close %d\n", (int)stage_close(run));
  return 0;
}
