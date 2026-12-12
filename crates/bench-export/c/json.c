/* The JSON codec of a state type. See json.h; the forms are bench_rt::json's over wb_base::json's.
 *
 * A value is held as a small tree (bj_value) built from the caller's allocator: bj_write reads the
 * memory through the descriptor table into a tree and writes it canonically, bj_read parses text into
 * a tree and lays it out in memory. The number text, the escapes, the key order, the parser's refusals
 * and the reader's error paths are wb_base::json and bench_rt::json's, ported. */
#include "json.h"

#include <math.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* The end of a derived field's path in the table's `paths` pool (c/hash.h). */
#define BJ_PATH_END 0xFFFFFFFFu

/* ---- the value tree ---- */

enum { V_NULL, V_BOOL, V_NUM, V_STR, V_ARR, V_OBJ };

typedef struct bj_value bj_value;
typedef struct bj_entry {
  char *k;
  bj_value *v;
} bj_entry;

struct bj_value {
  uint8_t t;
  uint8_t pad[7];
  union {
    int b;
    double num;
    struct {
      uint8_t *s;
      uint32_t len;
    } str;
    struct {
      bj_value **v;
      uint32_t n;
      uint32_t cap;
    } arr;
    struct {
      bj_entry *e;
      uint32_t n;
      uint32_t cap;
    } obj;
  } u;
};

typedef struct {
  bj_alloc alloc;
  void *ctx;
} arena;

static void *az(arena *a, size_t n) {
  n = (n + 7u) & (size_t)~7u;
  return a->alloc(a->ctx, n);
}

static bj_value *vnew(arena *a) {
  bj_value *v = az(a, sizeof *v);
  if (v) memset(v, 0, sizeof *v);
  return v;
}

/* A string value from len bytes (copied, NUL-terminated for sorting and comparing). */
static bj_value *vstr(arena *a, const char *s, uint32_t len) {
  bj_value *v = vnew(a);
  uint8_t *copy;
  if (!v) return 0;
  copy = az(a, (size_t)len + 1u);
  if (!copy) return 0;
  memcpy(copy, s, len);
  copy[len] = 0;
  v->t = V_STR;
  v->u.str.s = copy;
  v->u.str.len = len;
  return v;
}

static bj_value *vnum(arena *a, double x) {
  bj_value *v = vnew(a);
  if (!v) return 0;
  v->t = V_NUM;
  v->u.num = x;
  return v;
}

/* Append to an array, growing by taking a new block from the arena (the old is left behind). */
static int arr_push(arena *a, bj_value *arr, bj_value *item) {
  uint32_t cap = arr->u.arr.cap;
  if (arr->u.arr.n == cap) {
    bj_value **next;
    uint32_t ncap = cap ? cap * 2u : 4u;
    next = az(a, (size_t)ncap * sizeof *next);
    if (!next) return 0;
    if (arr->u.arr.n) memcpy(next, arr->u.arr.v, (size_t)arr->u.arr.n * sizeof *next);
    arr->u.arr.v = next;
    arr->u.arr.cap = ncap;
  }
  arr->u.arr.v[arr->u.arr.n++] = item;
  return 1;
}

static int obj_push(arena *a, bj_value *obj, char *k, bj_value *v) {
  uint32_t cap = obj->u.obj.cap;
  if (obj->u.obj.n == cap) {
    bj_entry *next;
    uint32_t ncap = cap ? cap * 2u : 4u;
    next = az(a, (size_t)ncap * sizeof *next);
    if (!next) return 0;
    if (obj->u.obj.n) memcpy(next, obj->u.obj.e, (size_t)obj->u.obj.n * sizeof *next);
    obj->u.obj.e = next;
    obj->u.obj.cap = ncap;
  }
  obj->u.obj.e[obj->u.obj.n].k = k;
  obj->u.obj.e[obj->u.obj.n].v = v;
  obj->u.obj.n++;
  return 1;
}

/* ---- UTF-8 decoding and the UTF-16 code-unit key order ---- */

/* The next code point at *p, advancing *p over it. The text is valid UTF-8 (the parser checked). */
static uint32_t utf8_next(const uint8_t **p) {
  const uint8_t *s = *p;
  uint8_t c = *s;
  uint32_t cp;
  int extra;
  if (c < 0x80u) {
    *p = s + 1;
    return c;
  } else if ((c & 0xe0u) == 0xc0u) {
    cp = c & 0x1fu;
    extra = 1;
  } else if ((c & 0xf0u) == 0xe0u) {
    cp = c & 0x0fu;
    extra = 2;
  } else {
    cp = c & 0x07u;
    extra = 3;
  }
  while (extra-- > 0) cp = (cp << 6) | (*++s & 0x3fu);
  *p = s + 1;
  return cp;
}

/* Whether the n bytes are complete, well-formed UTF-8: no overlong form, no surrogate, no code
 * point past U+10FFFF, no sequence split at the end (a string run never splits one, so the runs
 * between escapes can each be checked on their own). */
static int utf8_ok(const uint8_t *p, uint32_t n) {
  uint32_t i = 0;
  while (i < n) {
    uint8_t c = p[i];
    uint32_t need, cp, j;
    if (c < 0x80u) {
      i++;
      continue;
    }
    if ((c & 0xe0u) == 0xc0u) {
      if (c < 0xc2u) return 0; /* an overlong two-byte form */
      need = 1;
      cp = c & 0x1fu;
    } else if ((c & 0xf0u) == 0xe0u) {
      need = 2;
      cp = c & 0x0fu;
    } else if ((c & 0xf8u) == 0xf0u) {
      need = 3;
      cp = c & 0x07u;
    } else {
      return 0; /* a continuation byte where a lead belongs, or F5 and beyond */
    }
    if (i + need >= n) return 0;
    for (j = 1; j <= need; j++)
      if ((p[i + j] & 0xc0u) != 0x80u) return 0;
    for (j = 1; j <= need; j++) cp = (cp << 6) | (uint32_t)(p[i + j] & 0x3fu);
    if (need == 2 && cp < 0x800u) return 0;
    if (need == 3 && cp < 0x10000u) return 0;
    if (cp > 0x10ffffu || (cp >= 0xd800u && cp <= 0xdfffu)) return 0;
    i += need + 1;
  }
  return 1;
}

/* A code point as its one or two UTF-16 code units. */
static int utf16_units(uint32_t cp, uint32_t *out) {
  if (cp < 0x10000u) {
    out[0] = cp;
    return 1;
  }
  cp -= 0x10000u;
  out[0] = 0xd800u + (cp >> 10);
  out[1] = 0xdc00u + (cp & 0x3ffu);
  return 2;
}

static int utf16_cp_cmp(uint32_t ca, uint32_t cb) {
  uint32_t ua[2], ub[2];
  int na = utf16_units(ca, ua), nb = utf16_units(cb, ub), i, n = na < nb ? na : nb;
  for (i = 0; i < n; i++)
    if (ua[i] != ub[i]) return ua[i] < ub[i] ? -1 : 1;
  return na < nb ? -1 : (na > nb ? 1 : 0);
}

/* Two NUL-terminated UTF-8 strings in JavaScript's default order: by UTF-16 code unit, which differs
 * from byte and code-point order beyond the basic multilingual plane. */
static int utf16_cmp(const char *a, const char *b) {
  const uint8_t *pa = (const uint8_t *)a, *pb = (const uint8_t *)b;
  for (;;) {
    uint8_t ca = *pa, cb = *pb;
    if (!ca || !cb) return ca ? 1 : (cb ? -1 : 0);
    if (ca < 0x80u && cb < 0x80u) {
      if (ca != cb) return ca < cb ? -1 : 1;
      pa++;
      pb++;
      continue;
    }
    {
      uint32_t x = utf8_next(&pa), y = utf8_next(&pb);
      int r = utf16_cp_cmp(x, y);
      if (r) return r;
    }
  }
}

