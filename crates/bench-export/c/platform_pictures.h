/* platform_pictures.h: the picture platform function of the C export: the host table's `decode` and
 * `encode` slots (wb.h), over Wuffs (PNG and JPEG decode) and stb_image_write (PNG and JPEG encode).
 * Fill the slots with these two functions:
 *
 *     host.decode = wbp_decode;
 *     host.encode = wbp_encode;
 *
 * A build that offers pictures compiles platform_pictures.c, platform_pictures_wuffs.c and
 * platform_pictures_stb.c (the last two include the vendored files of vendor/: they are large, and
 * only they need `-std=c99` or later without -Werror). A build whose Programs make no Decode or Encode
 * request compiles none of the three, and nothing else refers to them: the host table's slots stay NULL
 * and a request is answered .refused(.notOffered).
 *
 * THE ALLOCATION, all of it. Both slots allocate with malloc: decode the decoded picture and the
 * decoder's own state and work buffer (freed before it returns), encode the file's bytes and, for a
 * JPEG, the picture without its alpha. The answer's block is the caller's to free; every failure path
 * frees what it took. No file-scope mutable object exists, and the slots read only their arguments
 * (`ctx` is unused), so they are safe to call from any thread. */
#ifndef WB_PLATFORM_PICTURES_H
#define WB_PLATFORM_PICTURES_H

#include <stddef.h>
#include <stdint.h>

#include "wb.h"

/* The most pixels a picture may have, decoded or encoded (wb_host::MOST_PIXELS): past it the answer is
 * WB_TOO_LARGE. */
#define WBP_MOST_PIXELS ((uint64_t)1 << 26)

/* One blob and so one Decode answer: width * height * 4 past this is WB_TOO_LARGE (bench/HOST.md
 * [host.blob-cap]; the same number as WB_CLI_BLOB_CAP, 128 MiB). */
#define WBP_BLOB_CAP ((uint64_t)128 * 1024 * 1024)

wb_outcome wbp_decode(void *ctx, const uint8_t *bytes, size_t len, uint32_t fit, wb_picture *out,
                      char *why, size_t why_cap);
wb_outcome wbp_encode(void *ctx, const wb_picture *picture, wb_picture_format format, int quality,
                      uint8_t **out, size_t *out_len, char *why, size_t why_cap);

/* The two vendored codecs, each in a file of its own (internal: platform_pictures.c calls them). */

/* Wuffs: the PNG or JPEG in `bytes` as RGBA, not premultiplied, 8 bits a channel. */
typedef enum {
  WBP_CODEC_OK = 0,
  WBP_CODEC_TOO_LARGE, /* more than `most_pixels` pixels (found from the header; nothing allocated) */
  WBP_CODEC_FAILED     /* `*why` is the codec's own words, static */
} wbp_codec_status;

wbp_codec_status wbp_wuffs_decode(const uint8_t *bytes, size_t len, int is_png, uint64_t most_pixels,
                                  uint32_t *width, uint32_t *height, uint8_t **rgba, const char **why);

/* stb_image_write: `*out` is a malloc'd block of `*out_len` bytes. */
wbp_codec_status wbp_stb_png(const uint8_t *rgba, uint32_t width, uint32_t height, uint8_t **out,
                             size_t *out_len, const char **why);
/* `rgb` is width * height * 3 bytes. */
wbp_codec_status wbp_stb_jpeg(const uint8_t *rgb, uint32_t width, uint32_t height, int quality,
                              uint8_t **out, size_t *out_len, const char **why);

#endif
