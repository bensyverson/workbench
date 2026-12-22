/* record.c: the run's record, the same for every Program. It is appended to the unit after `c/session.c`
 * (src/record.rs), which calls it at the places listed in its "THE RECORD" comment, and writes a
 * `wb-run-record` (crates/wb-run/src/log.rs: RECORD_FORMAT) to `wb_options.record` as the run goes. A record
 * a native run wrote replays in the page, under `wb play --replay` on every engine, and the page's own record
 * of the same run is the same record (see the README, "The record", for what differs).
 *
 * WHAT IS WRITTEN, AND WHEN. The opening is written by `open` (the format, the hash of `init`'s state, `hashes`
 * begun); one entry of `hashes` for each step, in order, written when the step after it ends (the last step's
 * waits for `close`, which hashes it; a trap writes the last good step's entry with the hash of the state the
 * trap left intact); the rest at `close`: the inputs (`log`), the instant the run reached (`T`), where it
 * stopped, and the blobs. Two arrays grow while a run goes (the steps and the inputs), and a JSON text
 * cannot be written in one pass with both, so the steps are streamed and the inputs are held in a block of the run's memory (the
 * text of each, about 100 bytes and what its value takes) until `close`. The keys are not in `canonical`'s sorted
 * order, which no reader depends on (wb-run reads by key).
 *
 * WHAT A STEP LOGS. Every input the step applies, at the step's instant (a save's outcome excepted, below):
 * the wall clock when it moved (`host.date`, [host.date-log]), each event the step takes, a value input's value
 * when it differs from what the last step read. The kept values read at `open` are the first entry (`host.store`, T = 0). A give has no
 * stamp of its own in C: the instant that takes it stamps it, which is what a replay does. Hashes: `hashEvery`
 * is `checkpoints`: the state is hashed after the first step, after a step a second or more past the last
 * hashed one (wb-run's `checkpoint_every`), and after the last step at `close` or at a trap: a trap leaves
 * the last good step's state intact (the step's result is copied back only when the step succeeds), so that
 * entry keeps a hash there too, as the page's record seals it at the stop; the other steps keep their
 * instant and their inputs and no hash, as the page's record does. A `memory` trap writes no stop
 * (`bs_rec_stopped`).
 *
 * A SAVE'S OUTCOME is an input the host made: logged when the host answers (not when the step takes it),
 * under the outcome port's name, stamped a millisecond after the instant that asked, as wb-run stamps it
 * ([host.outcome]); the next step lists it. On a clock under a millisecond it is logged when it is due
 * (c/session.c, `bs_late_in`), or at `close`, so the log stays in the order of its stamps. The bytes are copied and held until `close`, once per hash, and
 * written to `blobs` then. `Decode` and `Encode` are refused a record at `open` (c/session.c).
 *
 * THE COST. The inputs' text, the saved files and a table of hash frames are blocks of the run's memory, so a
 * run that records needs room for them: a trap `memory` is what a run too small for its record answers. The
 * sink may be slow
 * and may refuse (a nonzero answer): the run says so once through `note` (code `record`), writes nothing more, and
 * goes on; the record is then incomplete and says nothing of it. */

#define BS_REC_FRAMES 256u         /* the hash walk's frames, to start (grown to BS_REC_FRAMES_MAX) */
#define BS_REC_FRAMES_MAX 262144u

typedef void (*bs_rput)(bs_run *r, const char *t, size_t n);

/* Text to the sink. After a refusal the rest is dropped. */
static void bs_rec_out(bs_run *r, const char *t, size_t n) {
  if (r->rec_dead || !n) return;
  if (r->opt.record(r->opt.record_ctx, t, n) != 0) {
    r->rec_dead = 1;
    bs_say(r, "record", "the record's sink refused text, so the record is incomplete");
  }
}

/* Text to the inputs' block, which grows by doubling inside the run's memory. */
static void bs_rec_buf(bs_run *r, const char *t, size_t n) {
  Cx *x = &r->x;
  if (r->rec_dead || !n) return;
  if ((u64)r->rec_in_len + n > r->rec_in_cap) {
    u32 cap = r->rec_in_cap ? r->rec_in_cap : 1024u, grown;
    while ((u64)cap < (u64)r->rec_in_len + n) cap *= 2u;
    grown = r->prog->alloc_raw(x, cap);
    if (r->rec_in_len) memcpy(x->mem + grown, x->mem + r->rec_in, r->rec_in_len);
    if (r->rec_in) r->prog->free_raw(x, r->rec_in, r->rec_in_cap);
    r->rec_in = grown;
    r->rec_in_cap = cap;
  }
  memcpy(x->mem + r->rec_in + r->rec_in_len, t, n);
  r->rec_in_len += (u32)n;
}

static int bs_rec_bufsink(void *ctx, const char *t, size_t n) {
  bs_rec_buf((bs_run *)ctx, t, n);
  return 0;
}

static void bs_rec_text(bs_run *r, bs_rput put, const char *s) { put(r, s, strlen(s)); }

static void bs_rec_num(bs_run *r, bs_rput put, u64 v) {
  char b[24];
  int n = snprintf(b, sizeof b, "%llu", (unsigned long long)v);
  put(r, b, (size_t)n);
}