/* ---- the number text: JavaScript's String(n), with -0 kept ---- */

/* The layout wb_base::json::number_text gives: digits and a decimal exponent become plain or
 * scientific text. digits holds nd significant digits, exp the exponent of the first. */
static int layout_num(char *buf, const char *digits, int nd, int exp, int negative) {
  int point = exp + 1;
  char *o = buf;
  if (negative) *o++ = '-';
  if (nd <= point && point <= 21) {
    memcpy(o, digits, (size_t)nd);
    o += nd;
    memset(o, '0', (size_t)(point - nd));
    o += point - nd;
  } else if (point > 0 && point <= 21) {
    memcpy(o, digits, (size_t)point);
    o += point;
    *o++ = '.';
    memcpy(o, digits + point, (size_t)(nd - point));
    o += nd - point;
  } else if (point > -6 && point <= 0) {
    memcpy(o, "0.", 2);
    o += 2;
    memset(o, '0', (size_t)(-point));
    o += -point;
    memcpy(o, digits, (size_t)nd);
    o += nd;
  } else {
    *o++ = digits[0];
    if (nd > 1) {
      *o++ = '.';
      memcpy(o, digits + 1, (size_t)(nd - 1));
      o += nd - 1;
    }
    {
      int e = point - 1;
      char tmp[12];
      int tn = 0;
      *o++ = 'e';
      *o++ = e < 0 ? '-' : '+';
      if (e < 0) e = -e;
      do {
        tmp[tn++] = (char)('0' + e % 10);
        e /= 10;
      } while (e);
      while (tn) *o++ = tmp[--tn];
    }
  }
  *o = 0;
  return (int)(o - buf);
}

/* The shortest digits that read back as fabs(x), split into a digit string and an exponent. */
static void shortest(char *digits, int *nd, int *exp, double x, int maxp) {
  char sci[64];
  int p;
  const char *s;
  for (p = 1; p <= maxp; p++) {
    snprintf(sci, sizeof sci, "%.*e", p - 1, fabs(x));
    if (strtod(sci, NULL) == fabs(x)) break;
  }
  s = sci;
  if (*s == '-') s++;
  *nd = 0;
  while (*s && *s != 'e' && *s != 'E') {
    if (*s != '.') digits[(*nd)++] = *s;
    s++;
  }
  *exp = 0;
  if (*s) *exp = atoi(s + 1);
}

/* The number text of an f64, as wb_base::json::number_text spells it. */
static int f64_text(char *buf, double x) {
  if (isnan(x)) {
    memcpy(buf, "NaN", 4);
    return 3;
  }
  if (isinf(x)) {
    if (x > 0) {
      memcpy(buf, "Infinity", 9);
      return 8;
    }
    memcpy(buf, "-Infinity", 10);
    return 9;
  }
  if (x == 0.0) {
    if (signbit(x)) {
      buf[0] = '-';
      buf[1] = '0';
      buf[2] = 0;
      return 2;
    }
    buf[0] = '0';
    buf[1] = 0;
    return 1;
  }
  {
    char digits[32];
    int nd, exp;
    shortest(digits, &nd, &exp, x, 17);
    return layout_num(buf, digits, nd, exp, x < 0.0);
  }
}

/* The number text of an f32: the shortest decimal that reads back as the f32 (bench-rt's js_f32). */
static int f32_text(char *buf, float x) {
  char digits[16];
  char sci[32];
  int nd = 0, exp = 0, p;
  const char *s;
  for (p = 1; p <= 9; p++) {
    snprintf(sci, sizeof sci, "%.*e", p - 1, (double)x);
    if ((float)strtod(sci, NULL) == x) break;
  }
  s = sci;
  if (*s == '-') s++;
  while (*s && *s != 'e' && *s != 'E') {
    if (*s != '.') digits[nd++] = *s;
    s++;
  }
  if (*s) exp = atoi(s + 1);
  return layout_num(buf, digits, nd, exp, x < 0.0f);
}

/* ---- the canonical writer ---- */

typedef struct {
  bj_sink sink;
  void *ctx;
  int failed;
} writer;

static void w_put(writer *w, const char *s, size_t n) {
  if (w->failed) return;
  if (w->sink(w->ctx, s, n)) w->failed = 1;
}

static void w_str(writer *w, const char *s) { w_put(w, s, strlen(s)); }

/* A string as JSON escapes it: the seven short escapes, control characters as backslash-u00xx, the
 * rest raw UTF-8. */
static void w_string(writer *w, const uint8_t *s, uint32_t len) {
  uint32_t i = 0;
  w_put(w, "\"", 1);
  while (i < len) {
    uint8_t c = s[i];
    if (c == '"')
      w_put(w, "\\\"", 2);
    else if (c == '\\')
      w_put(w, "\\\\", 2);
    else if (c == 8)
      w_put(w, "\\b", 2);
    else if (c == '\t')
      w_put(w, "\\t", 2);
    else if (c == '\n')
      w_put(w, "\\n", 2);
    else if (c == 12)
      w_put(w, "\\f", 2);
    else if (c == '\r')
      w_put(w, "\\r", 2);
    else if (c < 0x20u) {
      char u[8];
      int n = snprintf(u, sizeof u, "\\u%04x", c);
      w_put(w, u, (size_t)n);
    } else {
      w_put(w, (const char *)s + i, 1);
    }
    i++;
  }
  w_put(w, "\"", 1);
}

static int cmp_entry(const void *a, const void *b) {
  const bj_entry *x = a, *y = b;
  return utf16_cmp(x->k, y->k);
}

static void canon(writer *w, bj_value *v, uint32_t depth, uint32_t max_depth) {
  if (w->failed) return;
  if (!v) {
    w_str(w, "null");
    return;
  }
  switch (v->t) {
    case V_NULL:
      w_str(w, "null");
      break;
    case V_BOOL:
      w_str(w, v->u.b ? "true" : "false");
      break;
    case V_NUM: {
      char buf[64];
      f64_text(buf, v->u.num);
      w_str(w, buf);
      break;
    }
    case V_STR:
      w_string(w, v->u.str.s, v->u.str.len);
      break;
    case V_ARR: {
      uint32_t i;
      if (depth + 1 > max_depth) {
        w->failed = 1;
        return;
      }
      w_put(w, "[", 1);
      for (i = 0; i < v->u.arr.n; i++) {
        if (i) w_put(w, ",", 1);
        canon(w, v->u.arr.v[i], depth + 1, max_depth);
      }
      w_put(w, "]", 1);
      break;
    }
    default: { /* V_OBJ: keys sorted by UTF-16 code unit */
      uint32_t i;
      if (depth + 1 > max_depth) {
        w->failed = 1;
        return;
      }
      if (v->u.obj.n > 1) qsort(v->u.obj.e, v->u.obj.n, sizeof *v->u.obj.e, cmp_entry);
      w_put(w, "{", 1);
      for (i = 0; i < v->u.obj.n; i++) {
        if (i) w_put(w, ",", 1);
        w_string(w, (const uint8_t *)v->u.obj.e[i].k, (uint32_t)strlen(v->u.obj.e[i].k));
        w_put(w, ":", 1);
        canon(w, v->u.obj.e[i].v, depth + 1, max_depth);
      }
      w_put(w, "}", 1);
      break;
    }
  }
}

/* ---- the parser: wb_base's strict reader ---- */

typedef struct {
  const uint8_t *b;
  size_t len;
  size_t i;
  arena *a;
  uint32_t max_depth;
  char err[512];
  uint32_t err_len;
  uint32_t err_off;
  int failed;
} parser;

