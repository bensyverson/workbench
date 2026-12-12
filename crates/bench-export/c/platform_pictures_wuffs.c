/* platform_pictures_wuffs.c: Wuffs (vendor/wuffs-v0.4.c, release v0.4.0-alpha.12) behind wbp_wuffs_decode.
 * Only the PNG and JPEG decoders and what they use are compiled (WUFFS_CONFIG__MODULE__*), and every
 * Wuffs function that can be is static (what stays visible is named `wuffs_*` or `_sizeof__wuffs_*`; the
 * object has no writable data). Compile it without -Werror: the vendored file's own pragmas quiet what
 * it generates, a newer compiler may still say more. */
#define WUFFS_IMPLEMENTATION
#define WUFFS_CONFIG__STATIC_FUNCTIONS
#define WUFFS_CONFIG__MODULES
#define WUFFS_CONFIG__MODULE__BASE
#define WUFFS_CONFIG__MODULE__ADLER32
#define WUFFS_CONFIG__MODULE__CRC32
#define WUFFS_CONFIG__MODULE__DEFLATE
#define WUFFS_CONFIG__MODULE__ZLIB
#define WUFFS_CONFIG__MODULE__PNG
#define WUFFS_CONFIG__MODULE__JPEG
#include "vendor/wuffs-v0.4.c"

#include "platform_pictures.h"

wbp_codec_status wbp_wuffs_decode(const uint8_t *bytes, size_t len, int is_png, uint64_t most_pixels,
                                  uint32_t *width, uint32_t *height, uint8_t **rgba, const char **why) {
  wuffs_base__image_decoder *dec = is_png ? wuffs_png__decoder__alloc_as__wuffs_base__image_decoder()
                                          : wuffs_jpeg__decoder__alloc_as__wuffs_base__image_decoder();
  wuffs_base__io_buffer src;
  wuffs_base__image_config ic;
  wuffs_base__status st;
  wuffs_base__pixel_config pc;
  wuffs_base__pixel_buffer pb;
  wuffs_base__range_ii_u64 wr;
  uint8_t *pixels = NULL, *work = NULL;
  uint64_t w, h, pixel_bytes;
  if (dec == NULL) {
    *why = "out of memory";
    return WBP_CODEC_FAILED;
  }
  /* the whole file, closed: a truncated one is an error, never a wait for more */
  src = wuffs_base__ptr_u8__reader((uint8_t *)bytes, len, true);
  ic = wuffs_base__null_image_config();
  st = wuffs_base__image_decoder__decode_image_config(dec, &ic, &src);
  if (st.repr != NULL) {
    *why = wuffs_base__status__message(&st);
    free(dec);
    return WBP_CODEC_FAILED;
  }
  w = wuffs_base__pixel_config__width(&ic.pixcfg);
  h = wuffs_base__pixel_config__height(&ic.pixcfg);
  if (w == 0 || h == 0) {
    *why = "the picture has no pixels";
    free(dec);
    return WBP_CODEC_FAILED;
  }
  /* both sides are at most 0xFFFFFF, so the product fits 48 bits */
  if (w * h > most_pixels) {
    free(dec);
    return WBP_CODEC_TOO_LARGE;
  }
  pixel_bytes = w * h * 4;
  if (pixel_bytes > (uint64_t)SIZE_MAX) {
    free(dec);
    return WBP_CODEC_TOO_LARGE;
  }
  wr = wuffs_base__image_decoder__workbuf_len(dec);
  if (wuffs_base__range_ii_u64__is_empty(&wr) || wr.max_incl > (uint64_t)SIZE_MAX) {
    *why = "the picture needs more working memory than this build offers";
    free(dec);
    return WBP_CODEC_FAILED;
  }
  pixels = (uint8_t *)malloc((size_t)pixel_bytes);
  work = (uint8_t *)malloc(wr.max_incl > 0 ? (size_t)wr.max_incl : 1);
  if (pixels == NULL || work == NULL) {
    *why = "out of memory";
    free(pixels);
    free(work);
    free(dec);
    return WBP_CODEC_FAILED;
  }
  pc = wuffs_base__null_pixel_config();
  wuffs_base__pixel_config__set(&pc, WUFFS_BASE__PIXEL_FORMAT__RGBA_NONPREMUL,
                                WUFFS_BASE__PIXEL_SUBSAMPLING__NONE, (uint32_t)w, (uint32_t)h);
  pb = wuffs_base__null_pixel_buffer();
  st = wuffs_base__pixel_buffer__set_from_slice(&pb, &pc,
                                                wuffs_base__make_slice_u8(pixels, (size_t)pixel_bytes));
  if (st.repr == NULL) {
    st = wuffs_base__image_decoder__decode_frame(dec, &pb, &src, WUFFS_BASE__PIXEL_BLEND__SRC,
                                                 wuffs_base__make_slice_u8(work, (size_t)wr.max_incl),
                                                 NULL);
  }
  free(work);
  free(dec);
  if (st.repr != NULL) {
    *why = wuffs_base__status__message(&st);
    free(pixels);
    return WBP_CODEC_FAILED;
  }
  *width = (uint32_t)w;
  *height = (uint32_t)h;
  *rgba = pixels;
  return WBP_CODEC_OK;
}
