/* sha256 and the canonical state walker. See hash.h; the bytes are bench_rt::binary::encode_with's. */
#include "hash.h"

static const uint32_t K[64] = {
    0x428a2f98u, 0x71374491u, 0xb5c0fbcfu, 0xe9b5dba5u, 0x3956c25bu, 0x59f111f1u, 0x923f82a4u, 0xab1c5ed5u,
    0xd807aa98u, 0x12835b01u, 0x243185beu, 0x550c7dc3u, 0x72be5d74u, 0x80deb1feu, 0x9bdc06a7u, 0xc19bf174u,
    0xe49b69c1u, 0xefbe4786u, 0x0fc19dc6u, 0x240ca1ccu, 0x2de92c6fu, 0x4a7484aau, 0x5cb0a9dcu, 0x76f988dau,
    0x983e5152u, 0xa831c66du, 0xb00327c8u, 0xbf597fc7u, 0xc6e00bf3u, 0xd5a79147u, 0x06ca6351u, 0x14292967u,
    0x27b70a85u, 0x2e1b2138u, 0x4d2c6dfcu, 0x53380d13u, 0x650a7354u, 0x766a0abbu, 0x81c2c92eu, 0x92722c85u,
    0xa2bfe8a1u, 0xa81a664bu, 0xc24b8b70u, 0xc76c51a3u, 0xd192e819u, 0xd6990624u, 0xf40e3585u, 0x106aa070u,
    0x19a4c116u, 0x1e376c08u, 0x2748774cu, 0x34b0bcb5u, 0x391c0cb3u, 0x4ed8aa4au, 0x5b9cca4fu, 0x682e6ff3u,
    0x748f82eeu, 0x78a5636fu, 0x84c87814u, 0x8cc70208u, 0x90befffau, 0xa4506cebu, 0xbef9a3f7u, 0xc67178f2u};

static uint32_t rotr(uint32_t x, unsigned n) { return (x >> n) | (x << (32u - n)); }

static void block(bh_sha *s, const uint8_t *p) {
  uint32_t w[64];
  uint32_t v[8];
  unsigned i;
  for (i = 0; i < 16; i++) {
    w[i] = ((uint32_t)p[4 * i] << 24) | ((uint32_t)p[4 * i + 1] << 16) | ((uint32_t)p[4 * i + 2] << 8) |
           (uint32_t)p[4 * i + 3];
  }
  for (i = 16; i < 64; i++) {
    uint32_t s0 = rotr(w[i - 15], 7) ^ rotr(w[i - 15], 18) ^ (w[i - 15] >> 3);
    uint32_t s1 = rotr(w[i - 2], 17) ^ rotr(w[i - 2], 19) ^ (w[i - 2] >> 10);
    w[i] = w[i - 16] + s0 + w[i - 7] + s1;
  }
  for (i = 0; i < 8; i++) v[i] = s->h[i];
  for (i = 0; i < 64; i++) {
    uint32_t s1 = rotr(v[4], 6) ^ rotr(v[4], 11) ^ rotr(v[4], 25);
    uint32_t ch = (v[4] & v[5]) ^ (~v[4] & v[6]);
    uint32_t t1 = v[7] + s1 + ch + K[i] + w[i];
    uint32_t s0 = rotr(v[0], 2) ^ rotr(v[0], 13) ^ rotr(v[0], 22);
    uint32_t maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
    uint32_t t2 = s0 + maj;
    v[7] = v[6];
    v[6] = v[5];
    v[5] = v[4];
    v[4] = v[3] + t1;
    v[3] = v[2];
    v[2] = v[1];
    v[1] = v[0];
    v[0] = t1 + t2;
  }
  for (i = 0; i < 8; i++) s->h[i] += v[i];
}

void bh_sha_init(bh_sha *s) {
  s->h[0] = 0x6a09e667u;
  s->h[1] = 0xbb67ae85u;
  s->h[2] = 0x3c6ef372u;
  s->h[3] = 0xa54ff53au;
  s->h[4] = 0x510e527fu;
  s->h[5] = 0x9b05688cu;
  s->h[6] = 0x1f83d9abu;
  s->h[7] = 0x5be0cd19u;
  s->bytes = 0;
  s->used = 0;
}

void bh_sha_update(bh_sha *s, const uint8_t *data, size_t n) {
  s->bytes += n;
  while (n > 0) {
    if (s->used == 0 && n >= 64) {
      block(s, data);
      data += 64;
      n -= 64;
      continue;
    }
    while (n > 0 && s->used < 64) {
      s->buf[s->used++] = *data++;
      n--;
    }
    if (s->used == 64) {
      block(s, s->buf);
      s->used = 0;
    }
  }
}