static void p_fail(parser *p, size_t off, const char *msg) {
  if (p->failed) return;
  p->failed = 1;
  p->err_off = (uint32_t)off;
  snprintf(p->err, sizeof p->err, "%s", msg);
}

static int p_ws(parser *p) {
  while (p->i < p->len) {
    uint8_t c = p->b[p->i];
    if (c == ' ' || c == '\t' || c == '\n' || c == '\r') p->i++;
    else return 1;
  }
  return 0;
}

static int p_eat(parser *p, uint8_t c) {
  if (p->i < p->len && p->b[p->i] == c) {
    p->i++;
    return 1;
  }
  return 0;
}

static bj_value *p_value(parser *p, uint32_t depth);

/* A literal (true/false/null/NaN/Infinity/-Infinity) starting at p->i. */
static bj_value *p_literal(parser *p, const char *word, int t, double num) {
  size_t wl = strlen(word);
  if (p->i + wl <= p->len && memcmp(p->b + p->i, word, wl) == 0) {
    p->i += wl;
    if (t == V_BOOL) {
      bj_value *v = vnew(p->a);
      if (!v) return 0;
      v->t = V_BOOL;
      v->u.b = word[0] == 't';
      return v;
    }
    if (t == V_NUM) return vnum(p->a, num);
    {
      bj_value *v = vnew(p->a);
      if (!v) return 0;
      v->t = V_NULL;
      return v;
    }
  }
  p_fail(p, p->i, "unknown literal");
  return 0;
}

static int p_digits(parser *p) {
  size_t start = p->i;
  while (p->i < p->len && p->b[p->i] >= '0' && p->b[p->i] <= '9') p->i++;
  if (p->i == start) {
    p_fail(p, p->i, "expected a digit");
    return 0;
  }
  return 1;
}

static bj_value *p_number(parser *p) {
  size_t start = p->i;
  p_eat(p, '-');
  if (!p_eat(p, '0')) {
    if (!p_digits(p)) return 0;
  }
  if (p_eat(p, '.')) {
    if (!p_digits(p)) return 0;
  }
  if (p->i < p->len && (p->b[p->i] == 'e' || p->b[p->i] == 'E')) {
    p->i++;
    if (!p_eat(p, '+')) p_eat(p, '-');
    if (!p_digits(p)) return 0;
  }
  {
    char tmp[64];
    size_t n = p->i - start;
    if (n >= sizeof tmp) {
      p_fail(p, start, "malformed number");
      return 0;
    }
    memcpy(tmp, p->b + start, n);
    tmp[n] = 0;
    return vnum(p->a, strtod(tmp, NULL));
  }
}

static int p_hex4(parser *p, size_t at, uint32_t *out) {
  uint32_t n = 0;
  int i;
  if (p->i + 4 > p->len) {
    p_fail(p, at, "short backslash-u escape");
    return 0;
  }
  for (i = 0; i < 4; i++) {
    uint8_t d = p->b[p->i + i];
    uint32_t v;
    if (d >= '0' && d <= '9')
      v = d - '0';
    else if (d >= 'a' && d <= 'f')
      v = d - 'a' + 10;
    else if (d >= 'A' && d <= 'F')
      v = d - 'A' + 10;
    else {
      p_fail(p, at, "bad backslash-u escape");
      return 0;
    }
    n = n * 16u + v;
  }
  p->i += 4;
  *out = n;
  return 1;
}

/* Encode a code point as UTF-8 into out (at least 4 bytes), returning its length. */
static int utf8_encode(uint32_t cp, uint8_t *out) {
  if (cp < 0x80u) {
    out[0] = (uint8_t)cp;
    return 1;
  }
  if (cp < 0x800u) {
    out[0] = (uint8_t)(0xc0u | (cp >> 6));
    out[1] = (uint8_t)(0x80u | (cp & 0x3f));
    return 2;
  }
  if (cp < 0x10000u) {
    out[0] = (uint8_t)(0xe0u | (cp >> 12));
    out[1] = (uint8_t)(0x80u | ((cp >> 6) & 0x3f));
    out[2] = (uint8_t)(0x80u | (cp & 0x3f));
    return 3;
  }
  out[0] = (uint8_t)(0xf0u | (cp >> 18));
  out[1] = (uint8_t)(0x80u | ((cp >> 12) & 0x3f));
  out[2] = (uint8_t)(0x80u | ((cp >> 6) & 0x3f));
  out[3] = (uint8_t)(0x80u | (cp & 0x3f));
  return 4;
}

/* A growable scratch the string's bytes are assembled in. */
typedef struct {
  uint8_t *b;
  uint32_t len, cap;
  arena *a;
  int bad;
} scratch;

static int s_put(scratch *s, const uint8_t *src, uint32_t n) {
  uint32_t i;
  if (s->len + n > s->cap) {
    uint8_t *next;
    uint32_t cap = s->cap ? s->cap : 64u;
    while (s->len + n > cap) cap *= 2u;
    next = az(s->a, cap);
    if (!next) {
      s->bad = 1;
      return 0;
    }
    if (s->len) memcpy(next, s->b, s->len);
    s->b = next;
    s->cap = cap;
  }
  for (i = 0; i < n; i++) s->b[s->len + i] = src[i];
  s->len += n;
  return 1;
}

/* A string starting at the opening quote. */
static bj_value *p_string(parser *p) {
  scratch sc;
  size_t run;
  sc.b = 0;
  sc.len = 0;
  sc.cap = 0;
  sc.a = p->a;
  sc.bad = 0;
  p->i++; /* the opening quote */
  run = p->i;
  for (;;) {
    uint8_t c;
    if (p->i >= p->len) {
      p_fail(p, p->i, "unterminated string");
      return 0;
    }
    c = p->b[p->i];
    if (c == '"') {
      if (p->i > run) {
        if (!utf8_ok(p->b + run, (uint32_t)(p->i - run))) {
          p_fail(p, run, "invalid UTF-8 in a string");
          return 0;
        }
        if (!s_put(&sc, p->b + run, (uint32_t)(p->i - run))) return 0;
      }
      p->i++;
      if (sc.bad) {
        p_fail(p, p->i, "out of memory");
        return 0;
      }
      return vstr(p->a, (const char *)sc.b, sc.len);
    }
    if (c < 0x20u) {
      p_fail(p, p->i, "control character in string");
      return 0;
    }
    if (c == '\\') {
      uint8_t e;
      size_t at = p->i;
      if (p->i > run) {
        if (!utf8_ok(p->b + run, (uint32_t)(p->i - run))) {
          p_fail(p, run, "invalid UTF-8 in a string");
          return 0;
        }
        if (!s_put(&sc, p->b + run, (uint32_t)(p->i - run))) return 0;
      }
      if (at + 1 >= p->len) {
        p_fail(p, at, "unterminated escape");
        return 0;
      }
      e = p->b[at + 1];
      p->i = at + 2;
      switch (e) {
        case '"': if (!s_put(&sc, (const uint8_t *)"\"", 1)) return 0; break;
        case '\\': if (!s_put(&sc, (const uint8_t *)"\\", 1)) return 0; break;
        case '/': if (!s_put(&sc, (const uint8_t *)"/", 1)) return 0; break;
        case 'b': if (!s_put(&sc, (const uint8_t *)"\b", 1)) return 0; break;
        case 'f': if (!s_put(&sc, (const uint8_t *)"\f", 1)) return 0; break;
        case 'n': if (!s_put(&sc, (const uint8_t *)"\n", 1)) return 0; break;
        case 'r': if (!s_put(&sc, (const uint8_t *)"\r", 1)) return 0; break;
        case 't': if (!s_put(&sc, (const uint8_t *)"\t", 1)) return 0; break;
        case 'u': {
          uint32_t hi;
          if (!p_hex4(p, at, &hi)) return 0;
          if (hi >= 0xd800u && hi <= 0xdbffu) {
            if (p->i + 2 <= p->len && p->b[p->i] == '\\' && p->b[p->i + 1] == 'u') {
              size_t save = p->i;
              uint32_t lo;
              p->i += 2;
              if (p_hex4(p, at, &lo) && lo >= 0xdc00u && lo <= 0xdfffu) {
                uint32_t cp = 0x10000u + ((hi - 0xd800u) << 10) + (lo - 0xdc00u);
                uint8_t enc[4];
                int n = utf8_encode(cp, enc);
                if (!s_put(&sc, enc, (uint32_t)n)) return 0;
                break;
              }
              p->i = save;
            }
            p_fail(p, at, "lone surrogate escape");
            return 0;
          }
          if (hi >= 0xdc00u && hi <= 0xdfffu) {
            p_fail(p, at, "lone surrogate escape");
            return 0;
          }
          {
            uint8_t enc[4];
            int n = utf8_encode(hi, enc);
            if (!s_put(&sc, enc, (uint32_t)n)) return 0;
          }
          break;
        }
        default:
          p_fail(p, at, "unknown escape");
          return 0;
      }
      if (sc.bad) {
        p_fail(p, p->i, "out of memory");
        return 0;
      }
      run = p->i;
    } else {
      p->i++;
    }
  }
}