/* A string as JSON text (the names written here are identifiers, but a Program's name is the author's). */
static void bs_rec_strn(bs_run *r, bs_rput put, const char *s, size_t len) {
  const char *end = s + len;
  put(r, "\"", 1);
  for (; s < end; s++) {
    char b[8];
    unsigned char c = (unsigned char)*s;
    if (c == '"' || c == '\\') {
      b[0] = '\\';
      b[1] = (char)c;
      put(r, b, 2);
    } else if (c < 0x20u) {
      int n = snprintf(b, sizeof b, "\\u%04x", (unsigned)c);
      put(r, b, (size_t)n);
    } else {
      put(r, s, 1);
    }
  }
  put(r, "\"", 1);
}

static void bs_rec_str(bs_run *r, bs_rput put, const char *s) { bs_rec_strn(r, put, s, strlen(s)); }

static u64 bs_rec_gcd(u64 a, u64 b) {
  while (b) {
    u64 t = a % b;
    a = b;
    b = t;
  }
  return a;
}

/* `"<n>/<d>"` reduced, as the record keeps a stamp. */
static void bs_rec_secs(bs_run *r, bs_rput put, u64 n, u64 d) {
  u64 g = bs_rec_gcd(n, d);
  if (!g) g = 1;
  put(r, "\"", 1);
  bs_rec_num(r, put, n / g);
  put(r, "/", 1);
  bs_rec_num(r, put, d / g);
  put(r, "\"", 1);
}

static void bs_rec_hex(bs_run *r, bs_rput put, const uint8_t *h, u32 n) {
  static const char dig[] = "0123456789abcdef";
  char b[64];
  u32 i;
  for (i = 0; i < n; i++) {
    b[2u * i] = dig[h[i] >> 4];
    b[2u * i + 1u] = dig[h[i] & 15u];
  }
  put(r, b, 2u * n);
}

/* The run's instants are whole multiples of 1/den seconds: the clock's period, a millisecond for a demand
 * Program or an instant a composition named. The next step's instant is `at` of them. */
static u64 bs_rec_den(const bs_run *r) { return r->at_set ? 1000u : r->prog->period_d; }

static u64 bs_rec_next(const bs_run *r) {
  if (r->at_set) return r->at_ms;
  return (r->tick + (r->prog->clock == BS_CLOCK_DEMAND ? 1u : 0u)) * r->prog->period_n;
}

/* The state's hash, by the table. A walk that needs more frames than there are asks for four times as many
 * (the block is the run's, so this may trap `memory`; `grow` is 0 where a trap cannot be caught). */
static int bs_rec_hash(bs_run *r, uint8_t out[32], int grow) {
  Cx *x = &r->x;
  const bs_prog *pg = r->prog;
  for (;;) {
    int rc;
    if (!r->rec_fr) return BH_STACK;
    rc = bh_state_hash((const bh_desc *)pg->sdesc, x->mem, x->mem_len, pg->state_home,
                       (bh_frame *)(x->mem + r->rec_fr), r->rec_fr_n, out);
    if (rc == BH_STACK && grow && r->rec_fr_n < BS_REC_FRAMES_MAX) {
      u32 n = r->rec_fr_n * 4u, at = pg->alloc_raw(x, n * (u32)sizeof(bh_frame));
      pg->free_raw(x, r->rec_fr, r->rec_fr_n * (u32)sizeof(bh_frame));
      r->rec_fr = at;
      r->rec_fr_n = n;
      continue;
    }
    return rc;
  }
}

/* A state that does not hash is the run's trap: it is no state the page could replay. */
static void bs_rec_hash_or_die(bs_run *r, uint8_t out[32]) {
  if (bs_rec_hash(r, out, 1) != BH_OK) bench_die(&r->x, "the state does not hash, so it cannot be recorded");
}

/* ---- the opening ---- */

/* `open` has run `init`: the record's head, with the hash of that state (before the kept values are read). */
static wb_status bs_rec_open(bs_run *r) {
  Cx *x = &r->x;
  uint8_t h[32];
  if (!r->opt.record) return WB_OK;
  if (setjmp(x->fail)) {
    bs_stop(r, 1, bs_hook_site(r->prog, BS_INIT));
    return WB_TRAPPED;
  }
  r->rec_fr_n = BS_REC_FRAMES;
  r->rec_fr = r->prog->alloc_raw(x, BS_REC_FRAMES * (u32)sizeof(bh_frame));
  bs_rec_hash_or_die(r, h);
  r->rec_on = 1;
  bs_rec_text(r, bs_rec_out, "{\"catchUp\":\"1/15\",\"format\":\"wb-run-record\",\"hashEvery\":\"checkpoints\",\"init\":\"");
  bs_rec_hex(r, bs_rec_out, h, 32);
  if (r->prog->nparams) {
    /* every top-level param's build-time value, by name, as the export wrote it in wb-run's form: a replay
     * lists all of them (an adjustable one or not) and a record that lacks one is refused */
    bs_rec_text(r, bs_rec_out, "\",\"params\":");
    bs_rec_text(r, bs_rec_out, r->prog->params_json);
    bs_rec_text(r, bs_rec_out, ",\"pacing\":\"nominal\",\"rebuildInits\":[],\"hashes\":[");
  } else {
    bs_rec_text(r, bs_rec_out, "\",\"pacing\":\"nominal\",\"rebuildInits\":[],\"hashes\":[");
  }
  return WB_OK;
}