void bh_sha_final(bh_sha *s, uint8_t out[32]) {
  uint64_t bits = s->bytes * 8u;
  uint8_t pad = 0x80;
  uint8_t zero = 0;
  uint8_t len[8];
  unsigned i;
  for (i = 0; i < 8; i++) len[i] = (uint8_t)(bits >> (56 - 8 * i));
  bh_sha_update(s, &pad, 1);
  while (s->used != 56) bh_sha_update(s, &zero, 1);
  bh_sha_update(s, len, 8);
  for (i = 0; i < 8; i++) {
    out[4 * i] = (uint8_t)(s->h[i] >> 24);
    out[4 * i + 1] = (uint8_t)(s->h[i] >> 16);
    out[4 * i + 2] = (uint8_t)(s->h[i] >> 8);
    out[4 * i + 3] = (uint8_t)s->h[i];
  }
}

/* ---- the walk ---- */

typedef struct {
  bh_sha sha;
  const bh_desc *d;
  const uint8_t *mem;
  uint32_t len;
  bh_frame *frames;
  uint32_t cap;
  uint32_t top;
} walk;

enum { MODE_SEQ, MODE_LIST, MODE_MAP };

/* The w bytes at addr as a little-endian number, or BH_BAD_MEMORY past the memory. */
static int load(const walk *x, uint64_t addr, unsigned w, uint64_t *v) {
  unsigned i;
  uint64_t r = 0;
  if (addr + w > x->len) return BH_BAD_MEMORY;
  for (i = 0; i < w; i++) r |= (uint64_t)x->mem[addr + i] << (8 * i);
  *v = r;
  return BH_OK;
}

static void put(walk *x, const uint8_t *p, size_t n) { bh_sha_update(&x->sha, p, n); }

static void put_le(walk *x, uint64_t v, unsigned w) {
  uint8_t b[8];
  unsigned i;
  for (i = 0; i < w; i++) b[i] = (uint8_t)(v >> (8 * i));
  put(x, b, w);
}

static void put_leb(walk *x, uint64_t v) {
  uint8_t b[10];
  unsigned n = 0;
  do {
    uint8_t c = (uint8_t)(v & 0x7f);
    v >>= 7;
    b[n++] = v ? (uint8_t)(c | 0x80) : c;
  } while (v);
  put(x, b, n);
}

static int push(walk *x, uint32_t node, uint32_t at, uint32_t n, uint32_t base, uint32_t mode) {
  bh_frame *f;
  if (n == 0) return BH_OK;
  if (x->top == x->cap) return BH_STACK;
  f = &x->frames[x->top++];
  f->node = node;
  f->at = at;
  f->i = 0;
  f->n = n;
  f->base = base;
  f->mode = mode;
  return BH_OK;
}

/* The block the pointer at ptr_at names, and its length word (at +4: lists, strings, maps and sets alike). */
static int block_len(const walk *x, uint64_t ptr_at, uint32_t *p, uint32_t *n) {
  uint64_t v;
  int r = load(x, ptr_at, 4, &v);
  if (r) return r;
  if (v == 0) return BH_BAD_VALUE;
  *p = (uint32_t)v;
  r = load(x, v + 4u, 4, &v);
  if (r) return r;
  *n = (uint32_t)v;
  return BH_OK;
}

