/* Calls every function of town.h once and prints what each answered (check.sh holds the names printed
 * to the header's prototypes). Included twice: the guard must hold. */
#include "../town.h"
#include "../town.h"

#include <stdio.h>

static _Alignas(16) unsigned char buffer[TOWN_MEMORY_MIN + 64];

int main(void) {
  town_run *run = NULL;
  printf("town_open %d\n", (int)town_open(buffer, sizeof buffer, NULL, NULL, &run));
  wb_text text;
  printf("town_text %d \"%.*s\"\n", (int)town_text(run, &text), (int)text.len, text.utf8);
  town_State st = town_state(run);
  printf("town_state peakDay=%g\n", st.peakDay);
  printf("town_builder people=%d\n", (int)town_builder(run).people);
  printf("town_trap kind=%d\n", (int)town_trap(run).kind);
  printf("town_list_f64_count %u\n", town_list_f64_count(run, st.ill));
  printf("town_list_f64_at %g\n", town_list_f64_at(run, st.ill, 1));
  printf("town_close %d\n", (int)town_close(run));
  return 0;
}
