/* platform_pictures.c: the host table's decode and encode slots. The policy is here and matches the
 * Rust host's (crates/wb-cli/src/pictures.rs, the oracle of this file's tests): the formats by the
 * file's content, the size limits, a JPEG's EXIF orientation, `fit`'s box average and the JPEG
 * writer's alpha over black. The codecs are the vendored ones (platform_pictures_wuffs.c, _stb.c). */
#include "platform_pictures.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static void say(char *why, size_t cap, const char *a, const char *b) {
  if (why != NULL && cap > 0) snprintf(why, cap, "%s%s", a, b);
}

/* ---- the EXIF orientation of a JPEG (1 to 8; 1 when there is none) ---- */

static int u16_at(const uint8_t *t, size_t n, size_t at, int little, uint32_t *v) {
  if (at > n || n - at < 2) return 0;
  *v = little ? (uint32_t)t[at] | (uint32_t)t[at + 1] << 8 : (uint32_t)t[at] << 8 | t[at + 1];
  return 1;
}

static int u32_at(const uint8_t *t, size_t n, size_t at, int little, uint32_t *v) {
  if (at > n || n - at < 4) return 0;
  *v = little ? (uint32_t)t[at] | (uint32_t)t[at + 1] << 8 | (uint32_t)t[at + 2] << 16 |
                    (uint32_t)t[at + 3] << 24
              : (uint32_t)t[at] << 24 | (uint32_t)t[at + 1] << 16 | (uint32_t)t[at + 2] << 8 | t[at + 3];
  return 1;
}

/* The Orientation tag (0x0112) of a TIFF block's first directory. */
static uint32_t tiff_orientation(const uint8_t *t, size_t n) {
  int little;
  uint32_t dir, entries, i, tag, value;
  if (n < 8) return 1;
  if (t[0] == 'I' && t[1] == 'I') {
    little = 1;
  } else if (t[0] == 'M' && t[1] == 'M') {
    little = 0;
  } else {
    return 1;
  }
  if (!u32_at(t, n, 4, little, &dir) || !u16_at(t, n, dir, little, &entries)) return 1;
  for (i = 0; i < entries; i++) {
    size_t at = (size_t)dir + 2 + (size_t)i * 12;
    if (!u16_at(t, n, at, little, &tag)) return 1;
    if (tag == 0x0112) return u16_at(t, n, at + 8, little, &value) ? value : 1;
  }
  return 1;
}

/* Walks the JPEG's markers up to the scan and takes the first Exif block's orientation. */
static uint32_t jpeg_orientation(const uint8_t *b, size_t n) {
  size_t at = 2;
  while (at + 4 <= n) {
    uint8_t marker;
    size_t seg;
    if (b[at] != 0xff) return 1;
    while (at < n && b[at] == 0xff) at++; /* fill bytes */
    if (at >= n) return 1;
    marker = b[at++];
    if (marker == 0xda || marker == 0xd9) return 1; /* the scan or the end: no Exif follows */
    if (marker == 0x01 || (marker >= 0xd0 && marker <= 0xd7)) continue; /* no length */
    if (at + 2 > n) return 1;
    seg = (size_t)b[at] << 8 | b[at + 1];
    if (seg < 2 || at + seg > n) return 1;
    if (marker == 0xe1 && seg >= 2 + 6 && memcmp(b + at + 2, "Exif\0\0", 6) == 0) {
      return tiff_orientation(b + at + 8, seg - 8);
    }
    at += seg;
  }
  return 1;
}

/* ---- fit and orientation, on RGBA ---- */

static void fitted(uint32_t w, uint32_t h, uint32_t fit, uint32_t *ow, uint32_t *oh) {
  uint64_t lng = w > h ? w : h;
  uint64_t a, b;
  if (fit == 0 || lng <= fit) {
    *ow = w;
    *oh = h;
    return;
  }
  /* the nearest whole number to side * fit / long, at least 1 */
  a = ((uint64_t)w * fit + lng / 2) / lng;
  b = ((uint64_t)h * fit + lng / 2) / lng;
  *ow = a > 0 ? (uint32_t)a : 1;
  *oh = b > 0 ? (uint32_t)b : 1;
}