/* ---- the inputs ---- */

/* `{"T":"<at>","kind":"<kind>","name":"<name>","value":` */
static void bs_rec_head(bs_run *r, bs_rput put, const char *kind, const char *name, u64 n, u64 d) {
  bs_rec_text(r, put, "{\"T\":");
  bs_rec_secs(r, put, n, d);
  bs_rec_text(r, put, ",\"kind\":\"");
  bs_rec_text(r, put, kind);
  bs_rec_text(r, put, "\",\"name\":");
  bs_rec_str(r, put, name);
  bs_rec_text(r, put, ",\"value\":");
}

/* An entry's head in the inputs' block, after a comma when it is not the first. */
static void bs_rec_input_head(bs_run *r, const char *kind, const char *name, u64 n, u64 d) {
  if (r->rec_n) bs_rec_text(r, bs_rec_buf, ",");
  bs_rec_head(r, bs_rec_buf, kind, name, n, d);
}

static void bs_rec_input_end(bs_run *r) {
  bs_rec_text(r, bs_rec_buf, "}");
  r->rec_n++;
  r->rec_whole = r->rec_in_len;
}

/* The value of port `i` at `at` of the run's memory, as its type's JSON. A value that does not write ends
 * the record (it says so): a log with a hole replays as another run. */
static void bs_rec_written(bs_run *r, const char *kind, const char *name, const void *desc, u32 at) {
  u32 mark = r->rec_in_len, n = r->rec_n;
  bs_arena a;
  int rc;
  char err[120];
  if (!r->rec_on || r->rec_dead) return;
  bs_rec_input_head(r, kind, name, r->rec_at, bs_rec_den(r));
  bs_arena_init(&a, r);
  err[0] = 0;
  rc = bj_write((const bh_desc *)desc, r->x.mem, r->x.mem_len, at, BJ_MAX_DEPTH, bs_arena_take, &a, bs_rec_bufsink,
                r, err, sizeof err, NULL);
  bs_arena_free(&a);
  if (rc != BJ_OK) {
    r->rec_in_len = mark;
    r->rec_n = n;
    r->rec_dead = 1;
    bs_say(r, "record", "an input does not write as JSON, so the record is incomplete");
    return;
  }
  bs_rec_input_end(r);
}

static void bs_rec_port_value(bs_run *r, u32 i, u32 at, const char *kind) {
  bs_rec_written(r, kind, r->prog->ports[i].name, r->prog->ports[i].desc, at);
}

/* The instant about to run takes the value set at target `i`. */
static void bs_rec_target(bs_run *r, u32 i) {
  const bs_tcfg *c = &r->prog->targets[i];
  bs_rec_written(r, "target", c->name, c->desc, bs_ts(r, i)->q);
}

/* The instant about to run takes the value set at param `i`: read from its table slot at the value in
 * force then, written as wb_base's number text, the form wb-run's record writes a param in. */
static void bs_rec_param(bs_run *r, u32 i) {
  const bs_qcfg *q = &r->prog->params[i];
  char num[40];
  double v;
  if (!r->rec_on || r->rec_dead) return;
  v = q->mem == 0u ? bs_rdf64(r, q->table_at) : (double)(int32_t)bs_rd32(r->x.mem, q->table_at);
  bs_rec_input_head(r, "param", q->name, r->rec_at, bs_rec_den(r));
  bj_f64_text(num, v);
  bs_rec_text(r, bs_rec_buf, num);
  bs_rec_input_end(r);
}

/* A step is about to take the event at `at` of port `i`. */
static void bs_rec_event(bs_run *r, u32 i, u32 at) {
  u32 k;
  /* an outcome was logged when the host answered, stamped then (`bs_rec_save`) */
  for (k = 0; k < r->prog->nreqs; k++)
    if (r->prog->reqs[k].answer == i) return;
  bs_rec_port_value(r, i, at, "event");
}

/* A step is about to read value input `i`, which holds a value the last step did not read. */
static void bs_rec_value(bs_run *r, u32 i) { bs_rec_port_value(r, i, bs_cps(r, i)->q, "value"); }

/* The wall clock the step reads moved: `host.date` says what it reads at this instant ([host.date-log]). */
static void bs_rec_wall(bs_run *r, i64 ms) {
  char b[40];
  int n;
  if (!r->rec_on || r->rec_dead) return;
  bs_rec_input_head(r, "value", "host.date", r->rec_at, bs_rec_den(r));
  bs_rec_text(r, bs_rec_buf, "{\"epochMs\":\"");
  n = snprintf(b, sizeof b, "%lld", (long long)(r->wall_origin + ms));
  bs_rec_buf(r, b, (size_t)n);
  n = snprintf(b, sizeof b, "\",\"offsetMinutes\":%d}", (int)r->wall_off);
  bs_rec_buf(r, b, (size_t)n);
  bs_rec_input_end(r);
}

