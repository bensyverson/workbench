/* A stub of csv.h: fixed answers in the right shapes, so a main written against the draft links and
 * runs. Two rows of two columns, loaded after one step. */
#include "../csv.h"
#include "stub.h"

struct csv_run {
  int steps;
  int given;
};

wb_status csv_open(void *buffer, size_t size, const wb_host *host, const wb_options *options, csv_run **run) {
  (void)host;
  (void)options;
  if (run == NULL) return WB_BAD_CALL;
  csv_run *r = stub_place(buffer, size, CSV_MEMORY_MIN);
  if (r == NULL) {
    *run = NULL;
    return WB_TOO_SMALL;
  }
  r->steps = 0;
  r->given = 0;
  *run = r;
  return WB_OK;
}

wb_status csv_step(csv_run *run) {
  if (run == NULL) return WB_BAD_CALL;
  run->steps++;
  return WB_OK;
}

wb_status csv_text(csv_run *run, wb_text *text) {
  if (run == NULL || text == NULL) return WB_BAD_CALL;
  *text = stub_text(run->given ? "people.csv: 2 of 2 rows, page 1 of 1" : "no file open");
  return WB_OK;
}

csv_State csv_state(const csv_run *run) {
  csv_State st;
  memset(&st, 0, sizeof st);
  st.loading = run->given && run->steps == 0;
  st.rows.at_ = 1;
  st.header.at_ = 1;
  st.shown.at_ = 3;
  st.stats.at_ = 4;
  return st;
}

csv_Explorer csv_builder(const csv_run *run) {
  (void)run;
  csv_Explorer p = {25};
  return p;
}

wb_trap csv_trap(const csv_run *run) {
  (void)run;
  return stub_no_trap();
}

wb_status csv_close(csv_run *run) { return run == NULL ? WB_BAD_CALL : WB_OK; }

wb_status csv_give_source(csv_run *run, const char *name, const char *media, const wb_Blob *blob) {
  (void)media;
  if (run == NULL || name == NULL || blob == NULL) return WB_BAD_CALL;
  run->given = 1;
  run->steps = 0;
  return WB_OK;
}

wb_status csv_give_act(csv_run *run, csv_Do what, int32_t at) {
  (void)what;
  if (run == NULL) return WB_BAD_CALL;
  return at < 0 || at > 199 ? WB_REFUSED : WB_OK;
}

wb_status csv_give_query(csv_run *run, const char *value) {
  return run == NULL || value == NULL ? WB_BAD_CALL : WB_OK;
}

wb_text csv_String_text(const csv_run *run, csv_String s) {
  (void)run;
  static const char *const words[] = {"", "name", "age", "Ann", "41", "Bo", "7"};
  return stub_text(s.at_ < 7 ? words[s.at_] : "");
}

uint32_t csv_list_String_count(const csv_run *run, csv_list_String l) {
  (void)run;
  return l.at_ == 0 ? 0 : 2;
}

csv_String csv_list_String_at(const csv_run *run, csv_list_String l, uint32_t i) {
  (void)run;
  csv_String s = {0};
  if (i < 2) s.at_ = (l.at_ - 1) * 2 + 1 + i;
  return s;
}

uint32_t csv_list_list_String_count(const csv_run *run, csv_list_list_String l) {
  (void)run;
  return l.at_ == 0 ? 0 : 2;
}

csv_list_String csv_list_list_String_at(const csv_run *run, csv_list_list_String l, uint32_t i) {
  (void)run;
  (void)l;
  csv_list_String row = {0};
  if (i < 2) row.at_ = 2 + i;
  return row;
}

uint32_t csv_list_File_count(const csv_run *run, csv_list_File l) {
  (void)run;
  (void)l;
  return 0;
}

csv_File csv_list_File_at(const csv_run *run, csv_list_File l, uint32_t i) {
  (void)run;
  (void)l;
  (void)i;
  csv_File f;
  memset(&f, 0, sizeof f);
  return f;
}

uint32_t csv_list_bool_count(const csv_run *run, csv_list_bool l) {
  (void)run;
  (void)l;
  return 2;
}

bool csv_list_bool_at(const csv_run *run, csv_list_bool l, uint32_t i) {
  (void)run;
  (void)l;
  return i == 1;
}

uint32_t csv_list_int_count(const csv_run *run, csv_list_int l) {
  (void)run;
  return l.at_ == 0 ? 0 : 2;
}

int32_t csv_list_int_at(const csv_run *run, csv_list_int l, uint32_t i) {
  (void)run;
  (void)l;
  return i < 2 ? (int32_t)(1 - i) : 0;
}

uint32_t csv_list_Stat_count(const csv_run *run, csv_list_Stat l) {
  (void)run;
  return l.at_ == 0 ? 0 : 1;
}

csv_Stat csv_list_Stat_at(const csv_run *run, csv_list_Stat l, uint32_t i) {
  (void)run;
  (void)l;
  csv_Stat s = {0, 0, 0.0, 0.0, 0.0};
  if (i == 0) {
    s.col = 1;
    s.count = 2;
    s.least = 7.0;
    s.greatest = 41.0;
    s.mean = 24.0;
  }
  return s;
}
