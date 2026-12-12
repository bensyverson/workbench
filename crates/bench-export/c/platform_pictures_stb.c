/* platform_pictures_stb.c: stb_image_write (vendor/stb_image_write.h, v1.19) behind wbp_stb_png and
 * wbp_stb_jpeg. No stdio, every stb function static: this file adds two symbols to a link. The vendored
 * header defines static functions this glue does not call (the other formats' wrappers and the flip
 * setter), and -Wall warns of those; the warning is switched off for the include alone, with the
 * diagnostic pragma both clang and gcc understand, so this file builds warning-free as printed. The
 * header's four writable setting ints stay writable: they are plain `static int` in the header with no
 * macro that could make them const, and the file is never edited. */
#include <stdlib.h>
#include <string.h>

#pragma GCC diagnostic push
#pragma GCC diagnostic ignored "-Wunused-function"
#define STB_IMAGE_WRITE_IMPLEMENTATION
#define STB_IMAGE_WRITE_STATIC
#define STBI_WRITE_NO_STDIO
#include "vendor/stb_image_write.h"
#pragma GCC diagnostic pop

#include "platform_pictures.h"

wbp_codec_status wbp_stb_png(const uint8_t *rgba, uint32_t width, uint32_t height, uint8_t **out,
                             size_t *out_len, const char **why) {
  int n = 0;
  unsigned char *png;
  /* a side that does not fit an int is past the pixel limit the caller already applied */
  if (width > 0x7fffffffu / 4 || height > 0x7fffffffu) {
    *why = "the picture is too wide to write";
    return WBP_CODEC_TOO_LARGE;
  }
  png = stbi_write_png_to_mem(rgba, (int)(width * 4), (int)width, (int)height, 4, &n);
  if (png == NULL || n <= 0) {
    free(png);
    *why = "the PNG could not be written";
    return WBP_CODEC_FAILED;
  }
  *out = png;
  *out_len = (size_t)n;
  return WBP_CODEC_OK;
}

typedef struct {
  uint8_t *bytes;
  size_t len, cap;
  int failed;
} sink;

static void append(void *context, void *data, int size) {
  sink *s = (sink *)context;
  if (s->failed || size <= 0) return;
  if (s->len + (size_t)size > s->cap) {
    size_t cap = s->cap ? s->cap : 4096;
    uint8_t *next;
    while (cap < s->len + (size_t)size) cap *= 2;
    next = (uint8_t *)realloc(s->bytes, cap);
    if (next == NULL) {
      s->failed = 1;
      return;
    }
    s->bytes = next;
    s->cap = cap;
  }
  memcpy(s->bytes + s->len, data, (size_t)size);
  s->len += (size_t)size;
}

wbp_codec_status wbp_stb_jpeg(const uint8_t *rgb, uint32_t width, uint32_t height, int quality,
                              uint8_t **out, size_t *out_len, const char **why) {
  sink s = {NULL, 0, 0, 0};
  int ok;
  if (width > 65535u || height > 65535u) {
    *why = "a JPEG is at most 65,535 pixels on a side";
    return WBP_CODEC_TOO_LARGE;
  }
  ok = stbi_write_jpg_to_func(append, &s, (int)width, (int)height, 3, rgb, quality);
  if (!ok || s.failed || s.len == 0) {
    free(s.bytes);
    *why = "the JPEG could not be written";
    return WBP_CODEC_FAILED;
  }
  *out = s.bytes;
  *out_len = s.len;
  return WBP_CODEC_OK;
}
