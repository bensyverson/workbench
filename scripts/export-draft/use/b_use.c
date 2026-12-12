/* Calls every function of b.h once and prints what each answered (check.sh holds the names printed to
 * the header's prototypes). Included twice: the guard must hold. */
#include "../b.h"
#include "../b.h"

#include <stdio.h>

static _Alignas(16) unsigned char buffer[B_MEMORY_MIN + 64];

static void show(const char *what, wb_text t) { printf("%s \"%.*s\"\n", what, (int)t.len, t.utf8); }

int main(void) {
  b_run *run = NULL;
  printf("b_open %d\n", (int)b_open(buffer, sizeof buffer, NULL, NULL, &run));
  printf("b_step %d\n", (int)b_step(run));
  wb_text text;
  printf("b_text %d\n", (int)b_text(run, &text));
  show("text", text);
  b_State st = b_state(run);
  printf("b_state n=%d c=%u short_=%d mode=%d maybe.has=%d\n", (int)st.n, st.c, (int)st.short_, (int)st.mode,
         (int)st.maybe.has);
  printf("b_trap kind=%d\n", (int)b_trap(run).kind);
  show("b_String_text", b_String_text(run, st.pair._1));
  printf("b_Bytes_count %u\n", b_Bytes_count(run, st.raw));
  printf("b_Bytes_data last=%d\n", (int)b_Bytes_data(run, st.raw)[2]);
  b_Tree t = b_ref_Tree_get(run, st.tree);
  if (t.is == b_Tree_node) {
    b_Tree l = b_ref_Tree_get(run, t.node.l);
    printf("b_ref_Tree_get node, left leaf n=%d\n", (int)l.leaf.n);
  }
  printf("b_list_int_count %u\n", b_list_int_count(run, st.osc.xs));
  printf("b_list_int_at %d\n", (int)b_list_int_at(run, st.osc.xs, 0));
  printf("b_list_String_count %u\n", b_list_String_count(run, st.names));
  show("b_list_String_at", b_String_text(run, b_list_String_at(run, st.names, 0)));
  printf("b_list_Blob_count %u\n", b_list_Blob_count(run, st.blobs));
  printf("b_list_Blob_at size=%lld\n", (long long)b_list_Blob_at(run, st.blobs, 0).size);
  printf("b_list_opt_int_count %u\n", b_list_opt_int_count(run, st.opts));
  b_opt_int o = b_list_opt_int_at(run, st.opts, 0);
  printf("b_list_opt_int_at has=%d value=%d\n", (int)o.has, (int)o.value);
  printf("b_list_list_f64_count %u\n", b_list_list_f64_count(run, st.grid));
  b_list_f64 row = b_list_list_f64_at(run, st.grid, 0);
  printf("b_list_list_f64_at %u\n", b_list_f64_count(run, row));
  printf("b_list_f64_count %u\n", b_list_f64_count(run, row));
  printf("b_list_f64_at %g\n", b_list_f64_at(run, row, 0));
  printf("b_set_int_count %u\n", b_set_int_count(run, st.seen));
  printf("b_set_int_at %d\n", (int)b_set_int_at(run, st.seen, 0));
  printf("b_set_int_has %d\n", (int)b_set_int_has(run, st.seen, 3));
  printf("b_map_String_int_count %u\n", b_map_String_int_count(run, st.counts));
  show("b_map_String_int_key", b_String_text(run, b_map_String_int_key(run, st.counts, 0)));
  printf("b_map_String_int_value %d\n", (int)b_map_String_int_value(run, st.counts, 0));
  int32_t count = 0;
  printf("b_map_String_int_get %d %d\n", (int)b_map_String_int_get(run, st.counts, "a", &count), (int)count);
  printf("b_map_String_Key_value_count %u\n", b_map_String_Key_value_count(run, st.table));
  show("b_map_String_Key_value_key", b_String_text(run, b_map_String_Key_value_key(run, st.table, 0)));
  b_Key_value v = b_map_String_Key_value_value(run, st.table, 0);
  printf("b_map_String_Key_value_value is=%d float_=%g\n", (int)v.is, v.float_);
  printf("b_map_String_Key_value_get %d\n", (int)b_map_String_Key_value_get(run, st.table, "gain", &v));
  printf("b_map_Mode_list_String_count %u\n", b_map_Mode_list_String_count(run, st.by));
  printf("b_map_Mode_list_String_key %d\n", (int)b_map_Mode_list_String_key(run, st.by, 0));
  b_list_String words = b_map_Mode_list_String_value(run, st.by, 0);
  printf("b_map_Mode_list_String_value %u\n", b_list_String_count(run, words));
  printf("b_map_Mode_list_String_get %d\n", (int)b_map_Mode_list_String_get(run, st.by, b_Mode_low, &words));
  printf("b_close %d\n", (int)b_close(run));
  return 0;
}
