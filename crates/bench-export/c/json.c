/* The JSON codec of a state type. See json.h; the forms are bench_rt::json's over wb_base::json's.
 *
 * A value is held as a small tree (bj_value) built from the caller's allocator: bj_write reads the
 * memory through the descriptor table into a tree and writes it canonically, bj_read parses text into
 * a tree and lays it out in memory. The number text, the escapes, the key order, the parser's refusals
 * and the reader's error paths are wb_base::json and bench_rt::json's, ported; the one word not
 * shared is a repeated key's: wb_base escapes every code point its Debug tables call unprintable,
 * and C copies the ones above ASCII through (p_dup_key says which). */
#include "json.h"

#include <math.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* The end of a derived field's path in the table's `paths` pool (c/hash.h). */
#define BJ_PATH_END 0xFFFFFFFFu

/* ---- the value tree ---- */

enum { V_NULL = BJ_ROOT_NULL, V_BOOL = BJ_ROOT_BOOL, V_NUM = BJ_ROOT_NUMBER, V_STR = BJ_ROOT_STRING,
       V_ARR = BJ_ROOT_ARRAY, V_OBJ = BJ_ROOT_OBJECT };

typedef struct bj_value bj_value;
/* An object's entry: the key by its bytes and length, since a key may hold a NUL (`\u0000`) and a
 * comparison by C string would read it as the shorter name. */
