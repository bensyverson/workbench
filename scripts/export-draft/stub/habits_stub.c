/* A stub of habits.h: fixed answers in the right shapes, so a main written against the draft links and
 * runs. One habit, "Read", and the day the last step's clock read. */
#include "../habits.h"
#include "stub.h"

struct habits_run {
  int32_t today;
};

wb_status habits_open(void *buffer, size_t size, const wb_host *host, const wb_options *options,
                      habits_run **run) {
  (void)host;
  (void)options;
  if (run == NULL) return WB_BAD_CALL;
  habits_run *r = stub_place(buffer, size, HABITS_MEMORY_MIN);
  if (r == NULL) {
    *run = NULL;
    return WB_TOO_SMALL;
  }
  r->today = 0;
  *run = r;
  return WB_OK;
}

wb_status habits_step(habits_run *run, wb_WallTime now) {
  if (run == NULL) return WB_BAD_CALL;
  int64_t ms = now.epochMs + (int64_t)now.offsetMinutes * 60000;
  run->today = (int32_t)(ms / 86400000);
  return WB_OK;
}

wb_status habits_text(habits_run *run, wb_text *text) {
  if (run == NULL || text == NULL) return WB_BAD_CALL;
  *text = stub_text("day 20797, 1 habits; Read ......x current 1 longest 1");
  return WB_OK;
}

habits_State habits_state(const habits_run *run) {
  habits_State st;
  memset(&st, 0, sizeof st);
  st.habits.at_ = 1;
  st.rows.at_ = 1;
  st.next = 2;
  st.today = run->today;
  return st;
}

wb_trap habits_trap(const habits_run *run) {
  (void)run;
  return stub_no_trap();
}

wb_status habits_close(habits_run *run) { return run == NULL ? WB_BAD_CALL : WB_OK; }

wb_status habits_give_draft(habits_run *run, const char *value) {
  return run == NULL || value == NULL ? WB_BAD_CALL : WB_OK;
}
wb_status habits_give_add(habits_run *run) { return run == NULL ? WB_BAD_CALL : WB_OK; }
wb_status habits_give_check(habits_run *run, int32_t id, int32_t day) {
  if (run == NULL) return WB_BAD_CALL;
  return id < 0 || id > 1000000 || day < 0 || day > 1000000 ? WB_REFUSED : WB_OK;
}
wb_status habits_give_ask(habits_run *run, int32_t id) {
  if (run == NULL) return WB_BAD_CALL;
  return id < 0 || id > 1000000 ? WB_REFUSED : WB_OK;
}
wb_status habits_give_remove(habits_run *run, int32_t id) {
  if (run == NULL) return WB_BAD_CALL;
  return id < 0 || id > 1000000 ? WB_REFUSED : WB_OK;
}
wb_status habits_give_keep(habits_run *run) { return run == NULL ? WB_BAD_CALL : WB_OK; }

wb_text habits_String_text(const habits_run *run, habits_String s) {
  (void)run;
  return stub_text(s.at_ == 1 ? "Read" : "");
}

uint32_t habits_list_Habit_count(const habits_run *run, habits_list_Habit l) {
  (void)run;
  return l.at_ == 0 ? 0 : 1;
}

habits_Habit habits_list_Habit_at(const habits_run *run, habits_list_Habit l, uint32_t i) {
  (void)run;
  (void)l;
  habits_Habit h;
  memset(&h, 0, sizeof h);
  if (i == 0) {
    h.id = 1;
    h.name.at_ = 1;
    h.first = 693;
    h.words.at_ = 1;
  }
  return h;
}

uint32_t habits_list_Row_count(const habits_run *run, habits_list_Row l) {
  (void)run;
  return l.at_ == 0 ? 0 : 1;
}

habits_Row habits_list_Row_at(const habits_run *run, habits_list_Row l, uint32_t i) {
  (void)run;
  (void)l;
  habits_Row r;
  memset(&r, 0, sizeof r);
  if (i == 0) {
    r.id = 1;
    r.name.at_ = 1;
    r.done.at_ = 1;
    r.current = 1;
    r.longest = 1;
  }
  return r;
}

uint32_t habits_list_int_count(const habits_run *run, habits_list_int l) {
  (void)run;
  return l.at_ == 0 ? 0 : 1;
}

int32_t habits_list_int_at(const habits_run *run, habits_list_int l, uint32_t i) {
  (void)run;
  (void)l;
  return i == 0 ? 128 : 0;
}

uint32_t habits_list_bool_count(const habits_run *run, habits_list_bool l) {
  (void)run;
  return l.at_ == 0 ? 0 : 7;
}

bool habits_list_bool_at(const habits_run *run, habits_list_bool l, uint32_t i) {
  (void)run;
  (void)l;
  return i == 6;
}
