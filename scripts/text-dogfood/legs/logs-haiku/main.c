/* Drives logs-haiku's export: give the file and the query (none when empty), step once, print the dump config.js
 * reads off the view: the two sentences, the counts per level, the lines without the shape, the matching lines. */
#include <stdio.h>
#include <stdlib.h>

#include "analyzer.h"
#include "wb_cli.h"

static void put(analyzer_run *run, analyzer_String s) {
  wb_text t = analyzer_String_text(run, s);
  printf("%.*s", (int)t.len, t.utf8);
}

int main(int argc, char **argv) {
  if (argc != 3) return 2;
  wb_cli *cli = wb_cli_new(NULL, NULL);
  wb_Blob blob;
  const char *name;
  if (wb_cli_file(cli, argv[1], &blob, &name) != 0) return 1;
  size_t size = (size_t)512 << 20;
  void *buffer = malloc(size);
  analyzer_run *run;
  if (analyzer_open(buffer, size, wb_cli_host(cli), NULL, &run) != WB_OK) return 1;
  if (analyzer_give_source(run, name, "text/plain", &blob) != WB_OK) return 1;
  if (argv[2][0] && analyzer_give_typed(run, argv[2]) != WB_OK) return 1;
  if (analyzer_step(run) != WB_OK) {
    printf("trap %d\n", (int)analyzer_trap(run).kind);
    return 1;
  }
  analyzer_State st = analyzer_state(run);
  uint32_t rows = analyzer_list_Row_count(run, st.rows), shown = analyzer_list_Row_count(run, st.shown);
  put(run, st.said);
  printf("\n");
  if (analyzer_String_text(run, st.query).len == 0) {
    printf("%u lines\n", rows);
  } else {
    printf("%u of %u lines match, ", shown, rows);
    put(run, st.note);
    printf("\n");
  }
  for (uint32_t i = 0; i < analyzer_list_Count_count(run, st.levels); i++) {
    analyzer_Count c = analyzer_list_Count_at(run, st.levels, i);
    put(run, c.level);
    printf(": %d\n", (int)c.howMany);
  }
  for (uint32_t i = 0; i < analyzer_list_String_count(run, st.bad) && i < 50; i++) {
    put(run, analyzer_list_String_at(run, st.bad, i));
    printf("\n");
  }
  for (uint32_t i = 0; i < shown && i < 500; i++) {
    analyzer_Row r = analyzer_list_Row_at(run, st.shown, i);
    printf("%d  ", (int)r.n);
    put(run, r.level);
    printf("  ");
    put(run, r.message);
    printf("\n");
  }
  analyzer_close(run);
  free(buffer);
  wb_cli_free(cli);
  return 0;
}