static bj_value *p_array(parser *p, uint32_t depth) {
  bj_value *v;
  if (depth >= p->max_depth) {
    p_fail(p, p->i, "nesting too deep");
    return 0;
  }
  p->i++;
  v = vnew(p->a);
  if (!v) return 0;
  v->t = V_ARR;
  p_ws(p);
  if (p_eat(p, ']')) return v;
  for (;;) {
    bj_value *item;
    p_ws(p);
    item = p_value(p, depth + 1);
    if (!item) return 0;
    if (!arr_push(p->a, v, item)) return 0;
    p_ws(p);
    if (p_eat(p, ',')) continue;
    if (p_eat(p, ']')) return v;
    p_fail(p, p->i, "expected ',' or ']'");
    return 0;
  }
}

static bj_value *p_object(parser *p, uint32_t depth) {
  bj_value *v;
  if (depth >= p->max_depth) {
    p_fail(p, p->i, "nesting too deep");
    return 0;
  }
  p->i++;
  v = vnew(p->a);
  if (!v) return 0;
  v->t = V_OBJ;
  p_ws(p);
  if (p_eat(p, '}')) return v;
  for (;;) {
    size_t key_at;
    bj_value *key, *val;
    char *kbuf;
    uint32_t klen, i;
    p_ws(p);
    if (p->i >= p->len || p->b[p->i] != '"') {
      p_fail(p, p->i, "expected a string key");
      return 0;
    }
    key_at = p->i;
    key = p_string(p);
    if (!key) return 0;
    kbuf = (char *)key->u.str.s;
    klen = key->u.str.len;
    for (i = 0; i < v->u.obj.n; i++)
      if (strlen(v->u.obj.e[i].k) == klen && memcmp(v->u.obj.e[i].k, kbuf, klen) == 0) {
        p_fail(p, key_at, "duplicate key");
        return 0;
      }
    p_ws(p);
    if (!p_eat(p, ':')) {
      p_fail(p, p->i, "expected ':'");
      return 0;
    }
    p_ws(p);
    val = p_value(p, depth + 1);
    if (!val) return 0;
    if (!obj_push(p->a, v, kbuf, val)) return 0;
    p_ws(p);
    if (p_eat(p, ',')) continue;
    if (p_eat(p, '}')) return v;
    p_fail(p, p->i, "expected ',' or '}'");
    return 0;
  }
}

static bj_value *p_value(parser *p, uint32_t depth) {
  uint8_t c;
  if (p->i >= p->len) {
    p_fail(p, p->i, "unexpected end of input");
    return 0;
  }
  c = p->b[p->i];
  if (c == '{') return p_object(p, depth);
  if (c == '[') return p_array(p, depth);
  if (c == '"') return p_string(p);
  if (c == 't') return p_literal(p, "true", V_BOOL, 0);
  if (c == 'f') return p_literal(p, "false", V_BOOL, 0);
  if (c == 'n') return p_literal(p, "null", V_NULL, 0);
  if (c == 'N') return p_literal(p, "NaN", V_NUM, NAN);
  if (c == 'I') return p_literal(p, "Infinity", V_NUM, INFINITY);
  if (c == '-' && p->i + 9 <= p->len && memcmp(p->b + p->i, "-Infinity", 9) == 0)
    return p_literal(p, "-Infinity", V_NUM, -INFINITY);
  if (c == '-' || (c >= '0' && c <= '9')) return p_number(p);
  p_fail(p, p->i, "unexpected character");
  return 0;
}

static bj_value *parse_text(parser *p, const char *text, size_t len, uint32_t max_depth) {
  bj_value *v;
  p->b = (const uint8_t *)text;
  p->len = len;
  p->i = 0;
  p->max_depth = max_depth;
  p_ws(p);
  v = p_value(p, 0);
  if (!v) return 0;
  p_ws(p);
  if (p->i != p->len) {
    p_fail(p, p->i, "unexpected characters after the value");
    return 0;
  }
  return v;
}

/* ---- bj_write: memory to a tree to canonical text ---- */

typedef struct {
  const bh_desc *d;
  const uint8_t *mem;
  uint32_t len;
  arena *a;
  uint32_t max_depth;
  int failed;
} memread;

static int mr_load(memread *r, uint64_t at, unsigned w, uint64_t *v) {
  unsigned i;
  uint64_t x = 0;
  if (at + w > r->len) {
    r->failed = 1;
    return 0;
  }
  for (i = 0; i < w; i++) x |= (uint64_t)r->mem[at + i] << (8 * i);
  *v = x;
  return 1;
}

/* The block a pointer at ptr_at names and its length word (at +4), as c/hash.c's block_len. */
static int mr_block(memread *r, uint64_t ptr_at, uint32_t *p, uint32_t *n) {
  uint64_t v;
  if (!mr_load(r, ptr_at, 4, &v)) return 0;
  if (v == 0) {
    r->failed = 1;
    return 0;
  }
  *p = (uint32_t)v;
  if (!mr_load(r, (uint64_t)v + 4u, 4, &v)) return 0;
  *n = (uint32_t)v;
  return 1;
}

/* Is this union a name's value (the five transparent cases)? Its case names are $int, $float, ... */
static int is_name_value(const bh_desc *d, const bh_node *nd) {
  if (nd->b != 5) return 0;
  /* The five transparent cases, in order: $int, $float, $string, $bool, $char. No pointer array:
   * one would sit in a relocated section (__DATA,__const on macOS), which dyld writes at load, and
   * the codec holds no global. */
  return strcmp(d->names[nd->n + 0], "$int") == 0 && strcmp(d->names[nd->n + 1], "$float") == 0 &&
         strcmp(d->names[nd->n + 2], "$string") == 0 && strcmp(d->names[nd->n + 3], "$bool") == 0 &&
         strcmp(d->names[nd->n + 4], "$char") == 0;
}

/* The value of an integer as a number: sign-extended from its w bytes when signed. */
static double int_as_double(uint64_t v, unsigned w, int signed_) {
  if (signed_ && w < 8) {
    unsigned shift = 64u - 8u * w;
    return (double)(((int64_t)(v << shift)) >> shift);
  }
  return (signed_ && w == 8) ? (double)(int64_t)v : (double)v;
}