/* The picture with its longer side at most `fit`: each pixel the average of the block it stands for,
 * colors weighted by their alpha. Takes `rgba`; answers the new block (NULL: out of memory). */
static uint8_t *scaled(uint8_t *rgba, uint32_t *width, uint32_t *height, uint32_t fit) {
  uint32_t w = *width, h = *height, nw, nh, x, y;
  uint8_t *out;
  fitted(w, h, fit, &nw, &nh);
  if (nw == w && nh == h) return rgba;
  out = (uint8_t *)malloc((size_t)nw * nh * 4);
  if (out == NULL) {
    free(rgba);
    return NULL;
  }
  for (y = 0; y < nh; y++) {
    uint64_t r0 = (uint64_t)y * h / nh, r1 = (uint64_t)(y + 1) * h / nh;
    if (r1 < r0 + 1) r1 = r0 + 1;
    for (x = 0; x < nw; x++) {
      uint64_t c0 = (uint64_t)x * w / nw, c1 = (uint64_t)(x + 1) * w / nw;
      uint64_t color[3] = {0, 0, 0}, alpha = 0, count = 0, sy, sx;
      uint8_t *dst = out + ((size_t)y * nw + x) * 4;
      int k;
      if (c1 < c0 + 1) c1 = c0 + 1;
      for (sy = r0; sy < r1; sy++) {
        for (sx = c0; sx < c1; sx++) {
          const uint8_t *p = rgba + (sy * w + sx) * 4;
          uint64_t a = p[3];
          color[0] += p[0] * a;
          color[1] += p[1] * a;
          color[2] += p[2] * a;
          alpha += a;
          count++;
        }
      }
      for (k = 0; k < 3; k++) dst[k] = alpha ? (uint8_t)((color[k] + alpha / 2) / alpha) : 0;
      dst[3] = (uint8_t)((alpha + count / 2) / count);
    }
  }
  free(rgba);
  *width = nw;
  *height = nh;
  return out;
}

/* The picture turned and mirrored so that it is the way up its EXIF `orientation` says. Takes `rgba`. */
static uint8_t *oriented(uint8_t *rgba, uint32_t *width, uint32_t *height, uint32_t orientation) {
  uint32_t w = *width, h = *height, nw, nh, x, y;
  uint8_t *out;
  if (orientation < 2 || orientation > 8) return rgba;
  nw = orientation >= 5 ? h : w; /* 5 to 8 stand the picture on its side */
  nh = orientation >= 5 ? w : h;
  out = (uint8_t *)malloc((size_t)nw * nh * 4);
  if (out == NULL) {
    free(rgba);
    return NULL;
  }
  for (y = 0; y < nh; y++) {
    for (x = 0; x < nw; x++) {
      uint32_t sx, sy;
      switch (orientation) {
        case 2: sx = w - 1 - x; sy = y; break;
        case 3: sx = w - 1 - x; sy = h - 1 - y; break;
        case 4: sx = x; sy = h - 1 - y; break;
        case 5: sx = y; sy = x; break;
        case 6: sx = y; sy = h - 1 - x; break;
        case 7: sx = w - 1 - y; sy = h - 1 - x; break;
        default: sx = w - 1 - y; sy = x; break;
      }
      memcpy(out + ((size_t)y * nw + x) * 4, rgba + ((size_t)sy * w + sx) * 4, 4);
    }
  }
  free(rgba);
  *width = nw;
  *height = nh;
  return out;
}

/* ---- the slots ---- */