/* The kept values `open` restored (`host.store`, [host.persist]): every field the store was read for and
 * the value of each that it held and that read, `applied` a bit for each of the Program's kept fields. */
static void bs_rec_store(bs_run *r, u32 applied) {
  const bs_prog *pg = r->prog;
  bj_member m[BS_MAX_KEPT];
  bs_arena a;
  u32 i, nm = 0, mark = r->rec_in_len, n = r->rec_n;
  int rc;
  if (!r->rec_on || r->rec_dead) return;
  for (i = 0; i < pg->nkept; i++)
    if (applied & (1u << i)) {
      m[nm].name = pg->kept[i].name;
      m[nm].node = pg->kept[i].node;
      nm++;
    }
  bs_rec_input_head(r, "value", "host.store", 0u, 1u);
  bs_rec_text(r, bs_rec_buf, "{\"kept\":");
  bs_arena_init(&a, r);
  rc = bj_doc_write((const bh_desc *)pg->sdesc, r->x.mem, r->x.mem_len, pg->state_home, m, nm, NULL, 0, BJ_MAX_DEPTH,
                    bs_arena_take, &a, bs_rec_bufsink, r);
  bs_arena_free(&a);
  if (rc != BJ_OK) {
    r->rec_in_len = mark;
    r->rec_n = n;
    r->rec_dead = 1;
    bs_say(r, "record", "the kept values do not write as JSON, so the record is incomplete");
    return;
  }
  bs_rec_text(r, bs_rec_buf, ",\"read\":[");
  for (i = 0; i < pg->nkept; i++) {
    if (i) bs_rec_text(r, bs_rec_buf, ",");
    bs_rec_str(r, bs_rec_buf, pg->kept[i].name);
  }
  bs_rec_text(r, bs_rec_buf, "]}");
  bs_rec_input_end(r);
  r->rec_from = r->rec_n; /* the kept values are no step's */
}

/* ---- the outcomes of saves ---- */

#define BS_SAVED_ENTRY 72u /* a hash's 64 digits, the block its bytes are copied to, their length */

static int bs_rec_saved_known(const bs_run *r, const char *hex) {
  u32 i;
  for (i = 0; i < r->rec_nsaved; i++)
    if (memcmp(r->x.mem + r->rec_saved + i * BS_SAVED_ENTRY, hex, 64) == 0) return 1;
  return 0;
}

/* The sha256 of `n` bytes as 64 digits and a NUL. */
static void bs_rec_digest(const uint8_t *bytes, u32 n, char hex[65]) {
  static const char dig[] = "0123456789abcdef";
  uint8_t h[32];
  bh_sha sha;
  u32 i;
  bh_sha_init(&sha);
  bh_sha_update(&sha, bytes, n);
  bh_sha_final(&sha, h);
  for (i = 0; i < 32u; i++) {
    hex[2u * i] = dig[h[i] >> 4];
    hex[2u * i + 1u] = dig[h[i] & 15u];
  }
  hex[64] = 0;
}

/* Keeps `n` bytes (a `Save`'s file, a picture's pixels, an encoded file) for `close` to write, once for each hash:
 * a copy (holding the Program's own block would hold its spare room too, and a Program that goes on writing it
 * would copy it whole). `hex` is their digest. Answers 0, ending the record, when the bytes are more than a
 * record may carry. */
static int bs_rec_hold_bytes(bs_run *r, const uint8_t *bytes, u32 n, const char hex[65]) {
  Cx *x = &r->x;
  const bs_prog *pg = r->prog;
  u32 copy, at;
  if (bs_rec_saved_known(r, hex)) return 1;
  if (!bs_blob_known(r, hex)) { /* a file given and saved is one blob */
    if (n > BS_BLOB_CAP || r->blob_bytes + r->rec_saved_bytes + (u64)n > BS_RECORD_BLOB_CAP) {
      r->rec_dead = 1;
      bs_say(r, "record", "a file or picture the run made passes the cap of a record's blobs, so the record is incomplete");
      return 0;
    }
    r->rec_saved_bytes += (u64)n;
  }
  if (r->rec_nsaved == r->rec_csaved) {
    u32 cap = r->rec_csaved ? r->rec_csaved * 2u : 8u, grown = pg->alloc_raw(x, cap * BS_SAVED_ENTRY);
    if (r->rec_nsaved) memcpy(x->mem + grown, x->mem + r->rec_saved, r->rec_nsaved * BS_SAVED_ENTRY);
    if (r->rec_saved) pg->free_raw(x, r->rec_saved, r->rec_csaved * BS_SAVED_ENTRY);
    r->rec_saved = grown;
    r->rec_csaved = cap;
  }
  copy = pg->alloc_raw(x, n ? n : 1u);
  if (n) memcpy(x->mem + copy, bytes, n);
  at = r->rec_saved + r->rec_nsaved * BS_SAVED_ENTRY;
  memcpy(x->mem + at, hex, 64);
  memcpy(x->mem + at + 64u, &copy, 4);
  memcpy(x->mem + at + 68u, &n, 4);
  r->rec_nsaved++;
  return 1;
}

/* The digests a picture's outcome has just made, so that writing it does not hash its pixels again (a 12 MP
 * picture is 48 MB). Local to one answer; a later write (a late outcome, `close`) makes them again. */
