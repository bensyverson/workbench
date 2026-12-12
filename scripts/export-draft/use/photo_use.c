/* Calls every function of photo.h once and prints what each answered (check.sh holds the names printed
 * to the header's prototypes). Included twice: the guard must hold. */
#include "../photo.h"
#include "../photo.h"

#include <stdio.h>

static _Alignas(16) unsigned char buffer[PHOTO_MEMORY_MIN + 64];

int main(void) {
  photo_run *run = NULL;
  printf("photo_open %d\n", (int)photo_open(buffer, sizeof buffer, NULL, NULL, &run));
  wb_Blob blob = {3, "0000000000000000000000000000000000000000000000000000000000000000"};
  printf("photo_give_source %d\n", (int)photo_give_source(run, "a.png", "image/png", &blob));
  printf("photo_give_brightness %d\n", (int)photo_give_brightness(run, 40));
  printf("photo_give_contrast %d\n", (int)photo_give_contrast(run, 0));
  printf("photo_give_blur %d\n", (int)photo_give_blur(run, 31));
  printf("photo_give_gray %d\n", (int)photo_give_gray(run, false));
  printf("photo_give_reset %d\n", (int)photo_give_reset(run));
  printf("photo_give_save %d\n", (int)photo_give_save(run));
  printf("photo_step %d\n", (int)photo_step(run));
  wb_text text;
  printf("photo_text %d \"%.*s\"\n", (int)photo_text(run, &text), (int)text.len, text.utf8);
  photo_State st = photo_state(run);
  printf("photo_state %dx%d phase=%d blob=%d\n", (int)st.width, (int)st.height, (int)st.phase, (int)st.blob.has);
  printf("photo_trap kind=%d\n", (int)photo_trap(run).kind);
  wb_text name = photo_String_text(run, st.name);
  printf("photo_String_text \"%.*s\"\n", (int)name.len, name.utf8);
  printf("photo_Bytes_count %u\n", photo_Bytes_count(run, st.shown));
  const uint8_t *px = photo_Bytes_data(run, st.shown);
  printf("photo_Bytes_data first=%d\n", px == NULL ? -1 : (int)px[0]);
  printf("photo_close %d\n", (int)photo_close(run));
  return 0;
}
