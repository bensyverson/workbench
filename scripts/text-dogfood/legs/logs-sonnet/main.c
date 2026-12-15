/* Drives logs-sonnet's export: give the file and the search, step until the scan is over, print the dump config.js
 * reads off the view. The query argument is "w:<words>", "p:<pattern, ignoring capitals>" or "P:<pattern>". */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "logs.h"
#include "wb_cli.h"

static void put(logs_run *run, logs_String s) {
  wb_text t = logs_String_text(run, s);
  printf("%.*s", (int)t.len, t.utf8);
}

int main(int argc, char **argv) {
  if (argc != 3 || strlen(argv[2]) < 2) return 2;
  wb_cli *cli = wb_cli_new(NULL, NULL);
  wb_Blob blob;
  const char *name;
  if (wb_cli_file(cli, argv[1], &blob, &name) != 0) return 1;
  size_t size = (size_t)512 << 20;
  void *buffer = malloc(size);
  logs_run *run;
  if (logs_open(buffer, size, wb_cli_host(cli), NULL, &run) != WB_OK) return 1;
  const char *query = argv[2] + 2;
  if (argv[2][0] != 'w' && logs_give_mode(run, logs_Mode_pattern) != WB_OK) return 1;
  if (argv[2][0] == 'p' && logs_give_nocase(run, true) != WB_OK) return 1;
  if (query[0] && logs_give_query(run, query) != WB_OK) return 1;
  if (logs_give_source(run, name, "text/plain", &blob) != WB_OK) return 1;
  logs_State st;
  do {
    if (logs_step(run) != WB_OK) {
      printf("trap %d\n", (int)logs_trap(run).kind);
      return 1;
    }
    st = logs_state(run);
  } while (st.scanning);
  uint32_t levels = logs_list_Tally_count(run, st.levels);
  put(run, st.name);
  printf("\n");
  if (st.counted && st.total == 0) {
    printf("This file is empty: there are no lines in it.\n");
    return 0;
  }
  printf("%d lines\n", (int)st.total);
  if (st.odd > 0) {
    if (levels == 0 && st.counted) printf("No line has the expected shape (timestamp, level, message).\n");
    else printf("%d lines do not have the shape timestamp, level, message. They are not in the level counts.\n", (int)st.odd);
  }
  wb_text problem = logs_String_text(run, st.problem);
  if (problem.len) {
    printf("That pattern does not work: %.*s\n", (int)problem.len, problem.utf8);
  } else {
    if (st.cut > 0) printf("%d very long lines were searched only at their start, because this pattern is costly.\n", (int)st.cut);
    if (st.hits == 0) printf("No line matches.\n");
    else printf("%d matching lines. Showing %d to %u.\n", (int)st.hits, (int)st.skip + 1, st.skip + logs_list_Row_count(run, st.rows));
  }
  /* The view lists the levels most first, ties in the order they were first seen (a stable sort). */
  uint32_t order[64];
  for (uint32_t i = 0; i < levels && i < 64; i++) {
    logs_Tally t = logs_list_Tally_at(run, st.levels, i);
    uint32_t at = i;
    while (at > 0 && logs_list_Tally_at(run, st.levels, order[at - 1]).count < t.count) {
      order[at] = order[at - 1];
      at--;
    }
    order[at] = i;
  }
  for (uint32_t i = 0; i < levels && i < 64; i++) {
    logs_Tally t = logs_list_Tally_at(run, st.levels, order[i]);
    put(run, t.level);
    printf("\n%d\n", (int)t.count);
  }
  for (uint32_t i = 0; i < logs_list_Row_count(run, st.oddRows); i++) {
    logs_Row r = logs_list_Row_at(run, st.oddRows, i);
    printf("%d\n", (int)r.n);
    put(run, r.body);
    printf("\n");
  }
  if (!problem.len) {
    for (uint32_t i = 0; i < logs_list_Row_count(run, st.rows); i++) {
      logs_Row r = logs_list_Row_at(run, st.rows, i);
      printf("%d\n", (int)r.n);
      put(run, r.body);
      printf("\n");
    }
  }
  logs_close(run);
  free(buffer);
  wb_cli_free(cli);
  return 0;
}
