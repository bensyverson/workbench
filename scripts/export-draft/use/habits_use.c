/* Calls every function of habits.h once and prints what each answered (check.sh holds the names printed
 * to the header's prototypes). Included twice: the guard must hold. */
#include "../habits.h"
#include "../habits.h"

#include <stdio.h>

static _Alignas(16) unsigned char buffer[HABITS_MEMORY_MIN + 64];

int main(void) {
  habits_run *run = NULL;
  printf("habits_open %d\n", (int)habits_open(buffer, sizeof buffer, NULL, NULL, &run));
  printf("habits_give_draft %d\n", (int)habits_give_draft(run, "Read"));
  printf("habits_give_add %d\n", (int)habits_give_add(run));
  printf("habits_give_check %d\n", (int)habits_give_check(run, 1, 20797));
  printf("habits_give_ask %d\n", (int)habits_give_ask(run, 1));
  printf("habits_give_keep %d\n", (int)habits_give_keep(run));
  printf("habits_give_remove %d\n", (int)habits_give_remove(run, 2000000));
  wb_WallTime now = {1796817600000, -300};
  printf("habits_step %d\n", (int)habits_step(run, now));
  wb_text text;
  printf("habits_text %d \"%.*s\"\n", (int)habits_text(run, &text), (int)text.len, text.utf8);
  habits_State st = habits_state(run);
  printf("habits_state today=%d next=%d\n", (int)st.today, (int)st.next);
  printf("habits_trap kind=%d\n", (int)habits_trap(run).kind);
  printf("habits_list_Habit_count %u\n", habits_list_Habit_count(run, st.habits));
  habits_Habit h = habits_list_Habit_at(run, st.habits, 0);
  wb_text name = habits_String_text(run, h.name);
  printf("habits_list_Habit_at+habits_String_text id=%d \"%.*s\"\n", (int)h.id, (int)name.len, name.utf8);
  printf("habits_list_int_count %u\n", habits_list_int_count(run, h.words));
  printf("habits_list_int_at %d\n", (int)habits_list_int_at(run, h.words, 0));
  printf("habits_list_Row_count %u\n", habits_list_Row_count(run, st.rows));
  habits_Row r = habits_list_Row_at(run, st.rows, 0);
  printf("habits_list_Row_at current=%d\n", (int)r.current);
  printf("habits_list_bool_count %u\n", habits_list_bool_count(run, r.done));
  printf("habits_list_bool_at %d\n", (int)habits_list_bool_at(run, r.done, 6));
  printf("habits_close %d\n", (int)habits_close(run));
  return 0;
}
