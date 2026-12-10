/* The child's side of the pipe: messages in on fd 0, out on fd 1, each [u32 type][u32 length][payload],
 * little-endian. In: 1 PING (echoed as 11), 2 CALL, 3 CALLBACK REPLY, 4 QUIT, 5 DUMP (the memory after the last call, as 14). Out: 11 PONG, 12 RESULT,
 * 13 CALLBACK (a bridged primitive for the parent to run), 9 ERROR (an internal error; the child stops).
 * The emitter writes, in front of this file, ENTRIES (the entry wrappers), DATA (the constants image) and
 * DATA_LEN. */

typedef struct { uint8_t *p; size_t len, cap; } Buf;
static void buf_need(Buf *b, size_t n) {
  if (b->len + n <= b->cap) return;
  size_t cap = b->cap ? b->cap : 4096;
  while (cap < b->len + n) cap *= 2;
  b->p = realloc(b->p, cap);
  if (!b->p) exit(4);
  b->cap = cap;
}
static void put32(Buf *b, u32 v) { buf_need(b, 4); memcpy(b->p + b->len, &v, 4); b->len += 4; }
static void put64(Buf *b, u64 v) { buf_need(b, 8); memcpy(b->p + b->len, &v, 8); b->len += 8; }
static void put_bytes(Buf *b, const void *s, size_t n) { buf_need(b, n); memcpy(b->p + b->len, s, n); b->len += n; }

static void send_all(const void *p, size_t n) {
  const uint8_t *q = p;
  while (n) {
    ssize_t w = write(1, q, n);
    if (w <= 0) exit(5);
    q += w;
    n -= (size_t)w;
  }
}
static void recv_all(void *p, size_t n) {
  uint8_t *q = p;
  while (n) {
    ssize_t r = read(0, q, n);
    if (r <= 0) exit(0); /* the parent closed the pipe */
    q += r;
    n -= (size_t)r;
  }
}
static void send_msg(u32 type, const Buf *b) {
  u32 hdr[2] = {type, (u32)b->len};
  /* one write for a small message; two for a large one */
  if (b->len <= 4096) {
    uint8_t tmp[4096 + 8];
    memcpy(tmp, hdr, 8);
    if (b->len) memcpy(tmp + 8, b->p, b->len);
    send_all(tmp, 8 + b->len);
  } else {
    send_all(hdr, 8);
    send_all(b->p, b->len);
  }
}
static u32 get32(const uint8_t **p) { u32 v; memcpy(&v, *p, 4); *p += 4; return v; }
static u64 get64(const uint8_t **p) { u64 v; memcpy(&v, *p, 8); *p += 8; return v; }

/* ---- the memory image shared with the parent: pages that differ from the last sync ---- */
#ifndef PAGE
#define PAGE 4096u
#endif
static u64 now_ns(void);
static u64 CB_NS; /* time spent waiting on the parent inside bridged calls, this call */
static uint8_t *S; /* the memory as of the last sync with the parent */
static u32 SLEN;

static void encode_sync(Buf *b) {
  put32(b, MLEN);
  put32(b, NCHUNKS);
  for (u32 i = 0; i < NCHUNKS; i++) { put32(b, CHUNK_AT[i]); put32(b, CHUNK_LEN[i]); }
  size_t at = b->len;
  put32(b, 0);
  u32 n = 0;
  for (u32 s = 0; s < MLEN; s += PAGE) {
    u32 e = s + PAGE < MLEN ? s + PAGE : MLEN;
    if (memcmp(M + s, S + s, e - s) == 0) continue;
    put32(b, s / PAGE);
    put32(b, e - s);
    put_bytes(b, M + s, e - s);
    memcpy(S + s, M + s, e - s);
    n++;
  }
  memcpy(b->p + at, &n, 4);
  SLEN = MLEN;
}
static void apply_sync(const uint8_t **p) {
  u32 len = get32(p), nch = get32(p);
  for (u32 i = 0; i < nch; i++) {
    u32 a = get32(p), l = get32(p);
    if (i >= NCHUNKS) { CHUNK_AT[NCHUNKS] = a; CHUNK_LEN[NCHUNKS++] = l; }
  }
  MLEN = len;
  u32 np = get32(p);
  for (u32 i = 0; i < np; i++) {
    u32 page = get32(p), l = get32(p);
    memcpy(M + (u64)page * PAGE, *p, l);
    memcpy(S + (u64)page * PAGE, *p, l);
    *p += l;
  }
  SLEN = MLEN;
}