static bj_value *mem_to_val(memread *r, uint32_t ni, uint32_t at, uint32_t depth);

static bj_value *mem_to_val(memread *r, uint32_t ni, uint32_t at, uint32_t depth) {
  const bh_desc *d = r->d;
  const bh_node *nd = &d->nodes[ni];
  uint64_t where = (uint64_t)at + nd->off;
  uint64_t v = 0;
  if (r->failed) return 0;
  if (depth > r->max_depth) {
    r->failed = 1;
    return 0;
  }
  if (d->derived[ni]) {
    /* an `out <port> = <path>` field: computed from its path (bench-rt's `Rec::field`), not read;
     * a step that is no record, or an empty path, reads as nothing, as `walk_path` gives `Val::None` */
    const uint32_t *p = &d->paths[d->derived[ni] - 1u];
    uint32_t i = 0;
    if (p[0] == BJ_PATH_END) return vnew(r->a);
    while (p[i + 1] != BJ_PATH_END) {
      if (d->nodes[p[i]].kind != BH_RECORD) return vnew(r->a);
      i++;
    }
    return mem_to_val(r, p[i], at, depth);
  }
  switch (nd->kind) {
    case BH_UNIT:
      return vnew(r->a);
    case BH_INT:
    case BH_INTX: /* the integer of a name's value: always a number, past 53 bits too (json.rs) */
      if (!mr_load(r, where, nd->w, &v)) return 0;
      if (nd->w == 8 && nd->kind == BH_INT) {
        char buf[32];
        int n = nd->n ? snprintf(buf, sizeof buf, "%lld", (long long)v)
                      : snprintf(buf, sizeof buf, "%llu", (unsigned long long)v);
        return vstr(r->a, buf, (uint32_t)n);
      }
      return vnum(r->a, int_as_double(v, nd->w, nd->n != 0));
    case BH_BOOL: {
      bj_value *x;
      if (!mr_load(r, where, 1, &v)) return 0;
      x = vnew(r->a);
      if (!x) return 0;
      x->t = V_BOOL;
      x->u.b = (v & 1u) != 0;
      return x;
    }
    case BH_CHAR: {
      uint8_t enc[4];
      int n;
      if (!mr_load(r, where, 4, &v)) return 0;
      n = utf8_encode((uint32_t)v, enc);
      return vstr(r->a, (const char *)enc, (uint32_t)n);
    }
    case BH_F64: {
      double x;
      if (!mr_load(r, where, nd->w, &v)) return 0;
      memcpy(&x, &v, 8);
      if (isnan(x)) return vstr(r->a, "nan", 3);
      if (isinf(x)) return vstr(r->a, x > 0 ? "inf" : "-inf", x > 0 ? 3 : 4);
      return vnum(r->a, x);
    }
    case BH_F32: {
      float x;
      uint32_t bits;
      char buf[64];
      if (!mr_load(r, where, nd->w, &v)) return 0;
      bits = (uint32_t)v;
      memcpy(&x, &bits, 4);
      if (isnan(x)) return vstr(r->a, "nan", 3);
      if (isinf(x)) return vstr(r->a, x > 0 ? "inf" : "-inf", x > 0 ? 3 : 4);
      if (x != 0.0f) {
        f32_text(buf, x);
        return vnum(r->a, strtod(buf, NULL));
      }
      return vnum(r->a, (double)x);
    }
    case BH_ENUM: {
      const char *m;
      if (!mr_load(r, where, nd->w, &v)) return 0;
      if (v >= nd->n) {
        r->failed = 1;
        return 0;
      }
      m = d->names[nd->b + (uint32_t)v];
      return vstr(r->a, m, (uint32_t)strlen(m));
    }
    case BH_STR:
    case BH_BYTES: {
      uint32_t p, n, i;
      if (!mr_block(r, where, &p, &n)) return 0;
      if ((uint64_t)p + 12u + n > r->len) {
        r->failed = 1;
        return 0;
      }
      if (nd->kind == BH_STR) return vstr(r->a, (const char *)r->mem + p + 12u, n);
      {
        bj_value *arr = vnew(r->a);
        if (!arr) return 0;
        arr->t = V_ARR;
        for (i = 0; i < n; i++) {
          bj_value *x = vnum(r->a, (double)r->mem[p + 12u + i]);
          if (!x || !arr_push(r->a, arr, x)) return 0;
        }
        return arr;
      }
    }
    case BH_SEQ:
    case BH_RECORD: {
      bj_value *v2 = vnew(r->a);
      uint32_t i;
      if (!v2) return 0;
      v2->t = nd->kind == BH_RECORD ? V_OBJ : V_ARR;
      for (i = 0; i < nd->n; i++) {
        uint32_t child = d->kids[nd->a + i];
        bj_value *cv = mem_to_val(r, child, at, depth + 1);
        if (!cv) return 0;
        if (v2->t == V_ARR) {
          if (!arr_push(r->a, v2, cv)) return 0;
        } else {
          const char *fname = d->names[nd->off + i];
          if (!obj_push(r->a, v2, (char *)fname, cv)) return 0;
        }
      }
      return v2;
    }
    case BH_OPT: {
      if (!mr_load(r, where, 1, &v)) return 0;
      if (v == 0) return vnew(r->a);
      return mem_to_val(r, nd->a, at, depth + 1);
    }
    case BH_UNION: {
      uint32_t tag, at_case, rec;
      if (!mr_load(r, where, nd->w, &v)) return 0;
      if (v >= nd->b) {
        r->failed = 1;
        return 0;
      }
      tag = (uint32_t)v;
      at_case = d->kids[nd->a + tag];
      rec = d->kids[at_case + 1];
      if (is_name_value(d, nd)) {
        /* a name's value is transparent: write its payload, not the case */
        return mem_to_val(r, d->kids[d->nodes[rec].a], at, depth + 1);
      }
      {
        const char *case_name = d->names[nd->n + tag];
        if (d->nodes[rec].n == 0) return vstr(r->a, case_name, (uint32_t)strlen(case_name));
        {
          bj_value *body = vnew(r->a);
          bj_value *fields;
          if (!body) return 0;
          body->t = V_OBJ;
          fields = mem_to_val(r, rec, at, depth + 1);
          if (!fields || !obj_push(r->a, body, (char *)case_name, fields)) return 0;
          return body;
        }
      }
    }
    case BH_BOX: {
      uint32_t p;
      if (!mr_load(r, where, 4, &v)) return 0;
      if (v == 0) {
        r->failed = 1;
        return 0;
      }
      p = (uint32_t)v;
      return mem_to_val(r, nd->a, p + nd->b, depth + 1);
    }
    case BH_LIST: {
      uint32_t p, n, i;
      bj_value *arr;
      if (!mr_block(r, where, &p, &n)) return 0;
      arr = vnew(r->a);
      if (!arr) return 0;
      arr->t = V_ARR;
      for (i = 0; i < n; i++) {
        bj_value *cv = mem_to_val(r, nd->a, p + nd->n + i * nd->b, depth + 1);
        if (!cv || !arr_push(r->a, arr, cv)) return 0;
      }
      return arr;
    }
    default: { /* BH_MAP: an array of [key, value] pairs */
      uint32_t p, n, i;
      bj_value *arr;
      if (!mr_block(r, where, &p, &n)) return 0;
      arr = vnew(r->a);
      if (!arr) return 0;
      arr->t = V_ARR;
      for (i = 0; i < n; i++) {
        uint32_t ent = p + nd->n + i * nd->b;
        bj_value *pair = vnew(r->a);
        bj_value *kv, *vv;
        if (!pair) return 0;
        pair->t = V_ARR;
        kv = mem_to_val(r, d->kids[nd->a], ent, depth + 1);
        vv = mem_to_val(r, d->kids[nd->a + 1], ent, depth + 1);
        if (!kv || !vv || !arr_push(r->a, pair, kv) || !arr_push(r->a, pair, vv)) return 0;
        if (!arr_push(r->a, arr, pair)) return 0;
      }
      return arr;
    }
  }
}