static int visit(walk *x, uint32_t ni, uint32_t at) {
  const bh_node *nd = &x->d->nodes[ni];
  uint64_t v = 0;
  uint64_t where = (uint64_t)at + nd->off;
  uint32_t p = 0;
  uint32_t n = 0;
  int r;
  switch (nd->kind) {
    case BH_UNIT:
      return BH_OK;
    case BH_INT:
    case BH_CHAR:
      r = load(x, where, nd->w, &v);
      if (r) return r;
      put_le(x, v, nd->w);
      return BH_OK;
    case BH_INTX:
      r = load(x, where, nd->w, &v);
      if (r) return r;
      if (nd->n && nd->w < 8 && (v >> (8 * nd->w - 1)) & 1u) v |= ~(uint64_t)0 << (8 * nd->w);
      put_le(x, v, 8);
      return BH_OK;
    case BH_BOOL:
      r = load(x, where, 1, &v);
      if (r) return r;
      put_le(x, v & 1u, 1);
      return BH_OK;
    case BH_F64:
      r = load(x, where, 8, &v);
      if (r) return r;
      if (((v >> 52) & 0x7ffu) == 0x7ffu && (v << 12) != 0) v = 0x7ff8000000000000u;
      put_le(x, v, 8);
      return BH_OK;
    case BH_F32:
      r = load(x, where, 4, &v);
      if (r) return r;
      if (((v >> 23) & 0xffu) == 0xffu && (v & 0x7fffffu) != 0) v = 0x7fc00000u;
      put_le(x, v, 4);
      return BH_OK;
    case BH_ENUM:
      r = load(x, where, nd->w, &v);
      if (r) return r;
      put_leb(x, v);
      return BH_OK;
    case BH_STR:
    case BH_BYTES:
      r = block_len(x, where, &p, &n);
      if (r) return r;
      if ((uint64_t)p + 12u + n > x->len) return BH_BAD_MEMORY;
      put_leb(x, n);
      put(x, x->mem + p + 12u, n);
      return BH_OK;
    case BH_SEQ:
    case BH_RECORD:
      return push(x, ni, at, nd->n, nd->a, MODE_SEQ);
    case BH_OPT:
      r = load(x, where, 1, &v);
      if (r) return r;
      if (v == 0) {
        put_le(x, 0, 1);
        return BH_OK;
      }
      put_le(x, 1, 1);
      return visit(x, nd->a, at);
    case BH_UNION: {
      uint32_t at_case;
      r = load(x, where, nd->w, &v);
      if (r) return r;
      if (v >= nd->b) return BH_BAD_VALUE;
      put_leb(x, v);
      at_case = x->d->kids[nd->a + (uint32_t)v];
      return push(x, ni, at, x->d->kids[at_case], at_case + 1u, MODE_SEQ);
    }
    case BH_BOX: {
      uint64_t contents;
      r = load(x, where, 4, &v);
      if (r) return r;
      if (v == 0) return BH_BAD_VALUE;
      /* the contents lie at v + b; a corrupt pointer near 2^32 would wrap that sum into the low
       * memory, so the address is checked in 64 bits before it is narrowed. */
      contents = v + nd->b;
      if (contents > x->len) return BH_BAD_MEMORY;
      return visit(x, nd->a, (uint32_t)contents);
    }
    case BH_LIST:
    case BH_SET:
      r = block_len(x, where, &p, &n);
      if (r) return r;
      put_leb(x, n);
      return push(x, nd->a, p + nd->n, n, nd->b, MODE_LIST);
    case BH_MAP:
      r = block_len(x, where, &p, &n);
      if (r) return r;
      put_leb(x, n);
      return push(x, ni, p + nd->n, n, 0, MODE_MAP);
    default:
      return BH_BAD_VALUE;
  }
}

/* The next child of the top frame, then the frame is advanced (and dropped when it was the last, so a
 * chain through a last field does not deepen the stack). */
static int step(walk *x) {
  bh_frame *f = &x->frames[x->top - 1];
  const bh_node *nd = &x->d->nodes[f->node];
  uint32_t child;
  uint32_t at;
  uint32_t i = f->i;
  switch (f->mode) {
    case MODE_SEQ:
      child = x->d->kids[f->base + i];
      at = f->at;
      break;
    case MODE_LIST: {
      /* a corrupt count can drive i so far that at + i*stride wraps u32 into the low memory; the
       * child's address is computed in 64 bits and refused past the memory. */
      uint64_t a = (uint64_t)f->at + (uint64_t)i * (uint64_t)f->base;
      if (a > x->len) return BH_BAD_MEMORY;
      child = f->node;
      at = (uint32_t)a;
      break;
    }
    default: {
      uint64_t a = (uint64_t)f->at + (uint64_t)(i >> 1) * (uint64_t)nd->b;
      if (a > x->len) return BH_BAD_MEMORY;
      child = x->d->kids[nd->a + (i & 1u)];
      at = (uint32_t)a;
      break;
    }
  }
  f->i = i + 1u;
  if (f->mode == MODE_MAP) {
    /* a map frame counts keys and values: n entries are 2n children. 2*n is computed in 64 bits:
     * a corrupt count past 2^31 would wrap it in u32 and pop the frame early. */
    if ((uint64_t)f->i == 2ull * f->n) x->top--;
  } else if (f->i == f->n) {
    x->top--;
  }
  return visit(x, child, at);
}

int bh_state_hash(const bh_desc *d, const uint8_t *mem, uint32_t mem_len, uint32_t at, bh_frame *frames,
                  uint32_t cap, uint8_t out[32]) {
  walk x;
  int r;
  x.d = d;
  x.mem = mem;
  x.len = mem_len;
  x.frames = frames;
  x.cap = cap;
  x.top = 0;
  bh_sha_init(&x.sha);
  put(&x, d->head, d->head_len);
  r = visit(&x, d->root, at);
  while (r == BH_OK && x.top > 0) r = step(&x);
  if (r != BH_OK) return r;
  bh_sha_final(&x.sha, out);
  return BH_OK;
}
