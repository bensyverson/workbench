#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "habits.h"
#include "wb_cli.h"

int main(int argc, char **argv) {
  if (argc < 2) return 2;
  const char *store = getenv("HABIT_STORE");
  const char *nowt = getenv("HABIT_NOW");
  if (!store) { fprintf(stderr, "set HABIT_STORE\n"); return 2; }
  wb_WallTime now = wb_cli_now();
  if (nowt && wb_cli_time(nowt, &now)) { fprintf(stderr, "bad HABIT_NOW\n"); return 2; }
  wb_cli *cli = wb_cli_new(store, NULL);
  size_t size = 8u << 20;
  void *buf = malloc(size);
  habits_run *r;
  if (habits_open(buf, size, wb_cli_host(cli), NULL, &r) != WB_OK) return 3;
  habits_step(r, now);
  int rc = 0;
  if (!strcmp(argv[1], "add") && argc > 2) {
    habits_give_draft(r, argv[2]);
    habits_give_add(r);
    habits_step(r, now);
    wb_text said = habits_String_text(r, habits_state(r).said);
    if (said.len) { fprintf(stderr, "%.*s\n", (int)said.len, said.utf8); rc = 1; }
  } else if (!strcmp(argv[1], "done") && argc > 2) {
    habits_State s = habits_state(r);
    int id = 0;
    for (uint32_t i = 0; i < habits_list_Habit_count(r, s.habits); i++) {
      habits_Habit h = habits_list_Habit_at(r, s.habits, i);
      wb_text n = habits_String_text(r, h.name);
      if (strlen(argv[2]) == n.len && !memcmp(argv[2], n.utf8, n.len)) id = h.id;
    }
    if (!id) { fprintf(stderr, "no habit %s\n", argv[2]); rc = 1; }
    else { habits_give_check(r, id, s.today); habits_step(r, now); }
  } else if (!strcmp(argv[1], "list")) {
    wb_text t;
    habits_text(r, &t);
    printf("%.*s\n", (int)t.len, t.utf8);
  } else rc = 2;
  habits_step(r, now);
  habits_close(r);
  wb_cli_free(cli);
  free(buf);
  return rc;
}