int bj_write(const bh_desc *d, const uint8_t *mem, uint32_t mem_len, uint32_t at, uint32_t max_depth,
             bj_alloc alloc, void *actx, bj_sink sink, void *sctx, char *err, uint32_t err_len,
             uint32_t *err_off) {
  arena a;
  memread r;
  writer w;
  bj_value *v;
  (void)err;
  (void)err_len;
  (void)err_off;
  a.alloc = alloc;
  a.ctx = actx;
  r.d = d;
  r.mem = mem;
  r.len = mem_len;
  r.a = &a;
  r.max_depth = max_depth;
  r.failed = 0;
  v = mem_to_val(&r, d->root, at, 0);
  if (!v || r.failed) return BJ_BAD_MEMORY;
  w.sink = sink;
  w.ctx = sctx;
  w.failed = 0;
  canon(&w, v, 0, max_depth);
  if (w.failed) return BJ_STACK;
  return BJ_OK;
}

/* ---- bj_read: text to a tree to memory ----
 *
 * The value is laid out in one region the way bench-lir lays it out, so the C walker (c/hash.c) hashes
 * it as the value it came from: scalars, records and unions inline at the offsets the descriptor gives,
 * and a string, a list, a map or a box in a block of its own -- a pointer (a u32 offset into the region)
 * at the node's offset, then [count][length][capacity] and the data, items or entries. The region is
 * measured first (the blocks' sizes do not depend on their contents), then taken from the caller's
 * allocator in one piece and filled; the two walks place every block at the same offset. */

typedef struct {
  const bh_desc *d;
  uint8_t *region; /* 0 while measuring */
  uint32_t bump;
  int fill;
  int failed;
  char err[512]; /* the first refusal's reason; bj_read reports it */
} placer;

static uint32_t align8(uint32_t x) { return (x + 7u) & ~7u; }

/* Refuse the text: the first refusal's reason is the text's; bj_read reports it. The wordings are
 * bench-rt/src/json.rs's, less the path prefix (the placer does not track one). */
static void pl_fail(placer *pl, const char *fmt, ...) {
  va_list ap;
  if (pl->failed) return;
  pl->failed = 1;
  va_start(ap, fmt);
  vsnprintf(pl->err, sizeof pl->err, fmt, ap);
  va_end(ap);
}

/* The node's type as the checker shows it (the table's tynames pool). */
static const char *ty_name(const bh_desc *d, uint32_t ni) {
  return d->names[d->tynames[ni]];
}

/* What the value is, as bench-rt's reader names it. */
static const char *found_of(const bj_value *v) {
  if (!v) return "nothing";
  switch (v->t) {
    case V_NULL: return "null";
    case V_BOOL: return v->u.b ? "true" : "false";
    case V_NUM: return "a number";
    case V_STR: return "a string";
    case V_ARR: return "an array";
    default: return "an object";
  }
}

static void put_u32(placer *pl, uint32_t at, uint32_t v) {
  if (!pl->fill) return;
  pl->region[at] = (uint8_t)v;
  pl->region[at + 1] = (uint8_t)(v >> 8);
  pl->region[at + 2] = (uint8_t)(v >> 16);
  pl->region[at + 3] = (uint8_t)(v >> 24);
}

static void put_bytes(placer *pl, uint32_t at, const uint8_t *s, uint32_t n) {
  if (pl->fill) memcpy(pl->region + at, s, n);
}

/* The value of the object entry named k, or 0. */
static bj_value *obj_field(bj_value *v, const char *k) {
  uint32_t i;
  if (!v || v->t != V_OBJ) return 0;
  for (i = 0; i < v->u.obj.n; i++)
    if (strcmp(v->u.obj.e[i].k, k) == 0) return v->u.obj.e[i].v;
  return 0;
}

/* The value of node ni as it lies at base address at, measuring (fill 0) or filling (fill 1) the
 * blocks its pointers name. A record, tuple, optional or union's children are inline at the same base;
 * a string, list, map or box takes a block of its own. */