typedef struct bs_dg {
  u32 p[3];
  char hex[3][65];
  u32 n;
} bs_dg;

/* The digest of the `Bytes` block at `p` (none, or one outside the memory, is no bytes), from `dg` if it has it. */
static const char *bs_rec_block_digest(const bs_run *r, bs_dg *dg, u32 p, char *own) {
  const uint8_t *bytes;
  u32 n, i;
  if (dg)
    for (i = 0; i < dg->n; i++)
      if (dg->p[i] == p) return dg->hex[i];
  n = bs_str_bytes(r, p, &bytes);
  if (dg && dg->n < 3u) {
    bs_rec_digest(bytes, n, dg->hex[dg->n]);
    dg->p[dg->n] = p;
    return dg->hex[dg->n++];
  }
  bs_rec_digest(bytes, n, own);
  return own;
}

/* Keeps the file of the `Save` at `item`. */
static int bs_rec_hold(bs_run *r, const bs_req *q, u32 item) {
  const uint8_t *bytes;
  char hex[65];
  u32 n = bs_str_bytes(r, bs_u32(r, item + q->bytes_off), &bytes);
  bs_rec_digest(bytes, n, hex);
  return bs_rec_hold_bytes(r, bytes, n, hex);
}

/* A signed number of `w` bytes at `at` of the run's memory (a record's field). */
static void bs_rec_int(bs_run *r, bs_rput put, u32 at, u32 w) {
  char b[24];
  int n = snprintf(b, sizeof b, "%lld", (long long)bs_rdn(r, at, w));
  put(r, b, (size_t)n);
}

/* `{"height":<h>,"rgba":"<hash>","width":<w>}`, a `Picture` whose width lies at `base + q->pw_off`. */
static void bs_rec_picture(bs_run *r, bs_rput put, const bs_req *q, u32 base, bs_dg *dg) {
  char own[65];
  bs_rec_text(r, put, "{\"height\":");
  bs_rec_int(r, put, base + q->ph_off, q->ph_w);
  bs_rec_text(r, put, ",\"rgba\":");
  bs_rec_str(r, put, bs_rec_block_digest(r, dg, bs_u32(r, base + q->rgba_off), own));
  bs_rec_text(r, put, ",\"width\":");
  bs_rec_int(r, put, base + q->pw_off, q->pw_w);
  bs_rec_text(r, put, "}");
}

/* `{"request":<the request>`, as wb-run's log writes one (a `Save`'s `{"bytes":"<hash>","media":..,"name":..}`, a
 * `Decode`'s blob and `fit`, an `Encode`'s picture, format and quality), the case's brace left open. */
static void bs_rec_request(bs_run *r, bs_rput put, const bs_req *q, u32 item, bs_dg *dg) {
  const uint8_t *s;
  char hex[65];
  u32 n;
  if (q->kind == BS_REQ_DECODE) {
    n = bs_str_bytes(r, bs_u32(r, item + q->hash_off), &s);
    bs_rec_text(r, put, "{\"request\":{\"blob\":{\"hash\":");
    bs_rec_strn(r, put, (const char *)s, n);
    bs_rec_text(r, put, ",\"size\":\"");
    bs_rec_int(r, put, item + q->size_off, q->size_w);
    bs_rec_text(r, put, "\"},\"fit\":");
    bs_rec_int(r, put, item + q->fit_off, q->fit_w);
    bs_rec_text(r, put, "}");
    return;
  }
  if (q->kind == BS_REQ_ENCODE) {
    bs_rec_text(r, put, "{\"request\":{\"format\":");
    bs_rec_str(r, put, bs_rdn(r, item + q->fmt_off, q->fmt_w) == 1 ? "jpeg" : "png");
    bs_rec_text(r, put, ",\"picture\":");
    bs_rec_picture(r, put, q, item, dg);
    bs_rec_text(r, put, ",\"quality\":");
    bs_rec_int(r, put, item + q->q_off, q->q_w);
    bs_rec_text(r, put, "}");
    return;
  }
  n = bs_str_bytes(r, bs_u32(r, item + q->name_off), &s);
  bs_rec_text(r, put, "{\"request\":{\"name\":");
  bs_rec_strn(r, put, (const char *)s, n);
  n = bs_str_bytes(r, bs_u32(r, item + q->media_off), &s);
  bs_rec_text(r, put, ",\"media\":");
  bs_rec_strn(r, put, (const char *)s, n);
  n = bs_str_bytes(r, bs_u32(r, item + q->bytes_off), &s);
  bs_rec_digest(s, n, hex);
  bs_rec_text(r, put, ",\"bytes\":");
  bs_rec_str(r, put, hex);
  bs_rec_text(r, put, "}");
}

/* The entry of the outcome written at `slot` of its outcome input, asked at the instant `asked` (in 1/den
 * seconds): an input of the log a millisecond after it, as wb-run stamps it ([host.outcome]). */