wb_outcome wbp_decode(void *ctx, const uint8_t *bytes, size_t len, uint32_t fit, wb_picture *out,
                      char *why, size_t why_cap) {
  static const uint8_t png_magic[8] = {0x89, 'P', 'N', 'G', '\r', '\n', 0x1a, '\n'};
  int is_png;
  const char *reason = "";
  uint32_t w = 0, h = 0, orientation = 1;
  uint8_t *rgba = NULL;
  uint64_t most = WBP_MOST_PIXELS;
  wbp_codec_status st;
  (void)ctx;
  out->width = out->height = 0;
  out->rgba = NULL;
  if (bytes == NULL) len = 0;
  is_png = len >= 8 && memcmp(bytes, png_magic, 8) == 0;
  if (!is_png && !(len >= 3 && bytes[0] == 0xff && bytes[1] == 0xd8 && bytes[2] == 0xff)) {
    say(why, why_cap, "not a PNG or JPEG: this host reads no other picture", "");
    return WB_FAILED;
  }
  /* A picture kept at its size must fit one blob; one that `fit` scales may be larger at the source. */
  if (fit == 0 && WBP_BLOB_CAP / 4 < most) most = WBP_BLOB_CAP / 4;
  st = wbp_wuffs_decode(bytes, len, is_png, most, &w, &h, &rgba, &reason);
  if (st == WBP_CODEC_TOO_LARGE) return WB_TOO_LARGE;
  if (st != WBP_CODEC_OK) {
    say(why, why_cap, is_png ? "not a readable PNG: " : "not a readable JPEG: ", reason);
    return WB_FAILED;
  }
  if (!is_png) orientation = jpeg_orientation(bytes, len);
  rgba = scaled(rgba, &w, &h, fit);
  if (rgba != NULL) rgba = oriented(rgba, &w, &h, orientation);
  if (rgba == NULL) {
    say(why, why_cap, "out of memory", "");
    return WB_FAILED;
  }
  if ((uint64_t)w * h * 4 > WBP_BLOB_CAP) {
    free(rgba);
    return WB_TOO_LARGE;
  }
  out->width = w;
  out->height = h;
  out->rgba = rgba;
  return WB_DONE;
}

wb_outcome wbp_encode(void *ctx, const wb_picture *picture, wb_picture_format format, int quality,
                      uint8_t **out, size_t *out_len, char *why, size_t why_cap) {
  const char *reason = "";
  wbp_codec_status st;
  uint64_t pixels;
  (void)ctx;
  *out = NULL;
  *out_len = 0;
  if (picture == NULL || picture->width == 0 || picture->height == 0 || picture->rgba == NULL) {
    say(why, why_cap, "the picture has no pixels", "");
    return WB_FAILED;
  }
  pixels = (uint64_t)picture->width * picture->height;
  if (pixels > WBP_MOST_PIXELS) return WB_TOO_LARGE;
  if (format == WB_PICTURE_PNG) {
    st = wbp_stb_png(picture->rgba, picture->width, picture->height, out, out_len, &reason);
  } else if (format == WB_PICTURE_JPEG) {
    size_t i, n = (size_t)pixels;
    uint8_t *rgb;
    if (picture->width > 65535u || picture->height > 65535u) return WB_TOO_LARGE;
    rgb = (uint8_t *)malloc(n * 3);
    if (rgb == NULL) {
      say(why, why_cap, "out of memory", "");
      return WB_FAILED;
    }
    /* a JPEG keeps no alpha: a clear pixel is written over black */
    for (i = 0; i < n; i++) {
      uint32_t a = picture->rgba[i * 4 + 3], k;
      for (k = 0; k < 3; k++) rgb[i * 3 + k] = (uint8_t)((picture->rgba[i * 4 + k] * a + 127) / 255);
    }
    if (quality < 1) quality = 1;
    if (quality > 100) quality = 100;
    st = wbp_stb_jpeg(rgb, picture->width, picture->height, quality, out, out_len, &reason);
    free(rgb);
  } else {
    say(why, why_cap, "not a picture format this host writes", "");
    return WB_FAILED;
  }
  if (st == WBP_CODEC_TOO_LARGE) return WB_TOO_LARGE;
  if (st != WBP_CODEC_OK) {
    say(why, why_cap, reason, "");
    return WB_FAILED;
  }
  return WB_DONE;
}
