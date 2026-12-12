/* session.c: the run object, the same for every Program. It is appended to bench-c's unit and followed by
 * the Program's own glue (src/session.rs writes both), because it calls the unit's functions and reads its
 * Cx, run block and constants. Every object here is `static const` or lives in the run object that
 * `open` lays out in the caller's buffer: no global, no allocation, no Rust. A trap is a status.
 *
 * What it does is bench-lir's `Resident` (crates/bench-lir/src/session.rs), written in C: `p` and the
 * state sit in homes in the run's memory, a hook call copies a home into its args area, runs the entry
 * wrapper and takes the state back from the result area, and a value argument the callee borrows gets
 * one count more first (`lend`) because the wrapper drops it again.
 *
 * The glue defines BS_RESULT (the entry wrappers' return type) before this text. */

#define BS_NONE 0xffffffffu

/* One hook's calling convention: where its areas lie and where each argument goes (entry_abi's offsets). */
typedef struct bs_hook {
  BS_RESULT (*fn)(Cx *x, u32 args, u32 result); /* NULL: the Program has no such hook */
  u32 args_at;   /* the args area, an address in the run's memory */
  u32 res_at;    /* the result area */
  u32 given;     /* the argument count written first in the args */
  u32 state_arg; /* the state's offset in the args, BS_NONE when the hook takes none */
  u32 p_arg;     /* p's offset in the args */
  u32 state_inout; /* 1: the state is moved in and comes back in the result area; 0: lent */
  u32 state_res; /* where the new state is in the result area (an inout state) */
  u32 value_res; /* where the hook's own value is in the result area (init: the state, text: the string) */
  u32 time_arg;  /* the Time record's offset in the args, BS_NONE when the hook takes none */
  u32 time_t;    /* its seconds and its dt (f64 each), as offsets in the record */
  u32 time_dt;
  u32 rng_arg;   /* the Rng record's offset in the args, BS_NONE when none */
  u32 rng_res;   /* where the Rng comes back in the result area */
  u32 rng_slot;  /* the u32 slot's offset in the record */
} bs_hook;

enum { BS_CLOCK_NONE = 0, BS_CLOCK_TICK = 1, BS_CLOCK_DEMAND = 2 };

/* A trap site: where in the Bench source (the table is the lowering's `sites`). */
typedef struct bs_site {
  const char *file;
  const char *function;
  u32 line;
  u32 column;
} bs_site;

typedef void (*bs_visit)(Cx *x, u32 p, u32 heap);

/* Everything the Program fixes at export. */
typedef struct bs_prog {
  u32 memory_min;           /* the header's <P>_MEMORY_MIN */
  const uint8_t *snap;      /* the memory after the interpreter opened the session (p written, homes made) */
  u32 snap_at;              /* from here ... */
  u32 snap_len;             /* ... this many bytes (the rest of the used memory is zero) */
  u32 mem_len;              /* the used memory's length then */
  const uint8_t *rb_snap;   /* the run block then: the allocator's state */
  u32 rb_len;
  u32 state_home;
  u32 state_size;
  u32 p_home;
  u32 p_size;
  bs_hook init, step, text;
  void (*walk_state)(Cx *x, u32 at, bs_visit f); /* each counted block the state at `at` holds */
  void (*walk_p)(Cx *x, u32 at, bs_visit f);
  void (*drop)(Cx *x, u32 p, u32 heap);          /* rt_drop */
  u32 text_heap;            /* the heap id of the text's string blocks */
  u32 clock;                /* BS_CLOCK_* */
  u64 period_n;             /* the clock's period in seconds, n / d */
  u64 period_d;
  u64 steps;                /* a call's budgets */
  u64 cells;
  u32 depth;
  const bs_site *sites;     /* the lowering's sites, then one per hook (init, step, text) */
  u32 nsites;
} bs_prog;

typedef struct bs_run {
  Cx x;
  const bs_prog *prog;
  const wb_host *host;
  wb_options opt;
  wb_trap trap;
  u64 tick;       /* how many instants have run */
  double prev_t;  /* the last instant's seconds, for dt */
  u32 rng;
  u32 text_block; /* the string block the last text view reads, held until the next call that runs */
  uint8_t has_state;
  uint8_t trapped;
  uint8_t closed;
  uint8_t due;    /* a demand clock: something was given or set since the last step (ports set it) */
} bs_run;