static void bs_rec_outcome(bs_run *r, bs_rput put, const bs_req *q, u32 slot, u64 asked, bs_dg *dg) {
  u32 tag = bs_tagat(r, slot + q->tag_at, q->tag_w);
  u64 den = bs_rec_den(r);
  bs_rec_head(r, put, "event", r->prog->ports[q->answer].name, asked * 1000u + den, den * 1000u);
  if (tag == q->tag_done) {
    char own[65];
    bs_rec_text(r, put, "{\"done\":");
    bs_rec_request(r, put, q, slot + q->req_done, dg);
    if (q->kind == BS_REQ_DECODE) {
      bs_rec_text(r, put, ",\"picture\":");
      bs_rec_picture(r, put, q, slot, dg);
    } else if (q->kind == BS_REQ_ENCODE) {
      bs_rec_text(r, put, ",\"bytes\":");
      bs_rec_str(r, put, bs_rec_block_digest(r, dg, bs_u32(r, slot + q->done_bytes), own));
    }
  } else if (tag == q->tag_failed) {
    const uint8_t *s;
    u32 n;
    bs_rec_text(r, put, "{\"failed\":");
    bs_rec_request(r, put, q, slot + q->req_failed, dg);
    n = bs_str_bytes(r, bs_u32(r, slot + q->why_failed), &s);
    bs_rec_text(r, put, ",\"why\":");
    bs_rec_strn(r, put, (const char *)s, n);
  } else {
    u32 why = bs_tagat(r, slot + q->why_refused, q->why_refused_w);
    bs_rec_text(r, put, "{\"refused\":");
    bs_rec_request(r, put, q, slot + q->req_refused, dg);
    bs_rec_text(r, put, ",\"why\":");
    bs_rec_str(r, put, why == 1u ? "declined" : why == 2u ? "tooLarge" : why == 3u ? "limited" : "notOffered");
  }
  bs_rec_text(r, put, "}}}");
}

/* The same into the inputs' block: the step that is running, or the next one, lists it. */
static void bs_rec_log_outcome(bs_run *r, const bs_req *q, u32 slot, u64 asked, bs_dg *dg) {
  if (r->rec_n) bs_rec_text(r, bs_rec_buf, ",");
  bs_rec_outcome(r, bs_rec_buf, q, slot, asked, dg);
  r->rec_n++;
  r->rec_whole = r->rec_in_len;
}

/* The host answered the `Save` at `item`, its outcome written at `slot`: the file is kept, and the entry is
 * logged now, or (on a clock under a millisecond) when the outcome is due (`bs_rec_late`). */
static void bs_rec_save(bs_run *r, const bs_req *q, u32 item, u32 slot) {
  if (!r->rec_on || r->rec_dead || !bs_rec_hold(r, q, item)) return;
  if (!bs_late_clock(r)) bs_rec_log_outcome(r, q, slot, r->rec_at, NULL);
}

/* The host answered the `Decode` or `Encode` at `item`, its outcome written at `slot`: the bytes the log names
 * (an `Encode`'s pixels, a decoded picture's pixels, an encoded file) are kept for `close`, once for each hash,
 * and the entry is logged as a `Save`'s is. */
static void bs_rec_pic(bs_run *r, const bs_req *q, u32 item, u32 slot) {
  bs_dg dg;
  u32 blocks[2], i, nb = 0;
  if (!r->rec_on || r->rec_dead) return;
  dg.n = 0;
  if (q->kind == BS_REQ_ENCODE) blocks[nb++] = bs_u32(r, item + q->rgba_off);
  if (bs_tagat(r, slot + q->tag_at, q->tag_w) == q->tag_done)
    blocks[nb++] = bs_u32(r, slot + (q->kind == BS_REQ_DECODE ? q->rgba_off : q->done_bytes));
  for (i = 0; i < nb; i++) {
    char own[65];
    const uint8_t *bytes;
    u32 n = bs_str_bytes(r, blocks[i], &bytes);
    const char *hex = bs_rec_block_digest(r, &dg, blocks[i], own);
    if (!bs_rec_hold_bytes(r, bytes, n, hex)) return;
  }
  if (!bs_late_clock(r)) bs_rec_log_outcome(r, q, slot, r->rec_at, &dg);
}

static const bs_req *bs_rec_req_of(const bs_prog *pg, u32 port) {
  u32 i;
  for (i = 0; i < pg->nreqs; i++)
    if (pg->reqs[i].answer == port) return &pg->reqs[i];
  return NULL;
}

/* A waiting outcome is due, asked at tick `asked` and now written at `slot` of `port`. */
static void bs_rec_late(bs_run *r, u32 port, u32 slot, u64 asked) {
  const bs_req *q = bs_rec_req_of(r->prog, port);
  if (!r->rec_on || r->rec_dead || !q) return;
  bs_rec_log_outcome(r, q, slot, asked * r->prog->period_n, NULL);
}

/* `close`: the outcomes still waiting are inputs of the log too, after all it has. Written straight to the
 * sink: nothing may allocate here. */
static void bs_rec_waiting(bs_run *r) {
  u32 i, n = r->rec_n;
  for (i = 0; i < r->nlate; i++) {
    u32 e = r->late + i * bs_late_stride(r->prog), port;
    u64 asked;
    const bs_req *q;
    memcpy(&asked, r->x.mem + e, 8);
    memcpy(&port, r->x.mem + e + 8u, 4);
    q = bs_rec_req_of(r->prog, port);
    if (!q) continue;
    if (n++) bs_rec_text(r, bs_rec_out, ",");
    bs_rec_outcome(r, bs_rec_out, q, e + BS_LATE_HEAD, asked * r->prog->period_n, NULL);
  }
}

