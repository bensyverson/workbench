/* A stub of b.h: fixed answers in the right shapes, so a main written against the draft links and runs.
 * Every collection holds one item; the tree is a node over two leaves. */
#include "../b.h"
#include "stub.h"

struct b_run {
  int32_t n;
  uint8_t raw[3];
};

wb_status b_open(void *buffer, size_t size, const wb_host *host, const wb_options *options, b_run **run) {
  (void)host;
  (void)options;
  if (run == NULL) return WB_BAD_CALL;
  b_run *r = stub_place(buffer, size, B_MEMORY_MIN);
  if (r == NULL) {
    *run = NULL;
    return WB_TOO_SMALL;
  }
  r->n = 0;
  r->raw[0] = 1;
  r->raw[1] = 2;
  r->raw[2] = 3;
  *run = r;
  return WB_OK;
}

wb_status b_step(b_run *run) {
  if (run == NULL) return WB_BAD_CALL;
  run->n++;
  return WB_OK;
}

wb_status b_text(b_run *run, wb_text *text) {
  if (run == NULL || text == NULL) return WB_BAD_CALL;
  *text = stub_text("n 1 gain 10");
  return WB_OK;
}

b_State b_state(const b_run *run) {
  b_State st;
  memset(&st, 0, sizeof st);
  st.n = run->n;
  st.osc.level = 2.0;
  st.osc.xs.at_ = 1;
  st.gain = 2.0;
  st.held = 10;
  st.tree.at_ = 1;
  st.seen.at_ = 1;
  st.counts.at_ = 1;
  st.pair._0 = 1;
  st.pair._1.at_ = 1;
  st.raw.at_ = 1;
  st.names.at_ = 1;
  st.cur.at_ = 2;
  st.table.at_ = 1;
  st.blobs.at_ = 1;
  st.c = 'x';
  st.opts.at_ = 1;
  st.grid.at_ = 1;
  st.by.at_ = 1;
  return st;
}

wb_trap b_trap(const b_run *run) {
  (void)run;
  return stub_no_trap();
}

wb_status b_close(b_run *run) { return run == NULL ? WB_BAD_CALL : WB_OK; }

wb_text b_String_text(const b_run *run, b_String s) {
  (void)run;
  static const char *const words[] = {"", "a", "lead", "gain"};
  return stub_text(s.at_ < 4 ? words[s.at_] : "");
}

uint32_t b_Bytes_count(const b_run *run, b_Bytes b) {
  (void)run;
  return b.at_ == 0 ? 0 : 3;
}
const uint8_t *b_Bytes_data(const b_run *run, b_Bytes b) { return b.at_ == 0 ? NULL : run->raw; }

b_Tree b_ref_Tree_get(const b_run *run, b_ref_Tree r) {
  b_Tree t;
  memset(&t, 0, sizeof t);
  if (r.at_ == 1) {
    t.is = b_Tree_node;
    t.node.l.at_ = 2;
    t.node.r.at_ = 3;
  } else {
    t.is = b_Tree_leaf;
    t.leaf.n = r.at_ == 2 ? run->n : 1;
  }
  return t;
}

static uint32_t one(uint32_t at) { return at == 0 ? 0 : 1; }