enum { BS_INIT = 0, BS_STEP = 1, BS_TEXT = 2, BS_CLOSE = 3 };

static const char *const bs_trap_names[] = {"",
                                            "index",
                                            "overflow",
                                            "division-by-zero",
                                            "conversion",
                                            "capacity",
                                            "negative-exponent",
                                            "steps",
                                            "depth",
                                            "cells",
                                            "name-type",
                                            "unset",
                                            "memory",
                                            "internal"};

static void bs_lend_one(Cx *x, u32 p, u32 heap) {
  u32 n = ld_i32(x, p);
  (void)heap;
  if (n != 0) st_i32(x, p, n + 1u); /* an immortal block (count 0) is left alone */
}

/* The drop visitor needs the Program's rt_drop: it reaches it through the Cx's owner (the run object
 * starts with its Cx, so the cast is the run). */
static void bs_drop_one(Cx *x, u32 p, u32 heap) {
  const bs_prog *pg = ((bs_run *)x)->prog;
  pg->drop(x, p, heap);
}

static void bs_copy(Cx *x, u32 to, u32 from, u32 len) { mem_copy(x, to, from, len); }

/* Records where the run stopped: a trap of the Program (the run block's record), or an internal error. */
static void bs_stop(bs_run *r, int has_hook, u32 hook_site) {
  Cx *x = &r->x;
  const bs_prog *pg = r->prog;
  u32 kind = 0;
  u32 site = 0;
  (void)has_hook;
  if (x->mem_len >= RB_AT + RB_TRAP_SITE + 4u) {
    kind = rb_get32(x, RB_TRAP_KIND);
    site = rb_get32(x, RB_TRAP_SITE);
  }
  r->trapped = 1;
  memset(&r->trap, 0, sizeof r->trap);
  if (kind >= 1u && kind <= 12u) {
    /* an allocation no Bench operation asked for is the hook's own (the session's host-allocation site) */
    if (site == 0xfffffffeu) site = hook_site;
    if (site < pg->nsites + 3u) {
      const bs_site *s = &pg->sites[site];
      r->trap.kind = (wb_trap_kind)kind;
      r->trap.name = bs_trap_names[kind];
      r->trap.file = s->file;
      r->trap.line = s->line;
      r->trap.column = s->column;
      r->trap.function = s->function;
      return;
    }
  }
  r->trap.kind = WB_TRAP_INTERNAL;
  r->trap.name = x->why ? x->why : "an internal error";
  r->trap.file = "";
  r->trap.function = "";
}

static u32 bs_hook_site(const bs_prog *pg, int which) { return pg->nsites + (u32)which; }

/* One call that runs the Program: a hook, or (BS_CLOSE) the release of what the run holds. Answers WB_OK
 * or WB_TRAPPED; a trap discards the run. `text` receives the string view for BS_TEXT. */