/* ---- the steps ---- */

/* The entry of the step that waits: its instant, its hash if it has one, the inputs it applied (the log's
 * entries from `first`). */
static void bs_rec_entry(bs_run *r) {
  u32 k;
  if (!r->rec_p_has) return;
  r->rec_p_has = 0;
  if (r->rec_steps++) bs_rec_text(r, bs_rec_out, ",");
  bs_rec_text(r, bs_rec_out, "{\"T\":");
  bs_rec_secs(r, bs_rec_out, r->rec_p_at, bs_rec_den(r));
  if (r->rec_p_hashed) {
    bs_rec_text(r, bs_rec_out, ",\"hash\":\"");
    bs_rec_hex(r, bs_rec_out, r->rec_p_hash, 32);
    bs_rec_text(r, bs_rec_out, "\"");
  }
  bs_rec_text(r, bs_rec_out, ",\"inputs\":[");
  for (k = 0; k < r->rec_p_count; k++) {
    if (k) bs_rec_text(r, bs_rec_out, ",");
    bs_rec_num(r, bs_rec_out, (u64)r->rec_p_first + k);
  }
  bs_rec_text(r, bs_rec_out, "]}");
}

/* The step about to run: the instant its inputs are stamped at, and the first of them. The step before it
 * waits for its entry until this step ends (it succeeds, `bs_rec_step`, or traps, `bs_rec_stopped`), so a
 * trapped step's start does not spend the last good step's chance to keep a hash. */
static void bs_rec_begin(bs_run *r) {
  if (!r->rec_on) return;
  r->rec_at = bs_rec_next(r);
}

/* The step ran: the step before it writes its entry now (it has its hash if it was a checkpoint's), then
 * this step waits for its entry. It is hashed when it is the first step or a second after the last one that
 * was (wb-run's checkpoint). */
static void bs_rec_step(bs_run *r) {
  if (!r->rec_on) return;
  bs_rec_entry(r);
  r->rec_p_has = 1;
  r->rec_p_hashed = 0;
  r->rec_p_at = r->rec_at;
  r->rec_p_first = r->rec_from;
  r->rec_p_count = r->rec_n - r->rec_from;
  r->rec_from = r->rec_n;
  r->rec_reached = r->rec_at;
  if (!r->rec_cp_has || r->rec_force || r->rec_at >= r->rec_cp + bs_rec_den(r)) {
    r->rec_force = 0;
    bs_rec_hash_or_die(r, r->rec_p_hash);
    r->rec_p_hashed = 1;
    r->rec_cp_has = 1;
    r->rec_cp = r->rec_at;
  }
}

/* The step trapped (or what it left to do did): the last good step's entry, hashed here, and where the run
 * stopped. A trap leaves the state the trapped step started from intact (the step's result is copied back only
 * when the step succeeds), so it hashes as the last good state, and the record's final step keeps a hash as the
 * page's does (wb-run's replay refuses a sparse record whose final step keeps none). A state that does not hash
 * keeps no hash, as everywhere else in the record. A `memory` trap is this run's buffer's, which no replay has:
 * it is no stop of the run, and the record ends at the last step that committed (the step's own entry when what
 * followed it trapped). */
static void bs_rec_stopped(bs_run *r) {
  if (!r->rec_on) return;
  if (r->trap.kind != WB_TRAP_MEMORY) {
    r->rec_stop_has = 1;
    r->rec_stop = r->rec_at;
  }
  if (r->rec_p_has && !r->rec_p_hashed && bs_rec_hash(r, r->rec_p_hash, 0) == BH_OK) {
    r->rec_p_hashed = 1;
  }
  bs_rec_entry(r);
}

/* ---- the end ---- */

/* `,"blobs":{"<hash>":"` for the first blob, `,"<hash>":"` after it. */
static void bs_rec_blob_head(bs_run *r, const char hash[64], u32 *written) {
  bs_rec_text(r, bs_rec_out, (*written)++ ? ",\"" : ",\"blobs\":{\"");
  bs_rec_out(r, hash, 64u);
  bs_rec_text(r, bs_rec_out, "\":\"");
}

/* `n` bytes (at most 3072, and a multiple of 3 but for a blob's last) as base64. */
static void bs_rec_b64(bs_run *r, const uint8_t *raw, size_t n) {
  static const char dig[] = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
  char b64[4096];
  size_t j, o = 0;
  for (j = 0; j < n; j += 3) {
    u32 v = (u32)raw[j] << 16 | (j + 1 < n ? (u32)raw[j + 1] << 8 : 0u) | (j + 2 < n ? raw[j + 2] : 0u);
    b64[o++] = dig[(v >> 18) & 63u];
    b64[o++] = dig[(v >> 12) & 63u];
    b64[o++] = j + 1 < n ? dig[(v >> 6) & 63u] : '=';
    b64[o++] = j + 2 < n ? dig[v & 63u] : '=';
  }
  bs_rec_out(r, b64, o);
}