uint32_t b_list_int_count(const b_run *run, b_list_int l) { (void)run; return one(l.at_); }
int32_t b_list_int_at(const b_run *run, b_list_int l, uint32_t i) { (void)run; (void)l; return i == 0 ? 7 : 0; }
uint32_t b_list_String_count(const b_run *run, b_list_String l) { (void)run; return one(l.at_); }
b_String b_list_String_at(const b_run *run, b_list_String l, uint32_t i) {
  (void)run;
  (void)l;
  b_String s = {i == 0 ? 1u : 0u};
  return s;
}
uint32_t b_list_Blob_count(const b_run *run, b_list_Blob l) { (void)run; return one(l.at_); }
wb_Blob b_list_Blob_at(const b_run *run, b_list_Blob l, uint32_t i) {
  (void)run;
  (void)l;
  (void)i;
  return stub_blob();
}
uint32_t b_list_opt_int_count(const b_run *run, b_list_opt_int l) { (void)run; return one(l.at_); }
b_opt_int b_list_opt_int_at(const b_run *run, b_list_opt_int l, uint32_t i) {
  (void)run;
  (void)l;
  b_opt_int o = {i == 0, i == 0 ? 5 : 0};
  return o;
}
uint32_t b_list_f64_count(const b_run *run, b_list_f64 l) { (void)run; return one(l.at_); }
double b_list_f64_at(const b_run *run, b_list_f64 l, uint32_t i) { (void)run; (void)l; return i == 0 ? 0.5 : 0.0; }
uint32_t b_list_list_f64_count(const b_run *run, b_list_list_f64 l) { (void)run; return one(l.at_); }
b_list_f64 b_list_list_f64_at(const b_run *run, b_list_list_f64 l, uint32_t i) {
  (void)run;
  (void)l;
  b_list_f64 r = {i == 0 ? 1u : 0u};
  return r;
}
uint32_t b_set_int_count(const b_run *run, b_set_int s) { (void)run; return one(s.at_); }
int32_t b_set_int_at(const b_run *run, b_set_int s, uint32_t i) { (void)run; (void)s; return i == 0 ? 3 : 0; }
bool b_set_int_has(const b_run *run, b_set_int s, int32_t member) { (void)run; return s.at_ != 0 && member == 3; }

uint32_t b_map_String_int_count(const b_run *run, b_map_String_int m) { (void)run; return one(m.at_); }
b_String b_map_String_int_key(const b_run *run, b_map_String_int m, uint32_t i) {
  (void)run;
  (void)m;
  b_String s = {i == 0 ? 1u : 0u};
  return s;
}
int32_t b_map_String_int_value(const b_run *run, b_map_String_int m, uint32_t i) { (void)run; (void)m; return i == 0 ? 4 : 0; }
bool b_map_String_int_get(const b_run *run, b_map_String_int m, const char *key, int32_t *value) {
  (void)run;
  if (m.at_ == 0 || key == NULL || strcmp(key, "a") != 0) return false;
  if (value != NULL) *value = 4;
  return true;
}

uint32_t b_map_String_Key_value_count(const b_run *run, b_map_String_Key_value m) { (void)run; return one(m.at_); }
b_String b_map_String_Key_value_key(const b_run *run, b_map_String_Key_value m, uint32_t i) {
  (void)run;
  (void)m;
  b_String s = {i == 0 ? 3u : 0u};
  return s;
}
b_Key_value b_map_String_Key_value_value(const b_run *run, b_map_String_Key_value m, uint32_t i) {
  (void)run;
  (void)m;
  b_Key_value v;
  memset(&v, 0, sizeof v);
  v.is = b_Key_value_float;
  v.float_ = i == 0 ? 0.5 : 0.0;
  return v;
}
bool b_map_String_Key_value_get(const b_run *run, b_map_String_Key_value m, const char *key, b_Key_value *value) {
  if (m.at_ == 0 || key == NULL || strcmp(key, "gain") != 0) return false;
  if (value != NULL) *value = b_map_String_Key_value_value(run, m, 0);
  return true;
}

uint32_t b_map_Mode_list_String_count(const b_run *run, b_map_Mode_list_String m) { (void)run; return one(m.at_); }
b_Mode b_map_Mode_list_String_key(const b_run *run, b_map_Mode_list_String m, uint32_t i) {
  (void)run;
  (void)m;
  return i == 0 ? b_Mode_low : b_Mode_off;
}
b_list_String b_map_Mode_list_String_value(const b_run *run, b_map_Mode_list_String m, uint32_t i) {
  (void)run;
  (void)m;
  b_list_String l = {i == 0 ? 1u : 0u};
  return l;
}
bool b_map_Mode_list_String_get(const b_run *run, b_map_Mode_list_String m, b_Mode key, b_list_String *value) {
  if (m.at_ == 0 || key != b_Mode_low) return false;
  if (value != NULL) *value = b_map_Mode_list_String_value(run, m, 0);
  return true;
}