/* ---- a bridged primitive: the parent runs it over its copy of the memory ---- */
static u32 rt_prim(u32 prim, u32 site, u32 args, u32 result) {
  u64 t0 = now_ns();
  Buf b = {0};
  put32(&b, prim); put32(&b, site); put32(&b, args); put32(&b, result);
  encode_sync(&b);
  send_msg(13, &b);
  free(b.p);
  u32 hdr[2];
  recv_all(hdr, 8);
  if (hdr[0] != 3) die_internal("rt_prim: an unexpected reply");
  uint8_t *pay = malloc(hdr[1] ? hdr[1] : 1);
  recv_all(pay, hdr[1]);
  const uint8_t *q = pay;
  u32 status = get32(&q);
  apply_sync(&q);
  free(pay);
  CB_NS += now_ns() - t0;
  if (status == 2 && rb_get32(RB_TRAP_KIND) == 0) die_internal("rt_prim: an internal error");
  return status;
}

/* ---- one call: Machine::begin, the entry's areas, the wrapper, the result ---- */
static u64 hash_memory(void) {
  u64 h = 0xcbf29ce484222325ull;
  for (u32 a = GUARD; a + 8 <= MLEN; a += 8) {
    u64 w;
    memcpy(&w, M + a, 8);
    h = (h ^ w) * 0x9e3779b97f4a7c15ull;
    h ^= h >> 32;
  }
  return h;
}
static u64 now_ns(void) {
  struct timespec t;
  clock_gettime(CLOCK_MONOTONIC, &t);
  return (u64)t.tv_sec * 1000000000ull + (u64)t.tv_nsec;
}

static void do_call(const uint8_t *p) {
  u32 entry = get32(&p), flags = get32(&p);
  u64 steps = get64(&p), cells = get64(&p);
  u32 depth = get32(&p), args_len = get32(&p);
  if (entry >= NENTRIES) die_internal("no such entry");
  /* begin: a fresh memory with the run block set and the image placed */
  memset(M, 0, MLEN);
  memset(S, 0, SLEN);
  SLEN = 0;
  NCHUNKS = 0;
  u32 end = (DATA_BASE + (u32)DATA_LEN + 15) & ~15u;
  MLEN = end > DATA_BASE ? end : DATA_BASE;
  if (DATA_LEN) memcpy(M + DATA_BASE, DATA, DATA_LEN);
  rb_set64(RB_STEPS_LEFT, steps);
  rb_set64(RB_CELLS_LEFT, cells);
  rb_set32(RB_DEPTH_LIMIT, depth);
  rb_set32(RB_HELD, 0xffffffffu);
  const struct Entry *e = &ENTRIES[entry];
  u32 res_off = (e->args_size + 15) & ~15u;
  u32 base = rt_chunk(res_off + e->result_size + 16);
  if (args_len > e->args_size) die_internal("too many argument bytes");
  memcpy(M + base, p, args_len);
  CB_NS = 0;
  u64 t0 = now_ns();
  u32 status = e->fn(base, base + res_off);
  u64 ns = now_ns() - t0;
  Buf b = {0};
  put32(&b, status);
  put32(&b, rb_get32(RB_TRAP_KIND));
  put32(&b, rb_get32(RB_TRAP_SITE));
  put32(&b, rb_get32(RB_LIVE));
  put32(&b, rb_get32(RB_COPIES));
  put32(&b, MLEN);
  put32(&b, rb_get32(RB_PEAK));
  put64(&b, steps - rb_get64(RB_STEPS_LEFT));
  put64(&b, cells - rb_get64(RB_CELLS_LEFT));
  put64(&b, (flags & 1) ? hash_memory() : 0);
  put64(&b, ns);
  put64(&b, CB_NS);
  put32(&b, e->result_size);
  put_bytes(&b, M + base + res_off, e->result_size);
  send_msg(12, &b);
  free(b.p);
}

int main(void) {
  M = calloc(1, MLIMIT);
  S = calloc(1, MLIMIT);
  if (!M || !S) return 4;
  for (;;) {
    u32 hdr[2];
    recv_all(hdr, 8);
    uint8_t *pay = malloc(hdr[1] ? hdr[1] : 1);
    recv_all(pay, hdr[1]);
    switch (hdr[0]) {
      case 1: { Buf b = {pay, hdr[1], hdr[1]}; send_msg(11, &b); break; }
      case 2: do_call(pay); break;
      case 5: { Buf b = {0}; put_bytes(&b, M + GUARD, MLEN - GUARD); send_msg(14, &b); free(b.p); break; }
      case 4: return 0;
      default: die_internal("an unknown message");
    }
    free(pay);
  }
}