static void place(placer *pl, uint32_t ni, bj_value *v, uint32_t at) {
  const bh_desc *d = pl->d;
  const bh_node *nd = &d->nodes[ni];
  uint32_t i;
  if (pl->failed) return; /* one refusal ends the walk: the region is not placed past it */
  switch (nd->kind) {
    case BH_UNIT:
      break;
    case BH_INT: {
      /* bench-rt's reader: a 64-bit type reads a string of digits (no '+', in range); a number is
       * whole, under 1.7e38 and in the type's range, and past 2^53 a 64-bit type takes only a
       * string */
      uint64_t raw = 0;
      if (v && v->t == V_STR && nd->w == 8) {
        const char *s = (const char *)v->u.str.s;
        size_t n = v->u.str.len;
        size_t k = 0;
        int negative = 0;
        uint64_t m = 0;
        int over = 0;
        if (n > 0 && s[0] == '-') {
          negative = 1;
          k = 1;
        }
        if (k == n) {
          pl_fail(pl, "expected %s, got a string (a whole number in range, written as a string of digits)", ty_name(d, ni));
          return;
        }
        for (; k < n; k++) {
          uint64_t digit;
          if (s[k] < '0' || s[k] > '9') {
            pl_fail(pl, "expected %s, got a string (a whole number in range, written as a string of digits)", ty_name(d, ni));
            return;
          }
          digit = (uint64_t)(s[k] - '0');
          if (m > (UINT64_MAX - digit) / 10u) over = 1;
          m = m * 10u + digit;
        }
        if (over) {
          pl_fail(pl, "expected %s, got a string (a whole number in range, written as a string of digits)", ty_name(d, ni));
          return;
        }
        if (nd->n) {
          /* signed 64-bit: -2^63 through 2^63 - 1 */
          if (negative) {
            if (m > 9223372036854775808ULL) {
              pl_fail(pl, "expected %s, got a string (a whole number in range, written as a string of digits)", ty_name(d, ni));
              return;
            }
            raw = m == 9223372036854775808ULL ? 0x8000000000000000ULL : ~m + 1u;
          } else if (m > 9223372036854775807ULL) {
            pl_fail(pl, "expected %s, got a string (a whole number in range, written as a string of digits)", ty_name(d, ni));
            return;
          } else {
            raw = m;
          }
        } else {
          raw = m; /* unsigned 64-bit: 0 through 2^64 - 1 (the overflow check refused more) */
        }
      } else if (v && v->t == V_NUM) {
        double x = v->u.num;
        if (!isfinite(x) || x != trunc(x) || fabs(x) >= 1.7e38) {
          pl_fail(pl, "expected %s, got %s (not a whole number in range)", ty_name(d, ni), found_of(v));
          return;
        }
        if (nd->w == 8) {
          /* past 2^53 a 64-bit type reads only a string of digits */
          if (fabs(x) >= 9007199254740992.0) {
            pl_fail(pl, "expected %s, got %s (a number of more than 53 bits is written as a string of digits)", ty_name(d, ni), found_of(v));
            return;
          }
          raw = nd->n && x < 0.0 ? (uint64_t)(int64_t)x : (uint64_t)(int64_t)x;
        } else if (nd->n) {
          /* signed narrow: -2^(8w-1) through 2^(8w-1) - 1 */
          double half = (double)(1ull << (8u * nd->w - 1u));
          if (x < -half || x > half - 1.0) {
            pl_fail(pl, "expected %s, got %s (not a whole number in range)", ty_name(d, ni), found_of(v));
            return;
          }
          raw = x < 0.0 ? (uint64_t)(int64_t)x : (uint64_t)x;
        } else {
          /* unsigned narrow: 0 through 2^(8w) - 1 */
          double top = (double)((1ull << (8u * nd->w)) - 1ull);
          if (x < 0.0 || x > top) {
            pl_fail(pl, "expected %s, got %s (not a whole number in range)", ty_name(d, ni), found_of(v));
            return;
          }
          raw = (uint64_t)x;
        }
      } else {
        pl_fail(pl, "expected %s, got %s", ty_name(d, ni), found_of(v));
        return;
      }
      for (i = 0; i < nd->w; i++) {
        if (pl->fill) pl->region[at + nd->off + i] = (uint8_t)(raw >> (8 * i));
      }
      break;
    }
    case BH_BOOL:
      if (!v || v->t != V_BOOL) {
        pl_fail(pl, "expected %s, got %s", ty_name(d, ni), found_of(v));
        return;
      }
      if (pl->fill) pl->region[at + nd->off] = v->u.b ? 1 : 0;
      break;
    case BH_CHAR: {
      uint32_t cp;
      const uint8_t *q;
      if (!v || v->t != V_STR) {
        pl_fail(pl, "expected %s, got %s", ty_name(d, ni), found_of(v));
        return;
      }
      q = v->u.str.s;
      cp = utf8_next(&q);
      if (q != v->u.str.s + v->u.str.len) {
        pl_fail(pl, "expected %s, got %s", ty_name(d, ni), found_of(v));
        return;
      }
      for (i = 0; i < 4; i++) {
        if (pl->fill) pl->region[at + nd->off + i] = (uint8_t)(cp >> (8 * i));
      }
      break;
    }
    case BH_F64:
    case BH_F32: {
      /* bench-rt's reader: a number (finite), or "nan", "inf", "-inf" as a string; an f32 past the
       * f32 range does not fit */
      double x;
      if (v && v->t == V_NUM) {
        x = v->u.num;
      } else if (v && v->t == V_STR) {
        const char *s = (const char *)v->u.str.s;
        if (v->u.str.len == 3 && strcmp(s, "nan") == 0) x = NAN;
        else if (v->u.str.len == 3 && strcmp(s, "inf") == 0) x = INFINITY;
        else if (v->u.str.len == 4 && strcmp(s, "-inf") == 0) x = -INFINITY;
        else {
          pl_fail(pl, "expected %s, got %s", ty_name(d, ni), found_of(v));
          return;
        }
      } else {
        pl_fail(pl, "expected %s, got %s", ty_name(d, ni), found_of(v));
        return;
      }
      if (nd->kind == BH_F32) {
        float f = (float)x;
        if (isfinite(x) && isinf((double)f)) {
          char nbuf[64];
          f64_text(nbuf, x);
          pl_fail(pl, "%s does not fit f32", nbuf);
          return;
        }
        x = (double)f;
      }
      if (pl->fill) {
        if (nd->kind == BH_F64) memcpy(pl->region + at + nd->off, &x, 8);
        else {
          float f = (float)x;
          memcpy(pl->region + at + nd->off, &f, 4);
        }
      }
      break;
    }
    case BH_ENUM: {
      uint32_t idx = (uint32_t)-1;
      if (!v || v->t != V_STR) {
        pl_fail(pl, "expected %s, got %s", ty_name(d, ni), found_of(v));
        return;
      }
      for (i = 0; i < nd->n; i++)
        if (strcmp(d->names[nd->b + i], (const char *)v->u.str.s) == 0) {
          idx = i;
          break;
        }
      if (idx == (uint32_t)-1) {
        pl_fail(pl, "`%s` is not a member of %s", (const char *)v->u.str.s, ty_name(d, ni));
        return;
      }
      for (i = 0; i < nd->w; i++) {
        if (pl->fill) pl->region[at + nd->off + i] = (uint8_t)(idx >> (8 * i));
      }
      break;
    }
    case BH_STR: {
      uint32_t block_at, len;
      const uint8_t *data;
      if (!v || v->t != V_STR) {
        pl_fail(pl, "expected %s, got %s", ty_name(d, ni), found_of(v));
        return;
      }
      data = v->u.str.s;
      len = v->u.str.len;
      block_at = align8(pl->bump);
      pl->bump = block_at + align8(12u + len);
      put_u32(pl, at + nd->off, block_at);
      if (pl->fill) {
        uint32_t chars = 0;
        const uint8_t *q = data;
        while (q < data + len) {
          utf8_next(&q);
          chars++;
        }
        put_u32(pl, block_at, chars);
        put_u32(pl, block_at + 4, len);
        put_u32(pl, block_at + 8, len);
        put_bytes(pl, block_at + 12, data, len);
      }
      break;
    }
    case BH_BYTES: {
      /* a Bytes reads as an array of numbers (the writer writes one), each a whole byte */
      uint32_t block_at, len, k;
      if (!v || v->t != V_ARR) {
        pl_fail(pl, "expected %s, got %s", ty_name(d, ni), found_of(v));
        return;
      }
      len = v->u.arr.n;
      block_at = align8(pl->bump);
      pl->bump = block_at + align8(12u + len);
      put_u32(pl, at + nd->off, block_at);
      if (pl->fill) {
        put_u32(pl, block_at, len);
        put_u32(pl, block_at + 4, len);
        put_u32(pl, block_at + 8, len);
        for (k = 0; k < len; k++) {
          bj_value *it = v->u.arr.v[k];
          double x;
          if (!it || it->t != V_NUM) {
            pl_fail(pl, "expected a whole byte 0..255, got %s", found_of(it));
            return;
          }
          x = it->u.num;
          if (!isfinite(x) || x != trunc(x) || x < 0.0 || x > 255.0) {
            pl_fail(pl, "expected a whole byte 0..255, got %s", found_of(it));
            return;
          }
          pl->region[block_at + 12u + k] = (uint8_t)x;
        }
      }
      break;
    }
    case BH_SEQ:
    case BH_RECORD: {
      if (nd->kind == BH_RECORD) {
        /* bench-rt's reader: an object of the record's fields, no other and none missing. A field
         * with a default is a refusal here: the table carries no defaults, only the built program
         * can evaluate one. A derived field is computed, so the text may omit it. */
        if (!v || v->t != V_OBJ) {
          pl_fail(pl, "expected an object of fields, got %s", found_of(v));
          return;
        }
        for (i = 0; i < v->u.obj.n; i++) {
          uint32_t j;
          int known = 0;
          for (j = 0; j < nd->n; j++)
            if (strcmp(v->u.obj.e[i].k, d->names[nd->off + j]) == 0) {
              known = 1;
              break;
            }
          if (!known) {
            pl_fail(pl, "`%s` is not a field here", v->u.obj.e[i].k);
            return;
          }
        }
        for (i = 0; i < nd->n; i++) {
          uint32_t child = d->kids[nd->a + i];
          if (d->derived[child] || d->nodes[child].kind == BH_OPT) continue;
          if (!obj_field(v, d->names[nd->off + i])) {
            pl_fail(pl, "the field `%s` is missing", d->names[nd->off + i]);
            return;
          }
        }
      }
      for (i = 0; i < nd->n; i++) {
        uint32_t child = d->kids[nd->a + i];
        bj_value *cv;
        if (d->derived[child]) continue; /* a derived field is not read from the text; it is computed */
        if (nd->kind == BH_RECORD) cv = obj_field(v, d->names[nd->off + i]);
        else cv = v && v->t == V_ARR && i < v->u.arr.n ? v->u.arr.v[i] : 0;
        place(pl, child, cv, at);
      }
      if (nd->kind == BH_RECORD && pl->fill) {
        /* each derived field is computed from its path (bench-rt's `Rec::refresh`): the path's target
         * lies in the same region, so its bytes are the value */
        for (i = 0; i < nd->n; i++) {
          uint32_t child = d->kids[nd->a + i];
          const uint32_t *p;
          uint32_t t, j;
          if (!d->derived[child]) continue;
          p = &d->paths[d->derived[child] - 1u];
          t = p[0];
          for (j = 0; t != BJ_PATH_END && p[j + 1] != BJ_PATH_END; j++) {
            if (d->nodes[t].kind != BH_RECORD) {
              t = BJ_PATH_END;
              break;
            }
            t = p[j + 1];
          }
          if (t == BJ_PATH_END) continue; /* the path reads as nothing: the slot stays 0 */
          memcpy(pl->region + at + d->nodes[child].off, pl->region + at + d->nodes[t].off, d->sizes[t]);
        }
      }
      break;
    }
    case BH_OPT: {
      int present = v && v->t != V_NULL;
      if (pl->fill) pl->region[at + nd->off] = present ? 1 : 0;
      if (present) place(pl, nd->a, v, at);
      break;
    }
    case BH_UNION: {
      uint32_t tag = (uint32_t)-1, at_case, rec;
      const char *case_name = 0;
      bj_value *body = 0;
      if (!v) {
        pl_fail(pl, "expected %s, got nothing", ty_name(d, ni));
        return;
      }
      if (is_name_value(d, nd)) {
        /* a name's value is transparent: its payload decides the case, and the text carries no tag */
        pl_fail(pl, "%s is a name; only the built program reads it", ty_name(d, ni));
        return;
      }
      if (v->t == V_STR) case_name = (const char *)v->u.str.s;
      else if (v->t == V_OBJ && v->u.obj.n == 1) {
        case_name = v->u.obj.e[0].k;
        body = v->u.obj.e[0].v;
      } else {
        pl_fail(pl, "expected %s, got %s", ty_name(d, ni), found_of(v));
        return;
      }
      for (i = 0; i < nd->b; i++)
        if (strcmp(d->names[nd->n + i], case_name) == 0) {
          tag = i;
          break;
        }
      if (tag == (uint32_t)-1) {
        pl_fail(pl, "`%s` is not a case of %s", case_name, ty_name(d, ni));
        return;
      }
      at_case = d->kids[nd->a + tag];
      rec = d->kids[at_case + 1];
      if (pl->fill)
        for (i = 0; i < nd->w; i++) pl->region[at + nd->off + i] = (uint8_t)(tag >> (8 * i));
      place(pl, rec, body, at);
      break;
    }
    case BH_BOX: {
      uint32_t block_at, csize, saved, virt;
      int saved_fill;
      bj_value *cv = v;
      saved = pl->bump;
      /* the measure writes nothing: the region is the value being filled. It measures at the
       * contents' alignment where they will lie (ptr + b, which need not be 8-aligned), so the
       * align8s inside the contents land where the fill puts them */
      virt = nd->b % 8u;
      saved_fill = pl->fill;
      pl->fill = 0;
      /* the contents' own heap blocks start after its inline area, so they never overlap it */
      pl->bump = virt + d->sizes[nd->a];
      place(pl, nd->a, cv, virt);
      pl->fill = saved_fill;
      csize = pl->bump - virt;
      pl->bump = saved;
      block_at = align8(pl->bump);
      pl->bump = block_at + align8(nd->b + csize);
      put_u32(pl, at + nd->off, block_at);
      if (pl->fill) {
        uint32_t reserved = pl->bump;
        put_u32(pl, block_at, 1);
        pl->bump = block_at + nd->b + d->sizes[nd->a];
        place(pl, nd->a, cv, block_at + nd->b);
        pl->bump = reserved;
      }
      break;
    }
    case BH_LIST: {
      uint32_t block_at, count;
      if (!v || v->t != V_ARR) {
        pl_fail(pl, "expected %s, got %s", ty_name(d, ni), found_of(v));
        return;
      }
      count = v->u.arr.n;
      block_at = align8(pl->bump);
      pl->bump = block_at + nd->n + count * nd->b;
      put_u32(pl, at + nd->off, block_at);
      if (pl->fill) {
        put_u32(pl, block_at, count);
        put_u32(pl, block_at + 4, count);
        put_u32(pl, block_at + 8, count);
      }
      /* the items are placed in both passes: a string or a value inside them takes blocks of its
       * own, and the measure must know of them */
      for (i = 0; i < count; i++)
        place(pl, nd->a, v->u.arr.v[i], block_at + nd->n + i * nd->b);
      break;
    }
    default: { /* BH_MAP */
      uint32_t block_at, count;
      if (!v || v->t != V_ARR) {
        pl_fail(pl, "expected %s, got %s", ty_name(d, ni), found_of(v));
        return;
      }
      count = v->u.arr.n;
      block_at = align8(pl->bump);
      pl->bump = block_at + nd->n + count * nd->b;
      put_u32(pl, at + nd->off, block_at);
      if (pl->fill) {
        put_u32(pl, block_at, count);
        put_u32(pl, block_at + 4, count);
        put_u32(pl, block_at + 8, count);
        put_u32(pl, block_at + 12, 0);
      }
      for (i = 0; i < count; i++) {
        bj_value *pair = v->u.arr.v[i];
        uint32_t ent = block_at + nd->n + i * nd->b;
        if (!pair || pair->t != V_ARR || pair->u.arr.n != 2) {
          pl_fail(pl, "expected a [key, value] pair, got %s", found_of(pair));
          return;
        }
        place(pl, d->kids[nd->a], pair->u.arr.v[0], ent);
        place(pl, d->kids[nd->a + 1], pair->u.arr.v[1], ent);
      }
      break;
    }
  }
}