static wb_status bs_call(bs_run *r, int which, wb_text *text) {
  Cx *x = &r->x;
  const bs_prog *pg = r->prog;
  const bs_hook *h = which == BS_INIT ? &pg->init : which == BS_STEP ? &pg->step : &pg->text;
  if (setjmp(x->fail)) {
    bs_stop(r, which != BS_CLOSE, bs_hook_site(pg, which == BS_CLOSE ? BS_INIT : which));
    return WB_TRAPPED;
  }
  /* what the last text view held is let go of now: a view is valid until the next call that runs */
  if (r->text_block) {
    u32 b = r->text_block;
    r->text_block = 0;
    pg->drop(x, b, pg->text_heap);
  }
  if (which == BS_CLOSE) {
    if (r->has_state) {
      pg->walk_state(x, pg->state_home, bs_drop_one);
      r->has_state = 0;
    }
    pg->walk_p(x, pg->p_home, bs_drop_one);
    return WB_OK;
  }
  /* the counters start over; the allocator's state and the live count stay */
  rb_set64(x, RB_STEPS_LEFT, pg->steps);
  rb_set64(x, RB_CELLS_LEFT, pg->cells);
  rb_set32(x, RB_DEPTH, 0);
  rb_set32(x, RB_PEAK, 0);
  rb_set32(x, RB_DEPTH_LIMIT, pg->depth);
  rb_set32(x, RB_HELD, 0xffffffffu);
  rb_set32(x, RB_TRAP_KIND, 0);
  rb_set32(x, RB_TRAP_SITE, 0);
  rb_set32(x, RB_ALLOC_SITE, 0xffffffffu);
  st_i32(x, h->args_at, h->given);
  if (h->state_arg != BS_NONE) {
    bs_copy(x, h->args_at + h->state_arg, pg->state_home, pg->state_size);
    if (!h->state_inout) pg->walk_state(x, pg->state_home, bs_lend_one);
  }
  bs_copy(x, h->args_at + h->p_arg, pg->p_home, pg->p_size);
  pg->walk_p(x, pg->p_home, bs_lend_one);
  if (h->time_arg != BS_NONE) {
    double t = (double)(r->tick * pg->period_n) / (double)pg->period_d;
    double dt = r->tick == 0 ? 0.0 : t - r->prev_t;
    st_f64(x, (u64)h->args_at + h->time_arg + h->time_t, t);
    st_f64(x, (u64)h->args_at + h->time_arg + h->time_dt, dt);
    r->prev_t = t;
  }
  if (h->rng_arg != BS_NONE) st_i32(x, (u64)h->args_at + h->rng_arg + h->rng_slot, r->rng);
  {
    BS_RESULT done = h->fn(x, h->args_at, h->res_at);
    if (done.s == 2u) {
      bs_stop(r, 1, bs_hook_site(pg, which));
      return WB_TRAPPED;
    }
    if (done.s != 0u) {
      x->why = "a hook ended with a status that is neither done nor a trap";
      bs_stop(r, 1, bs_hook_site(pg, which));
      r->trap.kind = WB_TRAP_INTERNAL;
      r->trap.name = x->why;
      return WB_TRAPPED;
    }
  }
  if (which == BS_INIT) {
    if (r->has_state) pg->walk_state(x, pg->state_home, bs_drop_one);
    bs_copy(x, pg->state_home, h->res_at + h->value_res, pg->state_size);
    r->has_state = 1;
  } else if (which == BS_STEP) {
    bs_copy(x, pg->state_home, h->res_at + h->state_res, pg->state_size);
    if (h->rng_arg != BS_NONE) r->rng = ld_i32(x, (u64)h->res_at + h->rng_res + h->rng_slot);
    r->tick++;
  } else {
    u32 s = ld_i32(x, (u64)h->res_at + h->value_res);
    /* the string stays alive until the next call that runs: its view is the caller's till then */
    r->text_block = s;
    if (text) {
      if (s == 0) {
        text->utf8 = "";
        text->len = 0;
      } else {
        text->utf8 = (const char *)(x->mem + s + 12u);
        text->len = ld_i32(x, (u64)s + 4u);
      }
    }
  }
  return WB_OK;
}

/* The buffer is laid out as: padding to 16, the run object, then the linear memory to the end. The whole
 * memory is cleared (a caller's malloc is not zeroed, and the allocator relies on zero past what it used). */
static wb_status bs_open(const bs_prog *pg, void *buffer, size_t size, const wb_host *host,
                         const wb_options *options, bs_run **out) {
  uintptr_t a;
  size_t pad, head, room;
  bs_run *r;
  Cx *x;
  if (!out) return WB_BAD_CALL;
  *out = NULL;
  if (!buffer) return WB_BAD_CALL;
  a = ((uintptr_t)buffer + 15u) & ~(uintptr_t)15u;
  pad = (size_t)(a - (uintptr_t)buffer);
  head = (sizeof(bs_run) + 15u) & ~(size_t)15u;
  if (size < pg->memory_min || size < pad + head) return WB_TOO_SMALL;
  room = size - pad - head;
  if (room > 0xffffffffu) room = 0xffffffffu;
  if (room < pg->mem_len) return WB_TOO_SMALL;
  r = (bs_run *)a;
  memset(r, 0, sizeof *r);
  r->trap.name = "";
  r->trap.file = "";
  r->trap.function = "";
  x = &r->x;
  x->mem = (uint8_t *)a + head;
  x->mem_limit = (u32)room;
  memset(x->mem, 0, room);
  r->prog = pg;
  r->host = host;
  if (options) r->opt = *options;
  r->rng = r->opt.seed;
  *out = r;
  if (setjmp(x->fail)) {
    bs_stop(r, 1, bs_hook_site(pg, BS_INIT));
    return WB_TRAPPED;
  }
  bench_begin(x, pg->steps, pg->cells, pg->depth);
  memcpy(x->mem + pg->snap_at, pg->snap, pg->snap_len);
  memcpy(x->mem + RB_AT, pg->rb_snap, pg->rb_len);
  x->mem_len = pg->mem_len;
  return bs_call(r, BS_INIT, NULL);
}

