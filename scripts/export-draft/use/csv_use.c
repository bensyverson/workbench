/* Calls every function of csv.h once and prints what each answered (check.sh holds the names printed
 * to the header's prototypes). Included twice: the guard must hold. */
#include "../csv.h"
#include "../csv.h"

#include <stdio.h>

static _Alignas(16) unsigned char buffer[CSV_MEMORY_MIN + 64];

static void show(const char *what, wb_text t) { printf("%s \"%.*s\"\n", what, (int)t.len, t.utf8); }

int main(void) {
  csv_run *run = NULL;
  printf("memory for 5 MB, 100000 cells: %zu; for any file: %zu; the Program's file limit: %u\n",
         (size_t)CSV_MEMORY_FOR(5000000u, 100000u), (size_t)CSV_MEMORY_FILE_MAX, CSV_FILE_MAX_BYTES);
  printf("csv_open %d\n", (int)csv_open(buffer, sizeof buffer, NULL, NULL, &run));
  wb_Blob blob = {3, "0000000000000000000000000000000000000000000000000000000000000000"};
  printf("csv_give_source %d\n", (int)csv_give_source(run, "people.csv", NULL, &blob));
  printf("csv_give_act %d\n", (int)csv_give_act(run, csv_Do_sort, 1));
  printf("csv_give_query %d\n", (int)csv_give_query(run, ""));
  printf("csv_step %d\n", (int)csv_step(run));
  wb_text text;
  printf("csv_text %d\n", (int)csv_text(run, &text));
  show("text", text);
  csv_State st = csv_state(run);
  printf("csv_state loading=%d page=%d\n", (int)st.loading, (int)st.page);
  printf("csv_builder perPage=%d\n", (int)csv_builder(run).perPage);
  wb_trap trap = csv_trap(run);
  printf("csv_trap kind=%d\n", (int)trap.kind);
  printf("csv_list_String_count %u\n", csv_list_String_count(run, st.header));
  show("csv_list_String_at+csv_String_text", csv_String_text(run, csv_list_String_at(run, st.header, 0)));
  printf("csv_list_list_String_count %u\n", csv_list_list_String_count(run, st.rows));
  csv_list_String row = csv_list_list_String_at(run, st.rows, 0);
  printf("csv_list_list_String_at %u cells\n", csv_list_String_count(run, row));
  printf("csv_list_File_count %u\n", csv_list_File_count(run, st.source));
  csv_File f = csv_list_File_at(run, st.source, 0);
  printf("csv_list_File_at size=%lld\n", (long long)f.blob.size);
  printf("csv_list_bool_count %u\n", csv_list_bool_count(run, st.numeric));
  printf("csv_list_bool_at %d\n", (int)csv_list_bool_at(run, st.numeric, 1));
  printf("csv_list_int_count %u\n", csv_list_int_count(run, st.shown));
  printf("csv_list_int_at %d\n", (int)csv_list_int_at(run, st.shown, 0));
  printf("csv_list_Stat_count %u\n", csv_list_Stat_count(run, st.stats));
  csv_Stat s = csv_list_Stat_at(run, st.stats, 0);
  printf("csv_list_Stat_at col=%d mean=%g\n", (int)s.col, s.mean);
  printf("csv_close %d\n", (int)csv_close(run));
  return 0;
}