int bj_read(const bh_desc *d, const char *text, size_t len, uint32_t max_depth, bj_alloc alloc, void *ctx,
            uint8_t **out, uint32_t *out_len, uint32_t *root_at, char *err, uint32_t err_len,
            uint32_t *err_off) {
  arena a;
  parser p;
  placer pl;
  bj_value *v;
  uint32_t total;
  memset(&p, 0, sizeof p);
  a.alloc = alloc;
  a.ctx = ctx;
  p.a = &a;
  v = parse_text(&p, text, len, max_depth);
  if (!v) {
    if (err_len) snprintf(err, err_len, "%s", p.err);
    if (err_off) *err_off = p.err_off;
    return BJ_BAD_TEXT;
  }
  pl.d = d;
  pl.region = 0;
  pl.fill = 0;
  pl.failed = 0;
  pl.bump = align8(d->sizes[d->root]);
  place(&pl, d->root, v, 0);
  if (pl.failed) {
    if (err_len) snprintf(err, err_len, "%s", pl.err);
    if (err_off) *err_off = 0;
    return BJ_BAD_TEXT;
  }
  total = pl.bump;
  {
    uint8_t *region = (uint8_t *)alloc(ctx, (size_t)total + 8u);
    if (!region) return BJ_NO_MEM;
    memset(region, 0, total + 8u);
    pl.region = region;
    pl.fill = 1;
    pl.bump = align8(d->sizes[d->root]);
    place(&pl, d->root, v, 0);
    if (pl.failed) {
      if (err_len) snprintf(err, err_len, "%s", pl.err);
      if (err_off) *err_off = 0;
      return BJ_BAD_TEXT;
    }
    *out = region;
    *out_len = total;
    *root_at = 0;
  }
  return BJ_OK;
}