typedef struct bj_entry {
  char *k;
  uint32_t klen;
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

static int obj_push(arena *a, bj_value *obj, char *k, uint32_t klen, bj_value *v) {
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
  obj->u.obj.e[obj->u.obj.n].klen = klen;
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

/* Two NUL-terminated UTF-8 strings (the writer's keys are the table's names, which hold no NUL) in
 * JavaScript's default order: by UTF-16 code unit, which differs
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

/* When fabs(x)'s exact expansion is an exact tie at sci's precision, rewrite sci to the
 * larger-magnitude candidate: Rust's {:e} takes the larger one when two shortest decimals are
 * equally near (probed: every exact tie in tests/it/json_ties.rs takes the ceil), while printf's
 * %.*e rounds a tie half to even. A tie at p digits (sci's digit count, decimal exponent e10)
 * means 2*fabs(x)*10^(p-1-e10) is an odd integer; with fabs(x) = m*2^E exactly (m an integer)
 * and s = p-1-e10, A = E+1+s, that integer is w2 = m*2^A*5^s, so the test is exact integer
 * arithmetic: divide m by 5^(-s) when s < 0 and by 2^(-A) when A < 0, then require A <= 0 and
 * the quotient odd. Both candidates of a tie read back as fabs(x): each is half a decimal
 * step away, and that step is never exactly a float's half-ulp (10^j = 2^a forces j = a = 0,
 * a half-integer tie in the ulp-1 region, where floats are integers), so the larger one is
 * emitted as (w2+1)/2, whose digit count carries to e10+1 only at 10^p. */
static void tie_up(char *sci, size_t cap, double v) {
  int e10, p, s, A, i;
  int e2;
  double f;
  unsigned long long m, q, w2, c;
  char digits[24], tmp[48];
  const char *e;
  if (!(v > 0.0) || isinf(v)) return; /* zero, nan, infinity: no tie */
  e = strchr(sci, 'e');
  if (e == NULL) return;
  e10 = atoi(e + 1);
  for (p = 0, i = 0; sci[i] && sci[i] != 'e' && sci[i] != 'E'; i++) {
    if (sci[i] >= '0' && sci[i] <= '9') p++; /* the f32 text may carry a '-' */
  }
  /* fabs(x) = m*2^(e2-53) exactly: frexp's mantissa scaled to an integer. */
  f = frexp(v, &e2);
  m = (unsigned long long)ldexp(f, 53); /* exact: in [2^52, 2^53) */
  s = p - 1 - e10;
  A = (e2 - 53) + 1 + s;
  q = m;
  if (s < 0) {
    int t = -s;
    if (t > 22) return; /* 5^23 > 2^53 >= m: it cannot divide */
    for (i = 0; i < t; i++) {
      if (q % 5 != 0) return;
      q /= 5;
    }
  }
  if (A > 0) return; /* w2 even */
  if (A < 0) {
    int k = -A;
    if (k > 63) return; /* 2^64 > 2^53 >= m */
    if ((q & ((1ULL << k) - 1)) != 0) return;
    q >>= k;
  }
  w2 = q;
  for (i = 0; i < s; i++) w2 *= 5; /* w2 < 2*10^p <= 2*10^17: no overflow */
  if ((w2 & 1) == 0) return; /* not odd: not a tie */
  c = (w2 + 1) / 2; /* the ceil candidate */
  snprintf(digits, sizeof digits, "%llu", c);
  {
    size_t nd = strlen(digits);
    snprintf(tmp, sizeof tmp, "%c.%se%+03d", digits[0], digits + 1, e10 + (nd > (size_t)p));
    snprintf(sci, cap, "%s", tmp);
  }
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
  tie_up(sci, sizeof sci, fabs(x));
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

/* The number text of an f64, exposed for the record's `params` (c/record.c): the form
 * wb_base::json::number_text gives, so a record's params read as the page's do. */
int bj_f64_text(char *buf, double x) { return f64_text(buf, x); }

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
  tie_up(sci, sizeof sci, fabs((double)x));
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
        w_string(w, (const uint8_t *)v->u.obj.e[i].k, v->u.obj.e[i].klen);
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
    /* strtod wants a terminated token: a short one is copied to the stack, a long one (wb_base reads
     * a token of any length as an f64) to the arena */
    char tmp[64];
    char *tok = tmp;
    size_t n = p->i - start;
    if (n >= sizeof tmp) {
      tok = az(p->a, n + 1u);
      if (!tok) {
        p_fail(p, start, "out of memory");
        return 0;
      }
    }
    memcpy(tok, p->b + start, n);
    tok[n] = 0;
    return vnum(p->a, strtod(tok, NULL));
  }
}

static int p_hex4(parser *p, size_t at, uint32_t *out) {
  uint32_t n = 0;
  int i;
  if (p->i + 4 > p->len) {
    p_fail(p, at, "short \\u escape");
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
      p_fail(p, at, "bad \\u escape");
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

/* ---- the dedup table: set members, map keys, and an object's keys ---- */

/* The members seen so far of a set or the keys of a map (the placer fills them), or an object's
 * keys as the parser meets them: an open-addressed table of the members' hashes, so a repeated one
 * is found without comparing every pair. `cap` slots hold at most `cap / 2` members, so the load
 * never passes one half and the probe stays short. */
typedef struct {
  uint64_t *h;
  bj_value **val;
  uint32_t *slot; /* 1 + the member's index; 0 for empty */
  uint32_t cap;   /* slots: a power of two, twice the member array */
  uint32_t n;     /* members in the table */
} dedup;

/* The table's arrays for `n` members, from the arena; 0 when it cannot hold them. */
static int dedup_alloc(arena *a, dedup *t, uint32_t n) {
  uint32_t cap = 4;
  if (n > 0x20000000u) return 0;
  while (cap < n * 2u) cap <<= 1;
  t->h = az(a, (size_t)(cap / 2u) * sizeof *t->h);
  t->val = az(a, (size_t)(cap / 2u) * sizeof *t->val);
  t->slot = az(a, (size_t)cap * sizeof *t->slot);
  if (!t->h || !t->val || !t->slot) return 0;
  memset(t->slot, 0, (size_t)cap * sizeof *t->slot);
  t->cap = cap;
  t->n = n;
  return 1;
}

/* Add the member x under index i and hash h: 1 when an equal one (eq says so) is already there. */
static int dedup_add(dedup *t, uint32_t i, uint64_t h, bj_value *x,
                     int (*eq)(void *ctx, const bj_value *a, const bj_value *b), void *ctx) {
  uint32_t mask = t->cap - 1u;
  uint32_t s = (uint32_t)(h ^ (h >> 32)) & mask;
  while (t->slot[s]) {
    uint32_t j = t->slot[s] - 1u;
    if (t->h[j] == h && eq(ctx, t->val[j], x)) return 1;
    s = (s + 1u) & mask;
  }
  t->slot[s] = i + 1u;
  t->h[i] = h;
  t->val[i] = x;
  return 0;
}

/* A key's hash, FNV-1a over its bytes: a NUL is part of a name (bj_entry's note). */
static uint64_t key_hash(const uint8_t *s, uint32_t n) {
  uint64_t h = 0xcbf29ce484222325ULL;
  uint32_t i;
  for (i = 0; i < n; i++) {
    h ^= s[i];
    h *= 0x100000001b3ULL;
  }
  return h;
}

/* An object's keys compare by length and bytes, as bench-rt's reader compares its OrderedMap's
 * keys; a NUL is part of a name, so a C string comparison would read the shorter name. */
static int key_eq(void *ctx, const bj_value *a, const bj_value *b) {
  (void)ctx;
  return a->u.str.len == b->u.str.len && memcmp(a->u.str.s, b->u.str.s, a->u.str.len) == 0;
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

/* A repeated key, worded as wb_base's reader words it: `duplicate key {k:?}` - the key in Rust's
 * Debug spelling: `"` and `\` escaped, tab, newline and carriage return by name, a NUL as \0, every
 * other control character (C0 and C1) and DEL as \u{..} in lowercase, and every other code point
 * as itself (the text is valid UTF-8). wb_base also escapes the code points above ASCII that its
 * tables call unprintable - the non-ASCII spaces, format and unassigned characters; C copies those
 * through, the one word of a refusal the two readers do not share. */
static void p_dup_key(parser *p, size_t key_at, const uint8_t *k, uint32_t klen) {
  scratch sc;
  uint32_t i = 0;
  sc.b = 0;
  sc.len = 0;
  sc.cap = 0;
  sc.a = p->a;
  sc.bad = 0;
  if (!s_put(&sc, (const uint8_t *)"duplicate key \"", 15)) {
    p_fail(p, key_at, "out of memory");
    return;
  }
  while (i < klen && !sc.bad) {
    uint32_t start = i;
    uint32_t cp = k[i];
    if (cp >= 0x80u) {
      const uint8_t *q = k + i;
      cp = utf8_next(&q);
      i = (uint32_t)(q - k);
    } else {
      i++;
    }
    if (cp == '"' || cp == '\\') {
      uint8_t two[2] = {'\\', (uint8_t)cp};
      if (!s_put(&sc, two, 2)) break;
    } else if (cp == '\n') {
      if (!s_put(&sc, (const uint8_t *) "\\n", 2)) break;
    } else if (cp == '\r') {
      if (!s_put(&sc, (const uint8_t *) "\\r", 2)) break;
    } else if (cp == '\t') {
      if (!s_put(&sc, (const uint8_t *) "\\t", 2)) break;
    } else if (cp == 0u) {
      if (!s_put(&sc, (const uint8_t *) "\\0", 2)) break;
    } else if (cp < 0x20u || cp == 0x7fu || (cp >= 0x80u && cp <= 0x9fu)) {
      char u[12];
      int n = snprintf(u, sizeof u, "\\u{%x}", (unsigned)cp);
      if (!s_put(&sc, (const uint8_t *) u, (uint32_t) n)) break;
    } else {
      if (!s_put(&sc, k + start, i - start)) break;
    }
  }
  if (sc.bad || !s_put(&sc, (const uint8_t *) "\"", 1)) {
    p_fail(p, key_at, "out of memory");
    return;
  }
  p_fail(p, key_at, (const char *) sc.b);
}

static bj_value *p_object(parser *p, uint32_t depth) {
  bj_value *v;
  dedup t = {0, 0, 0, 0, 0}; /* the object's keys met so far */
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
    uint32_t klen;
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
    /* The duplicate check: the table the placer fills for set members and map keys, keyed by the
     * key's bytes. The parser does not know the key count, so the table grows as the keys fill it
     * (the load never passes one half), rehashed into a larger one from the arena, the old left
     * behind as arr_push and obj_push leave theirs. */
    if (t.n * 2u >= t.cap) {
      dedup next;
      uint32_t j;
      if (!dedup_alloc(p->a, &next, t.n * 2u)) {
        p_fail(p, p->i, "out of memory");
        return 0;
      }
      for (j = 0; j < t.n; j++) dedup_add(&next, j, t.h[j], t.val[j], key_eq, 0);
      next.n = t.n; /* the arrays are sized for twice what the table holds */
      t = next;
    }
    if (dedup_add(&t, t.n, key_hash((const uint8_t *)kbuf, klen), key, key_eq, 0)) {
      p_dup_key(p, key_at, (const uint8_t *)kbuf, klen);
      return 0;
    }
    t.n++;
    p_ws(p);
    if (!p_eat(p, ':')) {
      p_fail(p, p->i, "expected ':'");
      return 0;
    }
    p_ws(p);
    val = p_value(p, depth + 1);
    if (!val) return 0;
    if (!obj_push(p->a, v, kbuf, klen, val)) return 0;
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
          if (!obj_push(r->a, v2, (char *)fname, (uint32_t)strlen(fname), cv)) return 0;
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
          if (!fields || !obj_push(r->a, body, (char *)case_name, (uint32_t)strlen(case_name), fields))
            return 0;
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
    case BH_LIST:
    case BH_SET: {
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
 * allocator in one piece and filled; the two walks place every block at the same offset.
 *
 * Every refusal is found in the measuring walk, so the region is only taken for a text that reads: the
 * checks that need the arena (a set's or map's repeated member) run in that walk alone (`check`), and
 * the filling walk, which meets only texts the measure passed, cannot refuse. */

/* One step of the path to the value being placed: a field or case name, or an index. */
typedef struct {
  const char *name; /* 0 for an index */
  uint32_t len;
  uint32_t idx;
} seg;

typedef struct {
  const bh_desc *d;
  arena *a;
  uint8_t *region; /* 0 while measuring */
  uint32_t bump;
  int fill;
  int check; /* the measuring walk: the arena-backed checks run */
  int failed;
  int nomem;
  seg *segs;
  uint32_t nseg, cap_seg;
  char *err; /* the first refusal's reason, in the caller's buffer */
  uint32_t err_len;
} placer;

static uint32_t align8(uint32_t x) { return (x + 7u) & ~7u; }

/* ---- the refusal's words: bench-rt/src/json.rs's, with its path prefix ---- */

typedef struct {
  char *b;
  uint32_t cap, len;
} msg;

static void o_put(msg *o, const char *s, size_t n) {
  size_t room;
  if (!o->cap) return;
  room = (size_t)o->cap - 1u - o->len;
  if (n > room) n = room;
  memcpy(o->b + o->len, s, n);
  o->len += (uint32_t)n;
}

static void o_cstr(msg *o, const char *s) { o_put(o, s, strlen(s)); }

static void o_u32(msg *o, uint32_t x) {
  char t[16];
  int n = snprintf(t, sizeof t, "%u", (unsigned)x);
  o_put(o, t, (size_t)n);
}

static void o_num(msg *o, double x) {
  char t[64];
  int n = f64_text(t, x);
  o_put(o, t, (size_t)n);
}

static int o_sink(void *ctx, const char *text, size_t n) {
  o_put((msg *)ctx, text, n);
  return 0;
}

static void o_end(msg *o) {
  if (o->cap) o->b[o->len] = 0;
}

/* What the value is, as bench-rt's `found` spells it: a scalar as written (a string of up to 40
 * characters quoted), a container by kind. */
static void o_found(msg *o, const bj_value *v) {
  if (!v) {
    o_cstr(o, "nothing");
    return;
  }
  switch (v->t) {
    case V_NULL: o_cstr(o, "null"); break;
    case V_BOOL: o_cstr(o, v->u.b ? "true" : "false"); break;
    case V_NUM: o_num(o, v->u.num); break;
    case V_STR: {
      uint32_t i, chars = 0;
      for (i = 0; i < v->u.str.len; i++)
        if ((v->u.str.s[i] & 0xc0u) != 0x80u) chars++;
      if (chars <= 40u) {
        writer w;
        w.sink = o_sink;
        w.ctx = o;
        w.failed = 0;
        w_string(&w, v->u.str.s, v->u.str.len);
      } else {
        o_cstr(o, "a long string");
      }
      break;
    }
    case V_ARR: o_cstr(o, "an array"); break;
    default: o_cstr(o, "an object"); break;
  }
}

/* Begin the refusal: the first one is the text's, the rest are dropped. It opens with the path of the
 * value being placed (`$.field[3]`, as bench-rt's reader tracks it) and `: `. */
static msg fail_begin(placer *pl) {
  msg o;
  uint32_t i;
  o.b = pl->err;
  o.cap = pl->failed || !pl->err ? 0u : pl->err_len;
  o.len = 0;
  if (pl->failed) return o;
  pl->failed = 1;
  o_put(&o, "$", 1);
  for (i = 0; i < pl->nseg; i++) {
    const seg *s = &pl->segs[i];
    if (s->name) {
      o_put(&o, ".", 1);
      o_put(&o, s->name, s->len);
    } else {
      o_put(&o, "[", 1);
      o_u32(&o, s->idx);
      o_put(&o, "]", 1);
    }
  }
  o_put(&o, ": ", 2);
  return o;
}

static void run_out_of_memory(placer *pl) {
  pl->failed = 1;
  pl->nomem = 1;
}

/* Enter a field or case name (len bytes) or, with name 0, an index. 0 when the path could not grow. */
static int seg_push(placer *pl, const char *name, uint32_t len, uint32_t idx) {
  if (pl->nseg == pl->cap_seg) {
    uint32_t ncap = pl->cap_seg ? pl->cap_seg * 2u : 32u;
    seg *next = az(pl->a, (size_t)ncap * sizeof *next);
    if (!next) {
      run_out_of_memory(pl);
      return 0;
    }
    if (pl->nseg) memcpy(next, pl->segs, (size_t)pl->nseg * sizeof *next);
    pl->segs = next;
    pl->cap_seg = ncap;
  }
  pl->segs[pl->nseg].name = name;
  pl->segs[pl->nseg].len = len;
  pl->segs[pl->nseg].idx = idx;
  pl->nseg++;
  return 1;
}

static void seg_pop(placer *pl) { pl->nseg--; }

/* The node's type as the checker shows it (the table's tynames pool). */
static const char *ty_name(const bh_desc *d, uint32_t ni) { return d->names[d->tynames[ni]]; }

/* `expected <type>, got <what the value is>`, with the reader's note in parentheses when it has one. */
static void fail_expected_ty(placer *pl, const char *ty, const bj_value *v, const char *note) {
  msg o = fail_begin(pl);
  o_cstr(&o, "expected ");
  o_cstr(&o, ty);
  o_cstr(&o, ", got ");
  o_found(&o, v);
  if (note) {
    o_put(&o, " (", 2);
    o_cstr(&o, note);
    o_put(&o, ")", 1);
  }
  o_end(&o);
}

static void fail_expected(placer *pl, uint32_t ni, const bj_value *v) {
  fail_expected_ty(pl, ty_name(pl->d, ni), v, 0);
}

/* A name from the table (a C string, never holding a NUL) is the key or string of len bytes. */
static int name_is(const char *name, const uint8_t *s, uint32_t len) {
  return strlen(name) == len && memcmp(name, s, len) == 0;
}

/* ---- reading a scalar as bench-rt's reader reads it ---- */

#define NOTE_DIGITS "a whole number in range, written as a string of digits"
#define NOTE_53 "a number of more than 53 bits is written as a string of digits"
#define NOTE_WHOLE "not a whole number in range"

/* An integer of w bytes (signed or not), shown as `ty`, read from a number or, for 64 bits, a string
 * of digits. Returns 1 and the held bits, or 0 with the refusal. */
static int read_int(placer *pl, const bj_value *v, unsigned w, int sgn, const char *ty, uint64_t *raw) {
  if (v && v->t == V_STR && w == 8) {
    const uint8_t *s = v->u.str.s;
    uint32_t n = v->u.str.len, k = 0;
    int negative = 0, over = 0;
    uint64_t m = 0;
    if (n > 0 && s[0] == '-') {
      negative = 1;
      k = 1;
    }
    if (k == n) {
      fail_expected_ty(pl, ty, v, NOTE_DIGITS);
      return 0;
    }
    for (; k < n; k++) {
      uint64_t digit;
      if (s[k] < '0' || s[k] > '9') {
        fail_expected_ty(pl, ty, v, NOTE_DIGITS);
        return 0;
      }
      digit = (uint64_t)(s[k] - '0');
      if (m > (UINT64_MAX - digit) / 10u) over = 1;
      m = m * 10u + digit;
    }
    if (over || (!sgn && negative && m != 0) || (sgn && negative && m > 9223372036854775808ULL) ||
        (sgn && !negative && m > 9223372036854775807ULL)) {
      fail_expected_ty(pl, ty, v, NOTE_DIGITS);
      return 0;
    }
    *raw = negative ? ~m + 1u : m;
    return 1;
  }
  if (v && v->t == V_NUM) {
    double x = v->u.num;
    /* past 2^53 a 64-bit type reads only a string of digits (an infinity is past it too) */
    if (w == 8 && fabs(x) >= 9007199254740992.0) {
      fail_expected_ty(pl, ty, v, NOTE_53);
      return 0;
    }
    if (!isfinite(x) || x != trunc(x) || fabs(x) >= 1.7e38) {
      fail_expected_ty(pl, ty, v, NOTE_WHOLE);
      return 0;
    }
    if (w == 8) {
      if (!sgn && x < 0.0) {
        fail_expected_ty(pl, ty, v, NOTE_WHOLE);
        return 0;
      }
      *raw = (uint64_t)(int64_t)x;
    } else if (sgn) {
      double half = (double)(1ull << (8u * w - 1u));
      if (x < -half || x > half - 1.0) {
        fail_expected_ty(pl, ty, v, NOTE_WHOLE);
        return 0;
      }
      *raw = (uint64_t)(int64_t)x;
    } else {
      double top = (double)((1ull << (8u * w)) - 1ull);
      if (x < 0.0 || x > top) {
        fail_expected_ty(pl, ty, v, NOTE_WHOLE);
        return 0;
      }
      *raw = (uint64_t)x;
    }
    return 1;
  }
  fail_expected_ty(pl, ty, v, 0);
  return 0;
}

/* The smallest f64 that rounds to an infinite f32: FLT_MAX plus half its last place. */
#define F32_OVERFLOW 3.4028235677973366e38

/* A float shown as `ty`: a finite number, or "nan", "inf", "-inf" as a string; an f32 rounds to its
 * own width and one past the range does not fit. Returns 1 and the value, or 0 with the refusal. */
static int read_float(placer *pl, const bj_value *v, int is32, const char *ty, double *out_x) {
  double x;
  if (v && v->t == V_NUM) {
    if (!isfinite(v->u.num)) {
      msg o = fail_begin(pl);
      o_cstr(&o, "a non-finite number: write \"nan\", \"inf\" or \"-inf\" as a string");
      o_end(&o);
      return 0;
    }
    x = v->u.num;
  } else if (v && v->t == V_STR) {
    const uint8_t *s = v->u.str.s;
    if (name_is("nan", s, v->u.str.len)) x = NAN;
    else if (name_is("inf", s, v->u.str.len)) x = INFINITY;
    else if (name_is("-inf", s, v->u.str.len)) x = -INFINITY;
    else {
      fail_expected_ty(pl, ty, v, 0);
      return 0;
    }
  } else {
    fail_expected_ty(pl, ty, v, 0);
    return 0;
  }
  if (is32) {
    if (isfinite(x) && fabs(x) >= F32_OVERFLOW) {
      msg o = fail_begin(pl);
      o_num(&o, x);
      o_cstr(&o, " does not fit f32");
      o_end(&o);
      return 0;
    }
    x = (double)(float)x;
  }
  *out_x = x;
  return 1;
}

/* Hold a ranged number to its bounds (the table's `ranges`), as the reader does once the base reads. */
static int in_range(placer *pl, const bh_node *nd, double x) {
  const bh_range *r;
  double lo, hi;
  if (!nd->a) return 1;
  r = &pl->d->ranges[nd->a - 1u];
  memcpy(&lo, &r->lo, 8);
  memcpy(&hi, &r->hi, 8);
  if (x >= lo && x <= hi) return 1;
  {
    msg o = fail_begin(pl);
    o_num(&o, x);
    o_cstr(&o, " is outside ");
    o_cstr(&o, pl->d->names[r->show]);
    o_end(&o);
  }
  return 0;
}

/* ---- the text's fields, cases and defaults ---- */

/* The value of the object entry named k (len bytes), or 0. */
static bj_value *obj_field(const bj_value *v, const char *k, uint32_t len) {
  uint32_t i;
  if (!v || v->t != V_OBJ) return 0;
  for (i = 0; i < v->u.obj.n; i++)
    if (v->u.obj.e[i].klen == len && memcmp(v->u.obj.e[i].k, k, len) == 0) return v->u.obj.e[i].v;
  return 0;
}

/* The end of a record's run of defaults, and the entry of a field whose default the host could not run. */
#define DEF_END 0xFFFFFFFFu
#define DEF_NONE 0xFFFFFFFFu
#define DEF_ABSENT 0xFFFFFFFEu

/* The names-pool index of record nd's field i default's JSON text; DEF_NONE when the field has a
 * default the table does not hold; DEF_ABSENT when it has none. */
static uint32_t default_of(const bh_desc *d, const bh_node *nd, uint32_t i) {
  const uint32_t *p;
  if (!nd->b) return DEF_ABSENT;
  for (p = &d->defaults[nd->b - 1u]; p[0] != DEF_END; p += 2)
    if (p[0] == i) return p[1];
  return DEF_ABSENT;
}

/* The default of record nd's field i, read from its text; 0 when the field has none to read. */
static bj_value *default_value(placer *pl, const bh_node *nd, uint32_t i) {
  uint32_t at = default_of(pl->d, nd, i);
  parser p;
  const char *text;
  if (at == DEF_ABSENT || at == DEF_NONE) return 0;
  text = pl->d->names[at];
  memset(&p, 0, sizeof p);
  p.a = pl->a;
  return parse_text(&p, text, strlen(text), BJ_MAX_DEPTH);
}

/* What the text gives record nd's field i: the entry of the object, else the field's default, else 0. */
static bj_value *field_of(placer *pl, const bh_node *nd, uint32_t i, const bj_value *obj) {
  const char *name = pl->d->names[nd->off + i];
  bj_value *v = obj_field(obj, name, (uint32_t)strlen(name));
  return v ? v : default_value(pl, nd, i);
}

/* A union's value as the text spells it: a case name, or an object of the one case and its body. */
static int union_parts(const bj_value *v, const uint8_t **name, uint32_t *len, bj_value **body) {
  *body = 0;
  if (v->t == V_STR) {
    *name = v->u.str.s;
    *len = v->u.str.len;
    return 1;
  }
  if (v->t == V_OBJ && v->u.obj.n == 1) {
    *name = (const uint8_t *)v->u.obj.e[0].k;
    *len = v->u.obj.e[0].klen;
    *body = v->u.obj.e[0].v;
    return 1;
  }
  return 0;
}

/* The tag of the case the name spells, or -1. */
static uint32_t case_tag(const bh_desc *d, const bh_node *nd, const uint8_t *name, uint32_t len) {
  uint32_t i;
  for (i = 0; i < nd->b; i++)
    if (name_is(d->names[nd->n + i], name, len)) return i;
  return (uint32_t)-1;
}

/* ---- equality of two read values, as bench-rt's keys hold it (SameValueZero) ---- */

/* The values are ones the placer has already read, so each is of its node's shape; `a` and `b` are
 * absent only for an optional the text left out. A set's or map's members are told apart by this
 * equality, which sees through the text's spelling (1 and 1.0, an omitted optional and a null). */
static int veq(placer *pl, uint32_t ni, const bj_value *a, const bj_value *b);
static uint64_t vhash(placer *pl, uint32_t ni, const bj_value *v);

static uint64_t mix(uint64_t h, uint64_t x) {
  h ^= x + 0x9e3779b97f4a7c15ULL + (h << 6) + (h >> 2);
  return h;
}

static uint64_t bytes_hash(const uint8_t *s, uint32_t n) {
  uint64_t h = 1469598103934665603ULL;
  uint32_t i;
  for (i = 0; i < n; i++) h = (h ^ s[i]) * 1099511628211ULL;
  return h;
}

/* A float's held value for comparing and hashing: -0 is 0, every NaN one NaN. */
static uint64_t float_bits(double x) {
  uint64_t bits;
  if (isnan(x)) return 0x7ff8000000000000ULL;
  if (x == 0.0) return 0;
  memcpy(&bits, &x, 8);
  return bits;
}

static int float_of(placer *pl, const bh_node *nd, const bj_value *v, double *x) {
  return read_float(pl, v, nd->kind == BH_F32, "", x);
}

static int veq_node(placer *pl, uint32_t ni, const bj_value *a, const bj_value *b) {
  const bh_desc *d = pl->d;
  const bh_node *nd = &d->nodes[ni];
  uint32_t i;
  switch (nd->kind) {
    case BH_UNIT: return 1;
    case BH_INT:
    case BH_INTX: {
      uint64_t x = 0, y = 0;
      read_int(pl, a, nd->w, nd->n != 0, "", &x);
      read_int(pl, b, nd->w, nd->n != 0, "", &y);
      return x == y;
    }
    case BH_BOOL: return a->u.b == b->u.b;
    case BH_F64:
    case BH_F32: {
      double x = 0, y = 0;
      float_of(pl, nd, a, &x);
      float_of(pl, nd, b, &y);
      return float_bits(x) == float_bits(y);
    }
    case BH_CHAR:
    case BH_ENUM:
    case BH_STR: return a->u.str.len == b->u.str.len && memcmp(a->u.str.s, b->u.str.s, a->u.str.len) == 0;
    case BH_BYTES:
      if (a->u.arr.n != b->u.arr.n) return 0;
      for (i = 0; i < a->u.arr.n; i++)
        if (a->u.arr.v[i]->u.num != b->u.arr.v[i]->u.num) return 0;
      return 1;
    case BH_SEQ:
      for (i = 0; i < nd->n; i++)
        if (!veq(pl, d->kids[nd->a + i], a->u.arr.v[i], b->u.arr.v[i])) return 0;
      return 1;
    case BH_RECORD:
      for (i = 0; i < nd->n; i++) {
        uint32_t child = d->kids[nd->a + i];
        if (d->derived[child]) continue;
        if (!veq(pl, child, field_of(pl, nd, i, a), field_of(pl, nd, i, b))) return 0;
      }
      return 1;
    case BH_OPT: return veq(pl, nd->a, a, b);
    case BH_UNION: {
      const uint8_t *na = NULL, *nb = NULL; /* union_parts sets both: gcc cannot see it */
      uint32_t la = 0, lb = 0, ta, tb;
      bj_value *ba, *bb;
      union_parts(a, &na, &la, &ba);
      union_parts(b, &nb, &lb, &bb);
      ta = case_tag(d, nd, na, la);
      tb = case_tag(d, nd, nb, lb);
      if (ta != tb) return 0;
      return veq(pl, d->kids[d->kids[nd->a + ta] + 1], ba, bb);
    }
    case BH_BOX: return veq(pl, nd->a, a, b);
    case BH_LIST:
      if (a->u.arr.n != b->u.arr.n) return 0;
      for (i = 0; i < a->u.arr.n; i++)
        if (!veq(pl, nd->a, a->u.arr.v[i], b->u.arr.v[i])) return 0;
      return 1;
    case BH_SET: {
      uint32_t j;
      if (a->u.arr.n != b->u.arr.n) return 0;
      for (i = 0; i < a->u.arr.n; i++) {
        int found = 0;
        for (j = 0; j < b->u.arr.n && !found; j++) found = veq(pl, nd->a, a->u.arr.v[i], b->u.arr.v[j]);
        if (!found) return 0;
      }
      return 1;
    }
    default: { /* BH_MAP */
      uint32_t j;
      if (a->u.arr.n != b->u.arr.n) return 0;
      for (i = 0; i < a->u.arr.n; i++) {
        int found = 0;
        const bj_value *pa = a->u.arr.v[i];
        for (j = 0; j < b->u.arr.n && !found; j++) {
          const bj_value *pb = b->u.arr.v[j];
          found = veq(pl, d->kids[nd->a], pa->u.arr.v[0], pb->u.arr.v[0]) &&
                  veq(pl, d->kids[nd->a + 1], pa->u.arr.v[1], pb->u.arr.v[1]);
        }
        if (!found) return 0;
      }
      return 1;
    }
  }
}

static int veq(placer *pl, uint32_t ni, const bj_value *a, const bj_value *b) {
  if (pl->d->nodes[ni].kind == BH_OPT) {
    int pa = a && a->t != V_NULL, pb = b && b->t != V_NULL;
    if (pa != pb) return 0;
    return !pa || veq_node(pl, pl->d->nodes[ni].a, a, b);
  }
  return veq_node(pl, ni, a, b);
}

static uint64_t vhash_node(placer *pl, uint32_t ni, const bj_value *v) {
  const bh_desc *d = pl->d;
  const bh_node *nd = &d->nodes[ni];
  uint64_t h = nd->kind;
  uint32_t i;
  switch (nd->kind) {
    case BH_UNIT: return h;
    case BH_INT:
    case BH_INTX: {
      uint64_t x = 0;
      read_int(pl, v, nd->w, nd->n != 0, "", &x);
      return mix(h, x);
    }
    case BH_BOOL: return mix(h, (uint64_t)(v->u.b != 0));
    case BH_F64:
    case BH_F32: {
      double x = 0;
      float_of(pl, nd, v, &x);
      return mix(h, float_bits(x));
    }
    case BH_CHAR:
    case BH_ENUM:
    case BH_STR: return mix(h, bytes_hash(v->u.str.s, v->u.str.len));
    case BH_BYTES:
      for (i = 0; i < v->u.arr.n; i++) h = mix(h, (uint64_t)v->u.arr.v[i]->u.num);
      return h;
    case BH_SEQ:
      for (i = 0; i < nd->n; i++) h = mix(h, vhash(pl, d->kids[nd->a + i], v->u.arr.v[i]));
      return h;
    case BH_RECORD:
      for (i = 0; i < nd->n; i++) {
        uint32_t child = d->kids[nd->a + i];
        if (d->derived[child]) continue;
        h = mix(h, vhash(pl, child, field_of(pl, nd, i, v)));
      }
      return h;
    case BH_OPT: return vhash_node(pl, nd->a, v);
    case BH_UNION: {
      const uint8_t *name = NULL;
      uint32_t len = 0, tag;
      bj_value *body;
      union_parts(v, &name, &len, &body);
      tag = case_tag(d, nd, name, len);
      return mix(mix(h, tag), vhash(pl, d->kids[d->kids[nd->a + tag] + 1], body));
    }
    case BH_BOX: return vhash(pl, nd->a, v);
    case BH_LIST:
      for (i = 0; i < v->u.arr.n; i++) h = mix(h, vhash(pl, nd->a, v->u.arr.v[i]));
      return h;
    case BH_SET: {
      uint64_t sum = 0;
      for (i = 0; i < v->u.arr.n; i++) sum += vhash(pl, nd->a, v->u.arr.v[i]);
      return mix(h, sum);
    }
    default: { /* BH_MAP: the members are the entries, in no order */
      uint64_t sum = 0;
      for (i = 0; i < v->u.arr.n; i++) {
        const bj_value *pair = v->u.arr.v[i];
        sum += mix(vhash(pl, d->kids[nd->a], pair->u.arr.v[0]), vhash(pl, d->kids[nd->a + 1], pair->u.arr.v[1]));
      }
      return mix(h, sum);
    }
  }
}

/* An absent or null optional hashes alike, whatever the text spelled. */
static uint64_t vhash(placer *pl, uint32_t ni, const bj_value *v) {
  if (pl->d->nodes[ni].kind == BH_OPT) {
    if (!v || v->t == V_NULL) return 0x0badf00dULL;
    return mix(1, vhash_node(pl, pl->d->nodes[ni].a, v));
  }
  return vhash_node(pl, ni, v);
}

/* The placer's half of the table (its arrays and probe are the parser's, before p_array): a member
 * is a typed value, which compares by its node's type, so `1` and `1.0` are one set member. */
static int dedup_init(placer *pl, dedup *t, uint32_t n) {
  if (!dedup_alloc(pl->a, t, n)) {
    run_out_of_memory(pl);
    return 0;
  }
  return 1;
}

/* dedup_add's comparison for typed members: the placer and the member's node. */
typedef struct {
  placer *pl;
  uint32_t ni;
} member_ty;

static int member_eq(void *ctx, const bj_value *a, const bj_value *b) {
  const member_ty *m = ctx;
  return veq(m->pl, m->ni, a, b);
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

static void place(placer *pl, uint32_t ni, bj_value *v, uint32_t at);

/* An object's fields placed as record node `ni`'s (a record, or the body of a union's case), at `at`.
 * bench-rt's reader: no member the record lacks, then each field in order: read, else its default, else
 * none for an optional, else missing. A derived field is computed, so the text may omit it. */
static void place_fields(placer *pl, uint32_t ni, bj_value *obj, uint32_t at) {
  const bh_desc *d = pl->d;
  const bh_node *nd = &d->nodes[ni];
  uint32_t i, j;
  for (i = 0; i < obj->u.obj.n; i++) {
    int known = 0;
    for (j = 0; j < nd->n && !known; j++)
      known = name_is(d->names[nd->off + j], (const uint8_t *)obj->u.obj.e[i].k, obj->u.obj.e[i].klen);
    if (!known) {
      msg o = fail_begin(pl);
      o_put(&o, "`", 1);
      o_put(&o, obj->u.obj.e[i].k, obj->u.obj.e[i].klen);
      o_cstr(&o, "` is not a field here (");
      for (j = 0; j < nd->n; j++) {
        if (j) o_put(&o, ", ", 2);
        o_cstr(&o, d->names[nd->off + j]);
      }
      o_put(&o, ")", 1);
      o_end(&o);
      return;
    }
  }
  for (i = 0; i < nd->n; i++) {
    uint32_t child = d->kids[nd->a + i];
    const char *fname = d->names[nd->off + i];
    uint32_t flen = (uint32_t)strlen(fname);
    bj_value *val;
    if (d->derived[child]) continue; /* not read from the text; it is computed */
    val = field_of(pl, nd, i, obj);
    if (!val) {
      if (d->nodes[child].kind == BH_OPT) {
        place(pl, child, 0, at); /* an optional the text leaves out is none */
        continue;
      }
      {
        msg o = fail_begin(pl);
        if (default_of(d, nd, i) == DEF_NONE) {
          o_cstr(&o, "the field `");
          o_cstr(&o, fname);
          o_cstr(&o, "` has a default only the built program can run, so the text must give it");
        } else {
          o_cstr(&o, "the field `");
          o_cstr(&o, fname);
          o_cstr(&o, "` is missing");
        }
        o_end(&o);
      }
      return;
    }
    if (!seg_push(pl, fname, flen, 0)) return;
    place(pl, child, val, at);
    seg_pop(pl);
    if (pl->failed) return;
  }
  if (pl->fill) {
    /* each derived field is computed from its path (bench-rt's `Rec::refresh`): the path's target
     * lies in the same region, so its bytes are the value */
    for (i = 0; i < nd->n; i++) {
      uint32_t child = d->kids[nd->a + i];
      const uint32_t *p;
      uint32_t t;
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
      if (!v || v->t != V_NULL) fail_expected(pl, ni, v);
      break;
    case BH_INT:
    case BH_INTX: {
      uint64_t raw = 0;
      if (!read_int(pl, v, nd->w, nd->n != 0, ty_name(d, ni), &raw)) return;
      if (!in_range(pl, nd, (double)(int64_t)raw)) return;
      for (i = 0; i < nd->w; i++) {
        if (pl->fill) pl->region[at + nd->off + i] = (uint8_t)(raw >> (8 * i));
      }
      break;
    }
    case BH_BOOL:
      if (!v || v->t != V_BOOL) {
        fail_expected(pl, ni, v);
        return;
      }
      if (pl->fill) pl->region[at + nd->off] = v->u.b ? 1 : 0;
      break;
    case BH_CHAR: {
      uint32_t cp;
      const uint8_t *q;
      if (!v || v->t != V_STR || v->u.str.len == 0) {
        fail_expected(pl, ni, v);
        return;
      }
      q = v->u.str.s;
      cp = utf8_next(&q);
      if (q != v->u.str.s + v->u.str.len) {
        fail_expected(pl, ni, v);
        return;
      }
      for (i = 0; i < 4; i++) {
        if (pl->fill) pl->region[at + nd->off + i] = (uint8_t)(cp >> (8 * i));
      }
      break;
    }
    case BH_F64:
    case BH_F32: {
      double x = 0;
      if (!read_float(pl, v, nd->kind == BH_F32, ty_name(d, ni), &x)) return;
      if (!in_range(pl, nd, x)) return;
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
        fail_expected(pl, ni, v);
        return;
      }
      for (i = 0; i < nd->n; i++)
        if (name_is(d->names[nd->b + i], v->u.str.s, v->u.str.len)) {
          idx = i;
          break;
        }
      if (idx == (uint32_t)-1) {
        msg o = fail_begin(pl);
        o_put(&o, "`", 1);
        o_put(&o, (const char *)v->u.str.s, v->u.str.len);
        o_cstr(&o, "` is not a member of ");
        o_cstr(&o, ty_name(d, ni));
        o_cstr(&o, " (");
        for (i = 0; i < nd->n; i++) {
          if (i) o_put(&o, ", ", 2);
          o_cstr(&o, d->names[nd->b + i]);
        }
        o_put(&o, ")", 1);
        o_end(&o);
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
        fail_expected(pl, ni, v);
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
      /* a Bytes reads as an array of u8, each read as the integer type it is */
      uint32_t block_at, len, k;
      if (!v || v->t != V_ARR) {
        fail_expected(pl, ni, v);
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
      }
      for (k = 0; k < len; k++) {
        uint64_t raw = 0;
        if (!seg_push(pl, 0, 0, k)) return;
        if (!read_int(pl, v->u.arr.v[k], 1, 0, "u8", &raw)) return;
        seg_pop(pl);
        if (pl->fill) pl->region[block_at + 12u + k] = (uint8_t)raw;
      }
      break;
    }
    case BH_SEQ: {
      /* a tuple or a vector: an array of exactly its parts */
      if (!v || v->t != V_ARR || v->u.arr.n != nd->n) {
        fail_expected(pl, ni, v);
        return;
      }
      for (i = 0; i < nd->n; i++) {
        if (!seg_push(pl, 0, 0, i)) return;
        place(pl, d->kids[nd->a + i], v->u.arr.v[i], at);
        seg_pop(pl);
        if (pl->failed) return;
      }
      break;
    }
    case BH_RECORD:
      if (!v || v->t != V_OBJ) {
        fail_expected(pl, ni, v);
        return;
      }
      place_fields(pl, ni, v, at);
      break;
    case BH_OPT: {
      int present = v && v->t != V_NULL;
      if (pl->fill) pl->region[at + nd->off] = present ? 1 : 0;
      if (present) place(pl, nd->a, v, at);
      break;
    }
    case BH_UNION: {
      uint32_t tag, at_case, rec;
      const uint8_t *name = 0;
      uint32_t nlen = 0;
      bj_value *body = 0;
      if (!v) {
        fail_expected(pl, ni, v);
        return;
      }
      if (is_name_value(d, nd)) {
        /* a name's value is transparent: its payload decides the case, and the text carries no tag */
        msg o = fail_begin(pl);
        o_cstr(&o, ty_name(d, ni));
        o_cstr(&o, " is a name; only the built program reads it");
        o_end(&o);
        return;
      }
      if (v->t != V_STR && v->t != V_OBJ) {
        fail_expected(pl, ni, v);
        return;
      }
      if (!union_parts(v, &name, &nlen, &body)) {
        msg o = fail_begin(pl);
        o_cstr(&o, "expected one case of ");
        o_cstr(&o, ty_name(d, ni));
        o_cstr(&o, " as {\"<case>\": {...}}, got ");
        o_found(&o, v);
        o_end(&o);
        return;
      }
      tag = case_tag(d, nd, name, nlen);
      if (tag == (uint32_t)-1) {
        msg o = fail_begin(pl);
        o_put(&o, "`", 1);
        o_put(&o, (const char *)name, nlen);
        o_cstr(&o, "` is not a case of ");
        o_cstr(&o, ty_name(d, ni));
        o_cstr(&o, " (");
        for (i = 0; i < nd->b; i++) {
          if (i) o_put(&o, ", ", 2);
          o_cstr(&o, d->names[nd->n + i]);
        }
        o_put(&o, ")", 1);
        o_end(&o);
        return;
      }
      at_case = d->kids[nd->a + tag];
      rec = d->kids[at_case + 1];
      if (!body && d->nodes[rec].n != 0) {
        msg o = fail_begin(pl);
        o_cstr(&o, "case `");
        o_put(&o, (const char *)name, nlen);
        o_cstr(&o, "` has fields: write {\"");
        o_put(&o, (const char *)name, nlen);
        o_cstr(&o, "\": {...}}");
        o_end(&o);
        return;
      }
      if (pl->fill)
        for (i = 0; i < nd->w; i++) pl->region[at + nd->off + i] = (uint8_t)(tag >> (8 * i));
      if (!body) break;
      if (!seg_push(pl, d->names[nd->n + tag], (uint32_t)strlen(d->names[nd->n + tag]), 0)) return;
      if (body->t != V_OBJ) {
        msg o = fail_begin(pl);
        o_cstr(&o, "expected an object of fields, got ");
        o_found(&o, body);
        o_end(&o);
        return;
      }
      place_fields(pl, rec, body, at);
      seg_pop(pl);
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
      if (pl->failed) return;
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
    case BH_LIST:
    case BH_SET: {
      uint32_t block_at, count;
      uint32_t limit = d->limits[ni];
      if (!v || v->t != V_ARR) {
        fail_expected(pl, ni, v);
        return;
      }
      count = v->u.arr.n;
      if (nd->kind == BH_LIST && limit && count > limit - 1u) {
        msg o = fail_begin(pl);
        o_cstr(&o, ty_name(d, ni));
        o_cstr(&o, " holds at most ");
        o_u32(&o, limit - 1u);
        o_cstr(&o, " items, got ");
        o_u32(&o, count);
        o_end(&o);
        return;
      }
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
      for (i = 0; i < count; i++) {
        if (!seg_push(pl, 0, 0, i)) return;
        place(pl, nd->a, v->u.arr.v[i], block_at + nd->n + i * nd->b);
        seg_pop(pl);
        if (pl->failed) return;
      }
      if (nd->kind == BH_SET && pl->check && count > 1u) {
        /* a set holds each member once: the first one met again is the refusal, as the reader inserts
         * the members in order */
        dedup t;
        member_ty mt = {pl, nd->a};
        if (!dedup_init(pl, &t, count)) return;
        for (i = 0; i < count; i++) {
          if (dedup_add(&t, i, vhash(pl, nd->a, v->u.arr.v[i]), v->u.arr.v[i], member_eq, &mt)) {
            if (!seg_push(pl, 0, 0, i)) return;
            {
              msg o = fail_begin(pl);
              o_cstr(&o, "a duplicate set member");
              o_end(&o);
            }
            return;
          }
        }
      }
      break;
    }
    default: { /* BH_MAP */
      uint32_t block_at, count;
      uint32_t limit = d->limits[ni];
      dedup t;
      member_ty mt;
      int dedupe;
      if (!v || v->t != V_ARR) {
        fail_expected(pl, ni, v);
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
      dedupe = pl->check && count > 1u;
      mt.pl = pl;
      mt.ni = d->kids[nd->a];
      if (dedupe && !dedup_init(pl, &t, count)) return;
      for (i = 0; i < count; i++) {
        bj_value *pair = v->u.arr.v[i];
        uint32_t ent = block_at + nd->n + i * nd->b;
        if (!seg_push(pl, 0, 0, i)) return;
        if (!pair || pair->t != V_ARR || pair->u.arr.n != 2) {
          msg o = fail_begin(pl);
          o_cstr(&o, "expected a [key, value] pair, got ");
          o_found(&o, pair);
          o_end(&o);
          return;
        }
        if (!seg_push(pl, 0, 0, 0)) return;
        place(pl, d->kids[nd->a], pair->u.arr.v[0], ent);
        seg_pop(pl);
        if (pl->failed) return;
        if (!seg_push(pl, 0, 0, 1)) return;
        place(pl, d->kids[nd->a + 1], pair->u.arr.v[1], ent);
        seg_pop(pl);
        if (pl->failed) return;
        if (dedupe && dedup_add(&t, i, vhash(pl, d->kids[nd->a], pair->u.arr.v[0]),
                                pair->u.arr.v[0], member_eq, &mt)) {
          msg o = fail_begin(pl);
          o_cstr(&o, "a duplicate map key");
          o_end(&o);
          return;
        }
        seg_pop(pl);
      }
      /* counted once the keys are known to be distinct: a repeated one is its own refusal */
      if (limit && count > limit - 1u) {
        msg o = fail_begin(pl);
        o_cstr(&o, ty_name(d, ni));
        o_cstr(&o, " holds at most ");
        o_u32(&o, limit - 1u);
        o_cstr(&o, " entries, got ");
        o_u32(&o, count);
        o_end(&o);
        return;
      }
      break;
    }
  }
}

int bj_read(const bh_desc *d, const char *text, size_t len, uint32_t max_depth, bj_alloc alloc, void *ctx,
            uint8_t **out_region, uint32_t *out_len, uint32_t *root_at, char *err, uint32_t err_len,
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
  memset(&pl, 0, sizeof pl);
  pl.d = d;
  pl.a = &a;
  pl.check = 1;
  pl.err = err;
  pl.err_len = err_len;
  pl.bump = align8(d->sizes[d->root]);
  place(&pl, d->root, v, 0);
  if (pl.failed) {
    if (err_off) *err_off = 0;
    if (pl.nomem) return BJ_NO_MEM;
    return BJ_BAD_TEXT;
  }
  total = pl.bump;
  {
    uint8_t *region = (uint8_t *)alloc(ctx, (size_t)total + 8u);
    if (!region) return BJ_NO_MEM;
    memset(region, 0, total + 8u);
    pl.region = region;
    pl.fill = 1;
    pl.check = 0;
    pl.nseg = 0;
    pl.bump = align8(d->sizes[d->root]);
    place(&pl, d->root, v, 0);
    if (pl.failed) {
      if (err_len && err) snprintf(err, err_len, "%s", "the text read, then did not");
      if (err_off) *err_off = 0;
      return pl.nomem ? BJ_NO_MEM : BJ_BAD_TEXT;
    }
    *out_region = region;
    *out_len = total;
    *root_at = 0;
  }
  return BJ_OK;
}

int bj_parse(const char *text, size_t len, uint32_t max_depth, bj_alloc alloc, void *ctx,
             uint32_t *root_kind, char *err, uint32_t err_len, uint32_t *err_off) {
  arena a;
  parser p;
  bj_value *v;
  memset(&p, 0, sizeof p);
  a.alloc = alloc;
  a.ctx = ctx;
  p.a = &a;
  v = parse_text(&p, text, len, max_depth);
  if (!v) {
    if (err_len && err) snprintf(err, err_len, "%s", p.err);
    if (err_off) *err_off = p.err_off;
    return BJ_BAD_TEXT;
  }
  if (root_kind) *root_kind = v->t;
  return BJ_OK;
}

/* ---- a store's document: an object by field name (bj_doc_*) ----
 *
 * What the host's store holds for a Program: one JSON object whose members are the Program's `persist`
 * fields, as `wb run --store` writes it. The members read and write by the descriptor of the state
 * record, each at the node of its field, so the codec needs no table of its own. */

int bj_doc_parse(const char *text, size_t len, uint32_t max_depth, bj_alloc alloc, void *ctx, bj_doc **out,
                 char *err, uint32_t err_len, uint32_t *err_off) {
  arena a;
  parser p;
  bj_value *v;
  memset(&p, 0, sizeof p);
  a.alloc = alloc;
  a.ctx = ctx;
  p.a = &a;
  *out = 0;
  v = parse_text(&p, text, len, max_depth);
  if (!v) {
    if (err_len && err) snprintf(err, err_len, "%s", p.err);
    if (err_off) *err_off = p.err_off;
    return BJ_BAD_TEXT;
  }
  if (v->t != V_OBJ) {
    if (err_len && err) snprintf(err, err_len, "%s", "the document is not a JSON object");
    if (err_off) *err_off = 0;
    return BJ_BAD_TEXT;
  }
  *out = v;
  return BJ_OK;
}

int bj_doc_empty(bj_alloc alloc, void *ctx, bj_doc **out) {
  arena a;
  bj_value *v;
  a.alloc = alloc;
  a.ctx = ctx;
  v = vnew(&a);
  *out = v;
  if (!v) return BJ_NO_MEM;
  v->t = V_OBJ;
  return BJ_OK;
}

int bj_doc_has(const bj_doc *doc, const char *name) { return obj_field(doc, name, (uint32_t)strlen(name)) != 0; }

int bj_doc_read(const bh_desc *d, uint32_t ni, uint32_t end, const bj_doc *doc, const char *name,
                uint32_t max_depth, bj_alloc alloc, void *ctx, uint8_t **out_region, uint32_t *out_len,
                char *err, uint32_t err_len) {
  arena a;
  placer pl;
  bj_value *v = obj_field(doc, name, (uint32_t)strlen(name));
  uint32_t base, total;
  (void)max_depth;
  *out_region = 0;
  *out_len = 0;
  if (!v) return BJ_OK;
  a.alloc = alloc;
  a.ctx = ctx;
  memset(&pl, 0, sizeof pl);
  pl.d = d;
  pl.a = &a;
  pl.check = 1;
  pl.err = err;
  pl.err_len = err_len;
  /* the field's own bytes lie at their offsets in the region (where the state has them); the blocks it
   * points to follow them */
  base = align8(end);
  pl.bump = base;
  place(&pl, ni, v, 0);
  if (pl.failed) return pl.nomem ? BJ_NO_MEM : BJ_BAD_TEXT;
  total = pl.bump;
  {
    uint8_t *region = (uint8_t *)alloc(ctx, (size_t)total + 8u);
    if (!region) return BJ_NO_MEM;
    memset(region, 0, (size_t)total + 8u);
    pl.region = region;
    pl.fill = 1;
    pl.check = 0;
    pl.nseg = 0;
    pl.bump = base;
    place(&pl, ni, v, 0);
    if (pl.failed) return pl.nomem ? BJ_NO_MEM : BJ_BAD_TEXT;
    *out_region = region;
    *out_len = total;
  }
  return BJ_OK;
}

static int member_named(const bj_member *m, uint32_t nm, const bj_entry *e) {
  uint32_t i;
  for (i = 0; i < nm; i++)
    if (strlen(m[i].name) == e->klen && memcmp(m[i].name, e->k, e->klen) == 0) return 1;
  return 0;
}

int bj_doc_write(const bh_desc *d, const uint8_t *mem, uint32_t mem_len, uint32_t at, const bj_member *m,
                 uint32_t nm, const bj_doc *doc, int drop_unknown, uint32_t max_depth, bj_alloc alloc,
                 void *actx, bj_sink sink, void *sctx) {
  arena a;
  memread r;
  writer w;
  bj_value *obj;
  uint32_t i;
  a.alloc = alloc;
  a.ctx = actx;
  r.d = d;
  r.mem = mem;
  r.len = mem_len;
  r.a = &a;
  r.max_depth = max_depth;
  r.failed = 0;
  obj = vnew(&a);
  if (!obj) return BJ_NO_MEM;
  obj->t = V_OBJ;
  if (doc && doc->t == V_OBJ && !drop_unknown) {
    for (i = 0; i < doc->u.obj.n; i++) {
      const bj_entry *e = &doc->u.obj.e[i];
      if (member_named(m, nm, e)) continue;
      if (!obj_push(&a, obj, e->k, e->klen, e->v)) return BJ_NO_MEM;
    }
  }
  for (i = 0; i < nm; i++) {
    bj_value *v = mem_to_val(&r, m[i].node, at, 0);
    if (!v || r.failed) return BJ_BAD_MEMORY;
    if (!obj_push(&a, obj, (char *)(uintptr_t)m[i].name, (uint32_t)strlen(m[i].name), v)) return BJ_NO_MEM;
  }
  w.sink = sink;
  w.ctx = sctx;
  w.failed = 0;
  canon(&w, obj, 0, max_depth);
  return w.failed ? BJ_STACK : BJ_OK;
}

uint32_t bj_doc_unknown(const bj_doc *doc, const bj_member *m, uint32_t nm, char *buf, size_t cap) {
  uint32_t i, n = 0;
  size_t used = 0;
  if (cap) buf[0] = 0;
  if (!doc || doc->t != V_OBJ) return 0;
  for (i = 0; i < doc->u.obj.n; i++) {
    const bj_entry *e = &doc->u.obj.e[i];
    if (member_named(m, nm, e)) continue;
    if (cap && used + e->klen + 6u < cap)
      used += (size_t)snprintf(buf + used, cap - used, "%s`%.*s`", n ? ", " : "", (int)e->klen, e->k);
    n++;
  }
  return n;
}