/* The blobs the inputs name, hash to base64, checked against the hash by whoever reads the record: the saved
 * files, held since they were saved, then the files given, each read from the host. */
static void bs_rec_blobs(bs_run *r) {
  const wb_host *h = r->host;
  u32 i, written = 0;
  for (i = 0; i < r->rec_nsaved; i++) {
    const uint8_t *e = r->x.mem + r->rec_saved + i * BS_SAVED_ENTRY;
    const uint8_t *bytes;
    u32 copy, n, from;
    memcpy(&copy, e + 64, 4);
    memcpy(&n, e + 68, 4);
    bytes = r->x.mem + copy;
    bs_rec_blob_head(r, (const char *)e, &written);
    for (from = 0; from < n; from += 3072) bs_rec_b64(r, bytes + from, n - from < 3072 ? n - from : 3072);
    bs_rec_text(r, bs_rec_out, "\"");
  }
  for (i = 0; i < r->nblobs; i++) {
    const uint8_t *e = r->x.mem + r->blobs + i * BS_BLOB_ENTRY;
    const uint8_t *in = r->x.mem + r->rec_in;
    u32 k, named = 0;
    char hash[65];
    i64 size, from;
    memcpy(hash, e, 64);
    hash[64] = 0;
    /* only a blob an input names: a file given and never taken is no part of the log */
    for (k = 0; k + 64u <= r->rec_whole; k++)
      if (in[k] == (uint8_t)hash[0] && memcmp(in + k, hash, 64) == 0) {
        named = 1;
        break;
      }
    if (!named || bs_rec_saved_known(r, hash) || !h || !h->blob_read) continue;
    memcpy(&size, e + 64, 8);
    bs_rec_blob_head(r, hash, &written);
    for (from = 0; from < size; from += 3072) {
      uint8_t raw[3072];
      size_t n = (size_t)(size - from < 3072 ? size - from : 3072);
      if (h->blob_read(h->ctx, hash, from, raw, n) != 0) {
        bs_say(r, "record", "a blob could not be read back from the host, so the record is incomplete");
        r->rec_dead = 1;
        return;
      }
      bs_rec_b64(r, raw, n);
    }
    bs_rec_text(r, bs_rec_out, "\"");
  }
  if (written) bs_rec_text(r, bs_rec_out, "}");
}

/* `close` writes what was waiting for the end: the last step's entry (hashed here; a trapped run's last
 * good step was already written at the trap, `bs_rec_stopped`), the inputs, where the run stopped and the
 * instant it reached, and the blobs. The record is whole when this returns. */
static void bs_rec_close(bs_run *r) {
  uint8_t h[32];
  if (!r->rec_on) return;
  r->rec_on = 0;
  if (r->rec_p_has && !r->rec_p_hashed && bs_rec_hash(r, h, 0) == BH_OK) {
    memcpy(r->rec_p_hash, h, 32);
    r->rec_p_hashed = 1;
  }
  bs_rec_entry(r);
  bs_rec_text(r, bs_rec_out, "],\"log\":{\"format\":\"wb-run-log\",\"inputs\":[");
  if (r->rec_whole) bs_rec_out(r, (const char *)r->x.mem + r->rec_in, r->rec_whole);
  bs_rec_waiting(r);
  bs_rec_text(r, bs_rec_out, "],\"program\":");
  bs_rec_str(r, bs_rec_out, r->prog->program);
  bs_rec_text(r, bs_rec_out, ",\"seed\":");
  bs_rec_num(r, bs_rec_out, r->opt.seed);
  bs_rec_text(r, bs_rec_out, "},\"stopped\":");
  if (r->rec_stop_has) bs_rec_secs(r, bs_rec_out, r->rec_stop, bs_rec_den(r));
  else bs_rec_text(r, bs_rec_out, "null");
  bs_rec_text(r, bs_rec_out, ",\"T\":");
  bs_rec_secs(r, bs_rec_out, r->rec_stop_has ? r->rec_stop : r->rec_reached, bs_rec_den(r));
  bs_rec_blobs(r);
  bs_rec_text(r, bs_rec_out, "}\n");
}

/* What the record holds in the run's memory, let go with the rest. */
static void bs_rec_free(bs_run *r) {
  const bs_prog *pg = r->prog;
  u32 i;
  for (i = 0; i < r->rec_nsaved; i++) {
    u32 copy, n, at = r->rec_saved + i * BS_SAVED_ENTRY;
    memcpy(&copy, r->x.mem + at + 64u, 4);
    memcpy(&n, r->x.mem + at + 68u, 4);
    pg->free_raw(&r->x, copy, n ? n : 1u);
  }
  if (r->rec_saved) pg->free_raw(&r->x, r->rec_saved, r->rec_csaved * BS_SAVED_ENTRY);
  r->rec_saved = r->rec_nsaved = 0;
  if (r->rec_in) pg->free_raw(&r->x, r->rec_in, r->rec_in_cap);
  if (r->rec_fr) pg->free_raw(&r->x, r->rec_fr, r->rec_fr_n * (u32)sizeof(bh_frame));
  r->rec_in = r->rec_fr = 0;
}
