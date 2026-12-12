/* Helpers for the stub libraries: fixed answers, so a main that calls every function links and runs.
 * Nothing here is the design; a stub answers as the real run would in shape only. */
#ifndef STUB_H
#define STUB_H

#include <stdint.h>
#include <string.h>

#include "../wb.h"

static inline wb_text stub_text(const char *s) {
  wb_text t = {s, strlen(s)};
  return t;
}

static inline wb_trap stub_no_trap(void) {
  wb_trap t = {WB_TRAP_NONE, "", "", 0, 0, ""};
  return t;
}

static inline wb_Blob stub_blob(void) {
  wb_Blob b = {3, "0000000000000000000000000000000000000000000000000000000000000000"};
  return b;
}

/* Where a run object goes in the caller's buffer: 16-aligned, or NULL when `min` bytes do not fit. */
static inline void *stub_place(void *buffer, size_t size, size_t min) {
  uintptr_t at = ((uintptr_t)buffer + 15u) & ~(uintptr_t)15u;
  size_t lost = (size_t)(at - (uintptr_t)buffer);
  if (buffer == NULL || size < lost || size - lost < min) return NULL;
  return (void *)at;
}

#endif