/* The next instant of the Program's own clock: a step runs it. WB_IDLE when a demand clock has nothing. */
BFUNC wb_status bs_step(bs_run *r) {
  if (!r || r->trapped || r->closed || !r->prog->step.fn) return WB_BAD_CALL;
  if (r->prog->clock == BS_CLOCK_DEMAND) {
    if (!r->due) return WB_IDLE;
    r->due = 0;
  }
  return bs_call(r, BS_STEP, NULL);
}

BFUNC wb_status bs_text(bs_run *r, wb_text *text) {
  if (!r || !text || r->trapped || r->closed || !r->prog->text.fn) return WB_BAD_CALL;
  return bs_call(r, BS_TEXT, text);
}

static wb_status bs_close(bs_run *r) {
  wb_status s = WB_OK;
  if (!r || r->closed) return WB_BAD_CALL;
  if (!r->trapped) s = bs_call(r, BS_CLOSE, NULL);
  r->closed = 1;
  return s == WB_TRAPPED ? WB_OK : s;
}

/* Whether the run's memory can be read: after a trap or a close it is not the Program's any more. */
BFN int bs_readable(const bs_run *r) { return r && !r->trapped && !r->closed && r->has_state; }

/* A block of `n` bytes at `p`, inside the used memory. */
BFN int bs_block(const bs_run *r, u32 p, u32 n) {
  return p >= BENCH_GUARD && (u64)p + (u64)n <= (u64)r->x.mem_len;
}

BFN u32 bs_u32(const bs_run *r, u32 at) {
  u32 v = 0;
  if (bs_block(r, at, 4)) memcpy(&v, r->x.mem + at, 4);
  return v;
}

/* Live value blocks (the run block's counter): what a leak test reads, never part of the header. */
BFN u32 bs_live(const bs_run *r) { return r ? bs_u32(r, RB_AT + RB_LIVE) : 0; }

/* The readers' loads: `w` bytes (1 to 8) of the run's memory as one unsigned number. The run's memory
 * is in the host's byte order, as bench-c's own loads read it. */
BFN u64 bs_rdu(const uint8_t *m, u32 a, u32 w) {
  u64 v = 0;
  memcpy(&v, m + a, w);
  return v;
}

BFN u32 bs_rd32(const uint8_t *m, u32 a) {
  u32 v;
  memcpy(&v, m + a, 4);
  return v;
}

/* The bytes of the string block `s` (empty for none or for one outside the memory). */
BFN u32 bs_str_bytes(const bs_run *r, u32 s, const uint8_t **bytes) {
  u32 n;
  *bytes = (const uint8_t *)"";
  if (!s || !bs_block(r, s, 12u)) return 0;
  n = bs_u32(r, s + 4u);
  if (!bs_block(r, s + 12u, n)) return 0;
  *bytes = r->x.mem + s + 12u;
  return n;
}

BFN bool bs_str_eq(const bs_run *r, u32 a, u32 b) {
  const uint8_t *pa;
  const uint8_t *pb;
  u32 na = bs_str_bytes(r, a, &pa);
  u32 nb = bs_str_bytes(r, b, &pb);
  return na == nb && memcmp(pa, pb, na) == 0;
}

/* A string block against NUL-terminated UTF-8. */
BFN bool bs_str_eq_c(const bs_run *r, u32 a, const char *c) {
  const uint8_t *pa;
  u32 na = bs_str_bytes(r, a, &pa);
  return c && strlen(c) == na && memcmp(pa, c, na) == 0;
}
