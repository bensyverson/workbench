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

#include <setjmp.h>
#include <stdio.h>
#include <stdlib.h>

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
  u32 wall_arg;  /* the WallTime record's offset in the args, BS_NONE when the hook takes none */
  u32 wall_epoch; /* its epochMs (an i64) and its offsetMinutes as offsets in the record */
  u32 wall_off;
  u32 wall_off_w; /* the width of offsetMinutes in bytes */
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

struct bs_run;

/* What a port keeps in the run: the kinds of port that hold something between calls. */
enum { BS_P_EVENT = 1, BS_P_LAST = 2, BS_P_VALUE = 3, BS_P_OUT = 4 };

/* One port's fixed facts (generated from its type and the layout), in the order the step takes them. */
typedef struct bs_pcfg {
  u32 kind;      /* BS_P_* */
  u32 stride;    /* one record in a list, or the value in the args, in bytes */
  u32 slot;      /* bytes a queued record or a held value takes (the stride, at least 1, aligned to 8) */
  u32 arg;       /* where in the step's args the port's value lies (a list: where its pointer does) */
  u32 items_at;  /* a list's first item, from the block */
  u32 res;       /* an event output: where its list pointer comes back in the result area */
  u32 limit;     /* event input: `max` a step; `last`: how many are kept */
  u32 ncases;    /* an event input of a union: its number of cases, else 0 */
  const u32 *case_max; /* each case's own limit a step, BS_NO_LIMIT for none */
  u32 tag_at;    /* the union tag's place in a record, and its width in bytes */
  u32 tag_w;
  u32 list_heap; /* the heap of the list type (what drops it) */
  const uint8_t *dflt; /* a value input's default as bytes (NULL: it has none) */
  void (*walk)(Cx *x, u32 at, bs_visit f);              /* the counted blocks one record or value holds */
  int (*eq)(const struct bs_run *r, u32 a, u32 b);      /* two held values equal (a value input) */
  const char *name;  /* the port's name, as the record logs an input of it */
  const void *desc;  /* the table of its item's type (c/hash.h), which writes its values as JSON for the record */
} bs_pcfg;

/* What a port holds in the run object. */
typedef struct bs_pstate {
  u32 q; /* event input: the queue's block; value input: the held value's */
  /* One word, and no port is two of these kinds: a value input's copy of what the last step read; an event
   * output's list the last step pushed; an event input's queue capacity in records (grown past BS_QUEUE_CAP
   * as a backlog outgrows it, the run object's 16 bytes per port in the header's estimate allowing no more). */
  union {
    u32 q2;
    u32 qcap;
  };
  u32 count;   /* event input: records queued */
  uint8_t has; /* value input: a value was set */
  uint8_t has_read;
  uint8_t reread; /* value input: a new init has read none of it, so it wakes the step, unlogged */
} bs_pstate;

/* A `persist` field of the state: its name in the store, its node in the state's descriptor and a walker of
 * the counted blocks it holds (from the state's own address). */
typedef struct bs_kept {
  const char *name;
  u32 node;
  u32 lo; /* where the field's own bytes lie in the state: from lo up to hi */
  u32 hi;
  void (*walk)(Cx *x, u32 at, bs_visit f);
} bs_kept;

/* A request the Program pushes on an event output and the host performs (`Save`): where the record's
 * fields lie, and the outcome union's cases that answer it ([host.effect]). */
typedef struct bs_req {
  u32 port;      /* the event output, among the ports that hold something */
  u32 answer;    /* the event input its outcome goes to */
  u32 name_off;  /* a Save's name, media and bytes in a record */
  u32 media_off;
  u32 bytes_off;
  u32 req_size;  /* the request record's bytes */
  u32 tag_at;    /* the outcome union's tag and its width */
  u32 tag_w;
  u32 tag_done;  /* the tag of each case */
  u32 tag_refused;
  u32 tag_failed;
  u32 req_done;  /* where the request lies in each case, and the why of the two that carry one */
  u32 req_refused;
  u32 req_failed;
  u32 why_refused; /* a Refusal member, tag_w-wide like any enum: its width */
  u32 why_refused_w;
  u32 why_failed;  /* a String */
  u32 kind;        /* BS_REQ_SAVE, BS_REQ_DECODE or BS_REQ_ENCODE (name_off, media_off and bytes_off are a Save's) */
  u32 hash_off;    /* a Decode's blob: where its hash (a String) lies in the request */
  u32 fit_off, fit_w;
  /* a Picture's width, height and rgba (a block): in a Decode's done case, in an Encode's request */
  u32 pw_off, pw_w, ph_off, ph_w, rgba_off;
  u32 fmt_off, fmt_w, q_off, q_w; /* an Encode's format and quality */
  u32 done_bytes;                 /* an Encode's done case: where its bytes (a block) lie */
  u32 size_off, size_w;           /* a Decode's blob: where its size lies in the request, and how wide */
} bs_req;

enum { BS_REQ_SAVE = 0, BS_REQ_DECODE = 1, BS_REQ_ENCODE = 2 };

/* A function the export added beside the hooks: its entry wrapper, its areas and where its two arguments go. */
typedef struct bs_fnc {
  BS_RESULT (*fn)(Cx *x, u32 args, u32 result); /* NULL: none */
  u32 args_at;
  u32 res_at;
  u32 a0;
  u32 a1;
} bs_fnc;

/* A place a person adjusts (`<p>_adjust_<control>`): where the record names it, the table of its value, the
 * block that holds the value set, and the function that writes it into p. */
typedef struct bs_tcfg {
  const char *name;
  const void *desc;
  u32 slot;   /* bytes of the held value's block */
  u32 stride; /* the value in the args */
  void (*walk)(Cx *x, u32 at, bs_visit f);
  bs_fnc set; /* (p, value) -> p */
} bs_tcfg;

typedef struct bs_tstate {
  u32 q;         /* the value last set */
  uint8_t dirty; /* set since the last instant: the next one logs it */
} bs_tstate;

/* One top-level param a person adjusts: its `let` name (the record logs it under it), the param table
 * slot the step reads the live value from, the builder's value slot `<p>_builder` reads (0 when the
 * builder holds no reference to it), and whether the value is an f64 or an i32. */
typedef struct bs_qcfg {
  const char *name;
  u32 table_at;
  u32 builder_at;
  uint8_t mem; /* 0: f64, 1: i32 */
} bs_qcfg;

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
  const bs_pcfg *ports;     /* the ports that hold something, in step order */
  u32 nports;
  u32 run_size;             /* the glue's run object: bs_run, then one bs_pstate per port */
  u32 ps_at;                /* where the bs_pstate array lies in it */
  u32 (*alloc)(Cx *x, u32 size);                 /* rt_alloc: a counted block */
  u32 (*alloc_raw)(Cx *x, u32 size);             /* rt_alloc_raw: a block that is no value */
  void (*free_raw)(Cx *x, u32 p, u32 size);
  const char *program;      /* the Program's name: its key in the host's store */
  const bs_kept *kept;      /* the state's `persist` fields */
  u32 nkept;
  const void *sdesc;        /* the state's descriptor table (c/hash.h): the record hashes with it, kept values read by it */
  const bs_req *reqs;       /* the requests the Program pushes */
  u32 nreqs;
  const bs_tcfg *targets;   /* the places a person adjusts */
  u32 ntargets;
  u32 ts_at;                /* where the bs_tstate array lies in the run object */
  bs_fnc carry;             /* (new state, old state) -> new state with `keep` and `persist` of the old */
  const bs_qcfg *params;    /* the top-level params a person adjusts (a Program with a `step`) */
  u32 nparams;
  const char *params_json;  /* every top-level param's build value, as wb-run's `params` object */
} bs_prog;

typedef struct bs_run {
  Cx x;
  const bs_prog *prog;
  const wb_host *host;
  struct { /* what open keeps of the caller's `wb_options` (`buffer_zeroed` is read once, at open) */
    uint32_t seed;
    wb_sink record;
    void *record_ctx;
    wb_note note;
    void *note_ctx;
  } opt;
  wb_trap trap;
  u64 tick;       /* how many instants have run */
  double prev_t;  /* the last instant's seconds, for dt */
  u32 rng;
  u32 text_block; /* the string block the last text view reads, held until the next call that runs */
  uint8_t has_state;
  uint8_t trapped;
  uint8_t closed;
  uint8_t due;    /* a demand clock: something was given or set since the last step (ports set it) */
  uint8_t at_set; /* a composition gives the instant (`at_ms`) instead of the Program's own clock */
  u64 at_ms;
  uint8_t retarget; /* something was adjusted since the last instant */
  uint8_t stepped;  /* a step has run (an instant that only took an adjust is none) */
  uint8_t rec_force; /* the instant took an adjust: the record keeps its hash */
  /* the wall clock ([host.date-log]): what the caller's `now` reads at T = 0, and the zone */
  uint8_t has_now;
  uint8_t wall_has;
  wb_WallTime now; /* the step's argument, held while it runs */
  i64 wall_origin;
  i32 wall_off;
  /* the store ([host.persist]): read for these fields, what was last offered (canonical JSON) and the
   * document as the host last held it, each a raw block of the run's memory */
  uint8_t kept_read;
  uint8_t said_over;
  u32 held, held_len;
  u32 doc, doc_len;
  /* the blobs the run was given: a raw array of (64 hex digits, size), each hash once ([host.blob-cap]) */
  u32 blobs, nblobs, cblobs;
  u64 blob_bytes;
  /* the record (record.c): the inputs' text so far, the step that waits for its entry, the hash frames */
  uint8_t rec_on, rec_dead, rec_p_has, rec_p_hashed, rec_cp_has, rec_stop_has;
  u32 rec_in, rec_in_len, rec_in_cap, rec_fr, rec_fr_n;
  u32 rec_n, rec_from, rec_steps, rec_p_first, rec_p_count; /* rec_from: the first entry no step has listed */
  u32 rec_whole; /* the inputs' text up to the last whole entry */
  /* the saved files the record names: a raw array of (64 hex digits, a copy of the bytes, their length), each
   * hash once, held until close */
  u32 rec_saved, rec_nsaved, rec_csaved;
  u64 rec_saved_bytes;
  /* outcomes that are not due yet, on a tick under a millisecond: a raw array of `clate` entries, in the order
   * answered */
  u32 late, nlate, clate;
  u32 padj; /* bit i: param i was adjusted since the last instant, which logs it (at most 32: it sits in the
             * padding before rec_at, so the run object keeps its size) */
  u64 rec_at, rec_p_at, rec_cp, rec_reached, rec_stop;
  uint8_t rec_p_hash[32];
} bs_run;

enum { BS_INIT = 0, BS_STEP = 1, BS_TEXT = 2, BS_CLOSE = 3 };

/* THE RECORD (record.c, appended after this file): where this file calls it. `open` starts it after `init`
 * (and before the kept values are read), a step begins and ends it (an input it applies is logged where it is
 * taken from its port or the clock; a `Save`'s outcome where the host answers it), `close` finishes it before
 * anything is let go. */
static wb_status bs_rec_open(bs_run *r);
static void bs_rec_begin(bs_run *r);
static void bs_rec_step(bs_run *r);
static void bs_rec_stopped(bs_run *r);
static void bs_rec_event(bs_run *r, u32 port, u32 at);
static void bs_rec_save(bs_run *r, const bs_req *q, u32 item, u32 slot);
static void bs_rec_pic(bs_run *r, const bs_req *q, u32 item, u32 slot);
static void bs_rec_late(bs_run *r, u32 port, u32 slot, u64 asked);
static void bs_rec_value(bs_run *r, u32 port);
static void bs_rec_target(bs_run *r, u32 i);
static void bs_rec_param(bs_run *r, u32 i);
static void bs_rec_wall(bs_run *r, i64 ms);
static void bs_rec_store(bs_run *r, u32 applied);
static void bs_rec_close(bs_run *r);
static void bs_rec_free(bs_run *r);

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

/* ---- ports: event queues, held values and event outputs ----
 * An event input is a queue of records in memory form (a raw block of BS_QUEUE_CAP slots; a `last` port
 * keeps `limit` and one to spare); a give writes a record straight into the next slot by layout, its text
 * copied into counted blocks of the run. A step takes what the port's `max` and a case's own limit allow
 * (wb-run's `deliverable`), builds the list the step takes (a counted block the wrapper drops again, the
 * records' blocks moving into it) and shifts the rest down. A value input holds its value in memory form
 * and a copy of what the last step read, for the demand clock's wake test. */

#ifndef BS_QUEUE_CAP
#define BS_QUEUE_CAP 256u
#endif
#define BS_NO_LIMIT 0xffffffffu

BFN bs_pstate *bs_ps(bs_run *r, u32 i) { return (bs_pstate *)((uint8_t *)r + r->prog->ps_at) + i; }
BFN bs_tstate *bs_ts(bs_run *r, u32 i) { return (bs_tstate *)((uint8_t *)r + r->prog->ts_at) + i; }
BFN const bs_pstate *bs_cps(const bs_run *r, u32 i) {
  return (const bs_pstate *)((const uint8_t *)r + r->prog->ps_at) + i;
}

BFN u32 bs_qcap(const bs_pcfg *c) { return c->kind == BS_P_LAST ? c->limit + 1u : BS_QUEUE_CAP; }

BFN int bs_block(const bs_run *r, u32 p, u32 n);
BFN int bs_readable(const bs_run *r);
BFN u64 bs_rdu(const uint8_t *m, u32 a, u32 w);

/* A union's tag at `a` of `w` bytes (0 outside the memory). */
BFN u32 bs_tagat(const bs_run *r, u32 a, u32 w) { return bs_block(r, a, w) ? (u32)bs_rdu(r->x.mem, a, w) : 0u; }

/* Whether `s` is UTF-8 as Bench reads text: no overlong form, no surrogate, nothing past U+10FFFF. */
BFN int bs_utf8(const char *s) {
  const uint8_t *p = (const uint8_t *)s;
  while (*p) {
    uint8_t c = *p;
    u32 n, cp;
    if (c < 0x80u) {
      p++;
      continue;
    }
    if (c >= 0xc2u && c <= 0xdfu) {
      n = 1;
      cp = c & 0x1fu;
    } else if (c >= 0xe0u && c <= 0xefu) {
      n = 2;
      cp = c & 0x0fu;
    } else if (c >= 0xf0u && c <= 0xf4u) {
      n = 3;
      cp = c & 0x07u;
    } else {
      return 0;
    }
    for (u32 k = 1; k <= n; k++) {
      if ((p[k] & 0xc0u) != 0x80u) return 0;
      cp = (cp << 6) | (p[k] & 0x3fu);
    }
    if ((n == 2 && cp < 0x800u) || (n == 3 && (cp < 0x10000u || cp > 0x10ffffu)) ||
        (cp >= 0xd800u && cp <= 0xdfffu))
      return 0;
    p += n + 1u;
  }
  return 1;
}

BFN int bs_scalar_value(u32 c) { return c <= 0x10ffffu && !(c >= 0xd800u && c <= 0xdfffu); }

/* A new string block holding `s` (valid UTF-8): [count][byte length][code points] then the bytes. */
BFN u32 bs_str_new(bs_run *r, const char *s) {
  Cx *x = &r->x;
  u32 n = (u32)strlen(s), i, chars = 0, p;
  for (i = 0; i < n; i++)
    if (((uint8_t)s[i] & 0xc0u) != 0x80u) chars++;
  p = r->prog->alloc(x, 12u + n);
  st_i32(x, p + 4u, n);
  st_i32(x, p + 8u, chars);
  if (n) {
    chk(x, A(p, 12u), n);
    memcpy(x->mem + p + 12u, s, n);
  }
  return p;
}

/* A number of `w` bytes (1, 2, 4 or 8) written as the memory format has it. */
BFN void bs_wru(Cx *x, u32 at, u64 v, u32 w) {
  switch (w) {
  case 1: st_8(x, at, (u32)v); break;
  case 2: st_16(x, at, (u32)v); break;
  case 4: st_i32(x, at, (u32)v); break;
  default: st_i64(x, at, v); break;
  }
}

BFN void bs_put(Cx *x, u32 at, const void *v, u32 n) {
  chk(x, at, n);
  memcpy(x->mem + at, v, n);
}

BFN int bs_cmp(const bs_run *r, u32 a, u32 b, u32 n) {
  return bs_block(r, a, n) && bs_block(r, b, n) && memcmp(r->x.mem + a, r->x.mem + b, n) == 0;
}

BFN double bs_rdf64(const bs_run *r, u32 a) {
  double v = 0;
  if (bs_block(r, a, 8)) memcpy(&v, r->x.mem + a, 8);
  return v;
}

BFN float bs_rdf32(const bs_run *r, u32 a) {
  float v = 0;
  if (bs_block(r, a, 4)) memcpy(&v, r->x.mem + a, 4);
  return v;
}

/* The blocks of the queues and values, made once `init` has run. */
static wb_status bs_ports_open(bs_run *r) {
  Cx *x = &r->x;
  const bs_prog *pg = r->prog;
  u32 i;
  if (setjmp(x->fail)) {
    bs_stop(r, 1, bs_hook_site(pg, BS_STEP));
    return WB_TRAPPED;
  }
  for (i = 0; i < pg->ntargets; i++) {
    bs_tstate *s = bs_ts(r, i);
    s->q = pg->alloc_raw(x, pg->targets[i].slot);
    mem_fill(x, s->q, 0, pg->targets[i].slot);
  }
  for (i = 0; i < pg->nports; i++) {
    const bs_pcfg *c = &pg->ports[i];
    bs_pstate *s = bs_ps(r, i);
    if (c->kind == BS_P_EVENT || c->kind == BS_P_LAST) {
      s->q = pg->alloc_raw(x, bs_qcap(c) * c->slot);
      s->qcap = bs_qcap(c);
    } else if (c->kind == BS_P_VALUE) {
      s->q = pg->alloc_raw(x, c->slot);
      s->q2 = pg->alloc_raw(x, c->slot);
    }
  }
  return WB_OK;
}

/* The next free slot of an event input's queue, zeroed. WB_REFUSED when the queue is full (nothing is
 * lost: the give is refused and nothing changes). */
BFUNC wb_status bs_slot(bs_run *r, u32 i, u32 *at) {
  const bs_pcfg *c = &r->prog->ports[i];
  bs_pstate *s = bs_ps(r, i);
  if (s->count >= bs_qcap(c)) return WB_REFUSED;
  *at = s->q + s->count * c->slot;
  mem_fill(&r->x, *at, 0, c->slot);
  return WB_OK;
}

/* The next free slot of an event input's queue, grown in the run's memory when it is full: wb-run's queues are
 * unbounded, so an outcome the host answers is never dropped ([host.outcome]). A give's refusal of a full
 * queue (bs_slot) is unchanged, and a `last` port is bounded by design and still refuses. Memory exhaustion
 * is the run's loud `memory` trap. */
BFUNC wb_status bs_slot_grow(bs_run *r, u32 i, u32 *at) {
  const bs_pcfg *c = &r->prog->ports[i];
  bs_pstate *s = bs_ps(r, i);
  u32 cap = s->qcap;
  if (s->count >= cap) {
    if (c->kind == BS_P_LAST) return WB_REFUSED;
    u32 ncap = cap * 2u, block = r->prog->alloc_raw(&r->x, ncap * c->slot);
    memcpy(r->x.mem + block, r->x.mem + s->q, (size_t)cap * c->slot);
    r->prog->free_raw(&r->x, s->q, (size_t)cap * c->slot);
    s->q = block;
    s->qcap = ncap;
    cap = ncap;
  }
  *at = s->q + s->count * c->slot;
  mem_fill(&r->x, *at, 0, c->slot);
  return WB_OK;
}

/* The written slot is a record of the queue. A `last` port keeps its latest `limit`: the oldest is let go. */
BFUNC void bs_commit(bs_run *r, u32 i) {
  const bs_pcfg *c = &r->prog->ports[i];
  bs_pstate *s = bs_ps(r, i);
  s->count++;
  if (c->kind == BS_P_LAST && s->count > c->limit) {
    c->walk(&r->x, s->q, bs_drop_one);
    bs_copy(&r->x, s->q, s->q + c->slot, (s->count - 1u) * c->slot);
    s->count--;
  }
  r->due = 1;
}

/* ---- outcomes on a tick under a millisecond ([host.outcome]) ----
 * An outcome is at least a millisecond after its request, so on a faster clock the next steps do not read it: it
 * waits here, and enters its port's queue at the first step that is a millisecond on (wb-run's stamp), where the
 * record logs it. An entry is the tick that asked (a u64), its port (a u32), 4 spare bytes, then the record. */
#define BS_LATE_HEAD 16u

static int bs_late_clock(const bs_run *r) {
  const bs_prog *pg = r->prog;
  return pg->clock == BS_CLOCK_TICK && !r->at_set && pg->period_n * 1000u < pg->period_d;
}

static u32 bs_late_stride(const bs_prog *pg) {
  u32 i, most = 0;
  for (i = 0; i < pg->nreqs; i++)
    if (pg->ports[pg->reqs[i].answer].slot > most) most = pg->ports[pg->reqs[i].answer].slot;
  return BS_LATE_HEAD + most;
}

/* Where the outcome of a request answered now is written: the next slot of its port's queue, or of the waiting
 * ones. `bs_answer_commit` takes it. */
static wb_status bs_answer_slot(bs_run *r, u32 port, u32 *at) {
  Cx *x = &r->x;
  const bs_prog *pg = r->prog;
  u32 stride, e;
  u64 asked;
  if (!bs_late_clock(r)) return bs_slot_grow(r, port, at);
  stride = bs_late_stride(pg);
  if (r->nlate == r->clate) {
    u32 cap = r->clate ? r->clate * 2u : 4u, grown = pg->alloc_raw(x, cap * stride);
    if (r->nlate) memcpy(x->mem + grown, x->mem + r->late, r->nlate * stride);
    if (r->late) pg->free_raw(x, r->late, r->clate * stride);
    r->late = grown;
    r->clate = cap;
  }
  e = r->late + r->nlate * stride;
  mem_fill(x, e, 0, stride);
  asked = r->tick - 1u; /* the step that asked has been counted */
  memcpy(x->mem + e, &asked, 8);
  memcpy(x->mem + e + 8u, &port, 4);
  *at = e + BS_LATE_HEAD;
  return WB_OK;
}

static void bs_answer_commit(bs_run *r, u32 port) {
  if (bs_late_clock(r)) r->nlate++;
  else bs_commit(r, port);
}

/* A step is about to read its ports: the waiting outcomes that are due enter their queues. */
static void bs_late_in(bs_run *r) {
  Cx *x = &r->x;
  const bs_prog *pg = r->prog;
  u32 stride;
  if (!r->nlate) return;
  stride = bs_late_stride(pg);
  while (r->nlate) {
    u32 e = r->late, port, to;
    u64 asked;
    memcpy(&asked, x->mem + e, 8);
    memcpy(&port, x->mem + e + 8u, 4);
    if ((r->tick - asked) * pg->period_n * 1000u < pg->period_d) break;
    if (bs_slot_grow(r, port, &to) != WB_OK) break; /* never: an outcome port is a `max` one, which grows */
    bs_copy(x, to, e + BS_LATE_HEAD, pg->ports[port].slot);
    bs_rec_late(r, port, to, asked); /* before the commit, which may move the record */
    bs_commit(r, port);
    r->nlate--;
    if (r->nlate) memmove(x->mem + e, x->mem + e + stride, r->nlate * stride);
  }
}

/* A value input's slot to write its new value into: the old value's blocks are let go of. */
BFUNC u32 bs_vslot(bs_run *r, u32 i) {
  const bs_pcfg *c = &r->prog->ports[i];
  bs_pstate *s = bs_ps(r, i);
  if (s->has) c->walk(&r->x, s->q, bs_drop_one);
  s->has = 0;
  mem_fill(&r->x, s->q, 0, c->slot);
  return s->q;
}

BFUNC void bs_vcommit(bs_run *r, u32 i) { bs_ps(r, i)->has = 1; }

/* How many of the queued records a step takes: in order, until the next would pass the total `max` or its
 * own case's limit; that one and every one after it wait (wb-run's `deliverable`). */
static u32 bs_deliverable(const bs_run *r, const bs_pcfg *c, const bs_pstate *s) {
  u32 n = 0, k;
  for (k = 0; k < s->count; k++) {
    if (n >= c->limit) break;
    if (c->ncases) {
      u32 tag = bs_tagat(r, s->q + k * c->slot + c->tag_at, c->tag_w), j, taken = 0;
      if (tag < c->ncases && c->case_max[tag] != BS_NO_LIMIT) {
        for (j = 0; j < k; j++)
          if (bs_tagat(r, s->q + j * c->slot + c->tag_at, c->tag_w) == tag) taken++;
        if (taken >= c->case_max[tag]) break;
      }
    }
    n++;
  }
  return n;
}

/* A demand clock's other reason to step: a value input holds something the last step did not read. */
static int bs_wake(const bs_run *r) {
  u32 i;
  for (i = 0; i < r->prog->nports; i++) {
    const bs_pcfg *c = &r->prog->ports[i];
    const bs_pstate *s = bs_cps(r, i);
    if (c->kind == BS_P_VALUE && s->has && (s->reread || !s->has_read || !c->eq(r, s->q, s->q2))) return 1;
  }
  return 0;
}

/* A value input nothing set and no default gave: the step has nothing to read. */
static int bs_ports_ready(const bs_run *r) {
  u32 i;
  for (i = 0; i < r->prog->nports; i++) {
    const bs_pcfg *c = &r->prog->ports[i];
    if (c->kind == BS_P_VALUE && !bs_cps(r, i)->has && !c->dflt) return 0;
  }
  return 1;
}

/* Writes each port's argument into the step's args. */
static void bs_ports_in(bs_run *r, const bs_hook *h) {
  Cx *x = &r->x;
  const bs_prog *pg = r->prog;
  u32 i;
  for (i = 0; i < pg->nports; i++) {
    const bs_pcfg *c = &pg->ports[i];
    bs_pstate *s = bs_ps(r, i);
    if (c->kind == BS_P_EVENT || c->kind == BS_P_LAST) {
      u32 n = c->kind == BS_P_LAST ? s->count : bs_deliverable(r, c, s), k;
      u32 list;
      for (k = 0; k < n; k++) bs_rec_event(r, i, s->q + k * c->slot);
      list = pg->alloc(x, c->items_at + n * c->stride);
      st_i32(x, A(list, 4u), n);
      st_i32(x, A(list, 8u), n);
      for (k = 0; k < n; k++) bs_copy(x, list + c->items_at + k * c->stride, s->q + k * c->slot, c->stride);
      if (n < s->count) bs_copy(x, s->q, s->q + n * c->slot, (s->count - n) * c->slot);
      s->count -= n;
      st_i32(x, A(h->args_at, c->arg), list);
    } else if (c->kind == BS_P_VALUE) {
      u32 to = h->args_at + c->arg;
      if (s->has) {
        if (!s->has_read || !c->eq(r, s->q, s->q2)) bs_rec_value(r, i);
        bs_copy(x, to, s->q, c->stride);
        c->walk(x, to, bs_lend_one);
        if (s->has_read) c->walk(x, s->q2, bs_drop_one);
        bs_copy(x, s->q2, s->q, c->slot);
        c->walk(x, s->q2, bs_lend_one);
        s->has_read = 1;
        s->reread = 0;
      } else if (c->dflt) {
        chk(x, to, c->stride);
        memcpy(x->mem + to, c->dflt, c->stride);
      }
    } else if (c->kind == BS_P_OUT) {
      u32 list;
      if (s->q2) pg->drop(x, s->q2, c->list_heap);
      s->q2 = 0;
      list = pg->alloc(x, c->items_at);
      st_i32(x, A(list, 4u), 0u);
      st_i32(x, A(list, 8u), 0u);
      st_i32(x, A(h->args_at, c->arg), list);
    }
  }
}

/* After a step that ran: each event output keeps the list the step pushed; records waiting past a `max`
 * make the next instant due (wb-run's `carry`, a millisecond later on a demand clock). */
static void bs_ports_out(bs_run *r, const bs_hook *h) {
  Cx *x = &r->x;
  u32 i;
  for (i = 0; i < r->prog->nports; i++) {
    const bs_pcfg *c = &r->prog->ports[i];
    bs_pstate *s = bs_ps(r, i);
    if (c->kind == BS_P_OUT) s->q2 = ld_i32(x, A(h->res_at, c->res));
    else if (c->kind == BS_P_EVENT && c->limit > 0 && s->count > 0) r->due = 1;
  }
}

/* A step that did not run (nothing was due) leaves its event outputs empty. */
static void bs_ports_clear(bs_run *r) {
  const bs_prog *pg = r->prog;
  u32 i;
  for (i = 0; i < pg->nports; i++) {
    bs_pstate *s = bs_ps(r, i);
    if (pg->ports[i].kind == BS_P_OUT && s->q2) {
      pg->drop(&r->x, s->q2, pg->ports[i].list_heap);
      s->q2 = 0;
    }
  }
}

/* Lets go of everything the ports hold. */
static void bs_ports_close(bs_run *r) {
  Cx *x = &r->x;
  const bs_prog *pg = r->prog;
  u32 i, k;
  if (r->late) {
    u32 stride = bs_late_stride(pg);
    for (i = 0; i < r->nlate; i++) {
      u32 e = r->late + i * stride, port;
      memcpy(&port, x->mem + e + 8u, 4);
      pg->ports[port].walk(x, e + BS_LATE_HEAD, bs_drop_one);
    }
    pg->free_raw(x, r->late, r->clate * stride);
    r->late = r->nlate = r->clate = 0;
  }
  for (i = 0; i < pg->nports; i++) {
    const bs_pcfg *c = &pg->ports[i];
    bs_pstate *s = bs_ps(r, i);
    if (c->kind == BS_P_EVENT || c->kind == BS_P_LAST) {
      for (k = 0; k < s->count; k++) c->walk(x, s->q + k * c->slot, bs_drop_one);
      if (s->q) pg->free_raw(x, s->q, s->qcap * c->slot);
    } else if (c->kind == BS_P_VALUE) {
      if (s->has) c->walk(x, s->q, bs_drop_one);
      if (s->has_read) c->walk(x, s->q2, bs_drop_one);
      if (s->q) pg->free_raw(x, s->q, c->slot);
      if (s->q2) pg->free_raw(x, s->q2, c->slot);
    } else if (c->kind == BS_P_OUT && s->q2) {
      pg->drop(x, s->q2, c->list_heap);
    }
    memset(s, 0, sizeof *s);
  }
}

static void bs_host_close(bs_run *r);

/* ---- the wall clock ([host.date], [host.date-log]) ---- */

/* Whole milliseconds of the instant `k` ticks in: floor(k * n / d seconds * 1000), exact. */
BFN u64 bs_ms(const bs_prog *pg, u64 k) { return pg->period_d ? (k * pg->period_n * 1000u) / pg->period_d : 0u; }

/* What the caller's clock reads at the instant that is `ms` into the run. The first reading is the clock at
 * T = 0 (the reading less T); a later one replaces it only when it is more than a second from what that
 * implies, or its zone moved, as wb-run's `observe_wall` logs it. A step reads the held clock plus T, so a
 * clock that runs slow or fast by less than a second changes nothing the Program sees. */
static void bs_wall_see(bs_run *r, i64 ms) {
  const wb_WallTime *n = &r->now;
  if (r->wall_has && n->offsetMinutes == r->wall_off) {
    i64 drift = n->epochMs - (r->wall_origin + ms);
    if (drift >= -1000 && drift <= 1000) return;
  }
  r->wall_has = 1;
  r->wall_origin = n->epochMs - ms;
  r->wall_off = n->offsetMinutes;
  bs_rec_wall(r, ms);
}

/* A call's counters start over; the allocator's state and the live count stay. */
static void bs_counters(bs_run *r) {
  Cx *x = &r->x;
  const bs_prog *pg = r->prog;
  rb_set64(x, RB_STEPS_LEFT, pg->steps);
  rb_set64(x, RB_CELLS_LEFT, pg->cells);
  rb_set32(x, RB_DEPTH, 0);
  rb_set32(x, RB_PEAK, 0);
  rb_set32(x, RB_DEPTH_LIMIT, pg->depth);
  rb_set32(x, RB_HELD, 0xffffffffu);
  rb_set32(x, RB_TRAP_KIND, 0);
  rb_set32(x, RB_TRAP_SITE, 0);
  rb_set32(x, RB_ALLOC_SITE, 0xffffffffu);
}

/* What the last text view held is let go of: a view is valid until the next call that runs. */
static void bs_text_drop(bs_run *r) {
  if (r->text_block) {
    u32 b = r->text_block;
    r->text_block = 0;
    r->prog->drop(&r->x, b, r->prog->text_heap);
  }
}

/* One call that runs the Program: a hook, or (BS_CLOSE) the release of what the run holds. Answers WB_OK
 * or WB_TRAPPED; a trap discards the run. `text` receives the string view for BS_TEXT. */
static wb_status bs_call(bs_run *r, int which, wb_text *text) {
  Cx *x = &r->x;
  const bs_prog *pg = r->prog;
  const bs_hook *h;
  if (setjmp(x->fail)) {
    bs_stop(r, which != BS_CLOSE, bs_hook_site(pg, which == BS_CLOSE ? BS_INIT : which));
    return WB_TRAPPED;
  }
  /* set after setjmp: gcc warns of a local set before it that a longjmp might clobber */
  h = which == BS_INIT ? &pg->init : which == BS_STEP ? &pg->step : &pg->text;
  bs_text_drop(r);
  if (which == BS_CLOSE) {
    bs_ports_close(r);
    {
      u32 i;
      for (i = 0; i < pg->ntargets; i++) {
        bs_tstate *s = bs_ts(r, i);
        if (!s->q) continue;
        pg->targets[i].walk(x, s->q, bs_drop_one);
        pg->free_raw(x, s->q, pg->targets[i].slot);
        s->q = 0;
      }
    }
    bs_host_close(r);
    if (r->has_state) {
      pg->walk_state(x, pg->state_home, bs_drop_one);
      r->has_state = 0;
    }
    pg->walk_p(x, pg->p_home, bs_drop_one);
    return WB_OK;
  }
  bs_counters(r);
  st_i32(x, h->args_at, h->given);
  if (h->state_arg != BS_NONE) {
    bs_copy(x, h->args_at + h->state_arg, pg->state_home, pg->state_size);
    if (!h->state_inout) pg->walk_state(x, pg->state_home, bs_lend_one);
  }
  bs_copy(x, h->args_at + h->p_arg, pg->p_home, pg->p_size);
  pg->walk_p(x, pg->p_home, bs_lend_one);
  if (which == BS_STEP) {
    bs_rec_begin(r);
    bs_late_in(r); /* before the clock is logged: a due outcome's stamp is not after this instant */
  }
  if (h->time_arg != BS_NONE) {
    /* a demand clock's first instant is one period in: it has none at 0 (wb-run) */
    u64 k = r->tick + (pg->clock == BS_CLOCK_DEMAND ? 1u : 0u);
    double t = r->at_set ? (double)r->at_ms / 1000.0 : (double)(k * pg->period_n) / (double)pg->period_d;
    double dt = r->stepped ? t - r->prev_t : 0.0;
    r->stepped = 1;
    st_f64(x, (u64)h->args_at + h->time_arg + h->time_t, t);
    st_f64(x, (u64)h->args_at + h->time_arg + h->time_dt, dt);
    r->prev_t = t;
  }
  if (h->rng_arg != BS_NONE) st_i32(x, (u64)h->args_at + h->rng_arg + h->rng_slot, r->rng);
  if (h->wall_arg != BS_NONE) {
    i64 ms = (i64)bs_ms(pg, r->tick + (pg->clock == BS_CLOCK_DEMAND ? 1u : 0u));
    bs_wall_see(r, ms);
    st_i64(x, (u64)h->args_at + h->wall_arg + h->wall_epoch, (u64)(r->wall_origin + ms));
    bs_wru(x, (u64)h->args_at + h->wall_arg + h->wall_off, (u64)(i64)r->wall_off, h->wall_off_w);
  }
  if (which == BS_STEP) bs_ports_in(r, h);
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
    bs_ports_out(r, h);
    bs_rec_step(r);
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

/* ---- the host: blobs, files, kept values and requests (bench/HOST.md) ----
 * Everything the Program asks of the world goes through the run's `host` table, never a global: the unit's
 * link-time blob calls were rewritten to `bs_blob_*`, which find the table through the Cx they are
 * given (the run object starts with its Cx). A NULL table or slot is a capability the place does not offer. */

BFN u32 bs_str_bytes(const bs_run *r, u32 s, const uint8_t **bytes);
BFN u32 bs_u32(const bs_run *r, u32 at);
BFN u32 bs_rd32(const uint8_t *m, u32 a);

/* What the run says that is no failure of a call (N027, N028, a store it could not use). */
BFN void bs_say(const bs_run *r, const char *code, const char *message) {
  if (r->opt.note) r->opt.note(r->opt.note_ctx, code, message);
}

#define BS_BLOB_CAP 134217728ull        /* one blob: 128 MiB, [host.blob-cap] */
#ifndef BS_RECORD_BLOB_CAP              /* a test builds with a small one */
#define BS_RECORD_BLOB_CAP 268435456ull /* all the blobs a record carries: 256 MiB */
#endif
#define BS_BLOB_ENTRY 72u               /* a hash's 64 digits, then its size (an i64) */

/* bench-c's blob reads, as the run answers them: the host table's blob slots. */
BFN i32 bs_blob_size(Cx *x, const uint8_t *hash, u32 len) {
  const bs_run *r = (const bs_run *)x;
  char h[65];
  i64 n;
  if (len != 64u || !r->host || !r->host->blob_size) return -1;
  memcpy(h, hash, 64);
  h[64] = 0;
  n = r->host->blob_size(r->host->ctx, h);
  return (n < 0 || n > 0x7fffffffll) ? -1 : (i32)n;
}

BFN void bs_blob_copy(Cx *x, const uint8_t *hash, u32 len, u32 from, uint8_t *dst, u32 n) {
  const bs_run *r = (const bs_run *)x;
  char h[65];
  if (len != 64u || !r->host || !r->host->blob_read) bench_die(x, "there is no blob under that hash");
  memcpy(h, hash, 64);
  h[64] = 0;
  if (r->host->blob_read(r->host->ctx, h, (int64_t)from, dst, n) != 0) bench_die(x, "the host could not read the blob");
}

BFN int bs_hex64(const char *h) {
  u32 i;
  for (i = 0; i < 64u; i++)
    if (!((h[i] >= '0' && h[i] <= '9') || (h[i] >= 'a' && h[i] <= 'f'))) return 0;
  return h[64] == 0;
}

/* Whether the run was already given the blob with this hash (it is counted once). */
BFN int bs_blob_known(const bs_run *r, const char *hash) {
  u32 i;
  for (i = 0; i < r->nblobs; i++)
    if (memcmp(r->x.mem + r->blobs + i * BS_BLOB_ENTRY, hash, 64) == 0) return 1;
  return 0;
}

/* Whether a file's blob may be played: well formed, held by the host at that size, within the cap of one
 * blob and of all a record carries. Said as N028 when it is the size that refuses it. */
BFN int bs_blob_ok(const bs_run *r, const wb_Blob *b) {
  char msg[200];
  if (!bs_hex64(b->hash) || b->size < 0) return 0;
  if ((u64)b->size > BS_BLOB_CAP) {
    snprintf(msg, sizeof msg,
             "a blob of %lld bytes is over the cap of %llu bytes for one blob; hold a smaller file, or take part of it",
             (long long)b->size, (unsigned long long)BS_BLOB_CAP);
    bs_say(r, "N028", msg);
    return 0;
  }
  if (!r->host || !r->host->blob_size || r->host->blob_size(r->host->ctx, b->hash) != b->size) return 0;
  if (!bs_blob_known(r, b->hash) && r->blob_bytes + (u64)b->size > BS_RECORD_BLOB_CAP) {
    snprintf(msg, sizeof msg,
             "%llu bytes of blobs would be in the record (it holds %llu already), over the cap of %llu bytes for all of a record's blobs",
             (unsigned long long)(r->blob_bytes + (u64)b->size), (unsigned long long)r->blob_bytes,
             (unsigned long long)BS_RECORD_BLOB_CAP);
    bs_say(r, "N028", msg);
    return 0;
  }
  return 1;
}

/* A blob the run now holds: counted in the record's total, once. */
BFN void bs_blob_take(bs_run *r, const wb_Blob *b) {
  Cx *x = &r->x;
  u32 at;
  if (bs_blob_known(r, b->hash)) return;
  if (r->nblobs == r->cblobs) {
    u32 cap = r->cblobs ? r->cblobs * 2u : 8u, grown = r->prog->alloc_raw(x, cap * BS_BLOB_ENTRY);
    if (r->nblobs) memcpy(x->mem + grown, x->mem + r->blobs, r->nblobs * BS_BLOB_ENTRY);
    if (r->blobs) r->prog->free_raw(x, r->blobs, r->cblobs * BS_BLOB_ENTRY);
    r->blobs = grown;
    r->cblobs = cap;
  }
  at = r->blobs + r->nblobs * BS_BLOB_ENTRY;
  memcpy(x->mem + at, b->hash, 64);
  st_i64(x, A(at, 64u), (u64)b->size);
  r->nblobs++;
  r->blob_bytes += (u64)b->size;
}

/* [host.file-control]'s one rule: the media type an extension names ("" for one not known). */
BFN char bs_lc(char c) { return (c >= 'A' && c <= 'Z') ? (char)(c + 32) : c; }

BFN int bs_eq_ci(const char *a, const char *b, size_t n) {
  size_t i;
  for (i = 0; i < n; i++)
    if (bs_lc(a[i]) != bs_lc(b[i])) return 0;
  return 1;
}

BFN const char *bs_media_of(const char *name) {
  const char *dot = strrchr(name, '.');
  const char *e;
  size_t n;
  if (!dot) return "";
  e = dot + 1;
  n = strlen(e);
#define BS_EXT(x, t) \
  if (n == sizeof(x) - 1 && bs_eq_ci(e, x, n)) return t
  BS_EXT("txt", "text/plain");
  BS_EXT("csv", "text/csv");
  BS_EXT("json", "application/json");
  BS_EXT("html", "text/html");
  BS_EXT("htm", "text/html");
  BS_EXT("md", "text/markdown");
  BS_EXT("png", "image/png");
  BS_EXT("jpg", "image/jpeg");
  BS_EXT("jpeg", "image/jpeg");
  BS_EXT("gif", "image/gif");
  BS_EXT("webp", "image/webp");
  BS_EXT("svg", "image/svg+xml");
  BS_EXT("wav", "audio/wav");
  BS_EXT("mp3", "audio/mpeg");
  BS_EXT("mid", "audio/midi");
  BS_EXT("midi", "audio/midi");
  BS_EXT("pdf", "application/pdf");
#undef BS_EXT
  return "";
}

/* The media type a file has: what the place reports, else what its extension names. */
BFN const char *bs_media_for(const char *name, const char *reported) {
  return reported[0] ? reported : bs_media_of(name);
}

/* Whether a `.file` Control with this `accept` list takes a file called `name` of media type `media`
 * (already `bs_media_for`). The export carries the list as consecutive entries, each its length in eight hex
 * digits then its bytes, each already trimmed of whitespace (Rust's `str::trim`, the page's rule in wb-ui), so
 * an entry holds a newline or a backslash; an entry empty after trimming takes no file. The empty list — which
 * takes any file — is carried as the empty string. */
BFN int bs_accepts(const char *accept, const char *name, const char *media) {
  const char *named = bs_media_of(name);
  size_t nl = strlen(name), ml = strlen(media), tl = strlen(named);
  const char *p = accept, *end = accept + strlen(accept);
  if (!accept[0]) return 1;
  while (end - p >= 8) {
    u32 len = 0;
    int k;
    for (k = 0; k < 8; k++) {
      char c = p[k];
      u32 d = (c >= '0' && c <= '9')   ? (u32)(c - '0')
              : (c >= 'a' && c <= 'f') ? (u32)(c - 'a' + 10u)
              : (c >= 'A' && c <= 'F') ? (u32)(c - 'A' + 10u)
                                       : 0xffffffffu;
      if (d == 0xffffffffu) return 0; /* a malformed list takes nothing */
      len = len * 16u + d;
    }
    p += 8;
    if ((size_t)(end - p) < len) return 0; /* a malformed list takes nothing */
    {
      const char *a = p;
      if (len == 0) {
        /* an entry empty after trimming takes no file */
      } else if (a[0] == '.') {
        if (nl >= len && bs_eq_ci(name + nl - len, a, len)) return 1;
      } else if (len >= 2 && a[len - 1] == '*' && a[len - 2] == '/') {
        size_t i = len - 2;
        if ((ml > i && bs_eq_ci(media, a, i) && media[i] == '/') || (tl > i && bs_eq_ci(named, a, i) && named[i] == '/'))
          return 1;
      } else if ((ml == len && bs_eq_ci(media, a, len)) || (tl == len && bs_eq_ci(named, a, len))) {
        return 1;
      }
    }
    p += len;
  }
  return 0;
}

#ifdef BS_KEPT
/* ---- kept values ([host.persist]) ---- */

#define BS_STORE_CAP 65536u /* the document past this is not written: [host.persist-size] */
#define BS_MAX_KEPT 32u

/* The codec's trees live in chunks of the run's own memory, taken as needed and let go of together. */
typedef struct bs_arena {
  bs_run *r;
  u32 at[64];
  u32 size[64];
  u32 n;
  uint8_t *cur;
  size_t left;
  u32 next;
} bs_arena;

static void bs_arena_init(bs_arena *a, bs_run *r) {
  a->r = r;
  a->n = 0;
  a->cur = NULL;
  a->left = 0;
  a->next = 4096u;
}

static void *bs_arena_take(void *ctx, size_t n) {
  bs_arena *a = (bs_arena *)ctx;
  void *p;
  if (a->left < n) {
    u32 size = a->next;
    while ((size_t)size < n + 16u) size *= 2u;
    if (a->n >= 64u) return NULL;
    a->at[a->n] = a->r->prog->alloc_raw(&a->r->x, size);
    a->size[a->n] = size;
    a->cur = a->r->x.mem + a->at[a->n];
    a->left = size;
    a->n++;
    if (a->next < (1u << 22)) a->next *= 2u;
  }
  p = a->cur;
  a->cur += n;
  a->left -= n;
  return p;
}

static void bs_arena_free(bs_arena *a) {
  while (a->n) {
    a->n--;
    a->r->prog->free_raw(&a->r->x, a->at[a->n], a->size[a->n]);
  }
}

/* Where a document's text goes: counted, written into a block, or compared with one. */
typedef struct bs_out {
  u32 len;
  uint8_t *to;       /* NULL: only count */
  const uint8_t *cmp; /* not NULL: compare with these bytes instead (`cmp_len` of them) */
  u32 cmp_len;
  int differs;
} bs_out;

static int bs_out_put(void *ctx, const char *t, size_t n) {
  bs_out *o = (bs_out *)ctx;
  if (o->cmp) {
    if ((u64)o->len + n > o->cmp_len || memcmp(o->cmp + o->len, t, n) != 0) o->differs = 1;
  } else if (o->to) {
    memcpy(o->to + o->len, t, n);
  }
  o->len += (u32)n;
  return 0;
}

static u32 bs_members(const bs_run *r, bj_member *m) {
  u32 i;
  for (i = 0; i < r->prog->nkept; i++) {
    m[i].name = r->prog->kept[i].name;
    m[i].node = r->prog->kept[i].node;
  }
  return r->prog->nkept;
}

/* The kept fields of the state, and `doc`'s other members, written into `o`. */
static int bs_write_doc(bs_run *r, const bj_doc *doc, int drop_unknown, bs_out *o) {
  bs_arena a;
  bj_member m[BS_MAX_KEPT];
  u32 n = bs_members(r, m);
  int rc;
  bs_arena_init(&a, r);
  o->len = 0;
  rc = bj_doc_write((const bh_desc *)r->prog->sdesc, r->x.mem, r->x.mem_len, r->prog->state_home, m, n, doc,
                    drop_unknown, BJ_MAX_DEPTH, bs_arena_take, &a, bs_out_put, o);
  bs_arena_free(&a);
  return rc;
}

#define BS_IMP_DEPTH 4096u

static u32 bs_rget32(bs_run *r, const uint8_t *reg, u32 n, u32 at) {
  u32 v;
  if ((u64)at + 4u > n) bench_die(&r->x, "a kept value points outside what was read");
  memcpy(&v, reg + at, 4);
  return v;
}

/* A counted block of the run copied from the region block at `p` (`size` bytes with its count word). */
static u32 bs_imp_block(bs_run *r, const uint8_t *reg, u32 n, u32 p, u32 size) {
  u32 b;
  if (size < 12u || (u64)p + size > n) bench_die(&r->x, "a kept value points outside what was read");
  b = r->prog->alloc(&r->x, size);
  memcpy(r->x.mem + b + 4u, reg + p + 4u, size - 4u);
  return b;
}

/* The value of node `ni` at `at` in the run, whose inline bytes were copied from the region and whose
 * pointers still name region blocks: each becomes a counted block of the run, with its own pointers made so. */
static void bs_imp(bs_run *r, const bh_desc *d, const uint8_t *reg, u32 rn, u32 ni, u32 at, u32 depth) {
  const bh_node *nd = &d->nodes[ni];
  Cx *x = &r->x;
  u32 where = at + nd->off, i, p, n, b;
  if (depth > BS_IMP_DEPTH) bench_die(x, "a kept value is nested too deep");
  switch (nd->kind) {
    case BH_SEQ:
    case BH_RECORD:
      for (i = 0; i < nd->n; i++) bs_imp(r, d, reg, rn, d->kids[nd->a + i], at, depth + 1u);
      break;
    case BH_OPT:
      if (x->mem[where] & 1u) bs_imp(r, d, reg, rn, nd->a, at, depth + 1u);
      break;
    case BH_UNION: {
      u32 tag = (u32)bs_rdu(x->mem, where, nd->w), list;
      if (tag >= nd->b) bench_die(x, "a kept value holds a union tag that is no case");
      list = d->kids[nd->a + tag];
      for (i = 0; i < d->kids[list]; i++) bs_imp(r, d, reg, rn, d->kids[list + 1u + i], at, depth + 1u);
      break;
    }
    case BH_BOX:
      p = bs_rd32(x->mem, where);
      if (!p) break;
      b = bs_imp_block(r, reg, rn, p, nd->b + d->sizes[nd->a]);
      st_i32(x, where, b);
      bs_imp(r, d, reg, rn, nd->a, b + nd->b, depth + 1u);
      break;
    case BH_STR:
    case BH_BYTES:
      p = bs_rd32(x->mem, where);
      if (!p) break;
      n = bs_rget32(r, reg, rn, p + 4u);
      if (n > rn) bench_die(x, "a kept value points outside what was read");
      b = bs_imp_block(r, reg, rn, p, 12u + n);
      if (nd->kind == BH_BYTES) st_i32(x, A(b, 8u), n);
      st_i32(x, where, b);
      break;
    case BH_LIST:
    case BH_SET:
    case BH_MAP: {
      u32 stride = nd->b, size;
      p = bs_rd32(x->mem, where);
      if (!p) break;
      n = bs_rget32(r, reg, rn, p + 4u);
      if (stride && n > rn / stride) bench_die(x, "a kept value points outside what was read");
      size = nd->n + n * stride;
      b = bs_imp_block(r, reg, rn, p, size);
      st_i32(x, A(b, 8u), n);
      if (nd->kind != BH_LIST) st_i32(x, A(b, 12u), 0u); /* no index: a lookup builds one */
      st_i32(x, where, b);
      for (i = 0; i < n; i++) {
        u32 item = b + nd->n + i * stride;
        if (nd->kind == BH_MAP) {
          bs_imp(r, d, reg, rn, d->kids[nd->a], item, depth + 1u);
          bs_imp(r, d, reg, rn, d->kids[nd->a + 1u], item, depth + 1u);
        } else {
          bs_imp(r, d, reg, rn, nd->a, item, depth + 1u);
        }
      }
      break;
    }
    default:
      break;
  }
}

/* A raw block of the run holding `len` bytes of `from`, made now. */
static u32 bs_hold(bs_run *r, const uint8_t *from, u32 len) {
  u32 at = len ? r->prog->alloc_raw(&r->x, len) : 0u;
  if (len) memcpy(r->x.mem + at, from, len);
  return at;
}

/* The state's kept fields as a document of their own, held as what was last offered. */
static void bs_hold_kept(bs_run *r) {
  bs_out o;
  memset(&o, 0, sizeof o);
  if (bs_write_doc(r, NULL, 0, &o) != BJ_OK) return;
  if (r->held) r->prog->free_raw(&r->x, r->held, r->held_len);
  r->held_len = o.len;
  r->held = o.len ? r->prog->alloc_raw(&r->x, o.len) : 0u;
  o.to = o.len ? r->x.mem + r->held : NULL;
  (void)bs_write_doc(r, NULL, 0, &o);
}

/* [host.persist]: after `init`, the kept values replace the fields' own, before the first instant. */
static void bs_keep_read(bs_run *r) {
  const bs_prog *pg = r->prog;
  const wb_host *h = r->host;
  bs_arena a;
  bj_doc *doc = NULL;
  wb_text json;
  char err[200], msg[360];
  u32 i, applied = 0;
  int rc;
  if (!pg->nkept || !h || !h->store_read) return;
  json.utf8 = "";
  json.len = 0;
  if (h->store_read(h->ctx, pg->program, &json) != 0) {
    bs_say(r, "host.store", "the kept values could not be read, so nothing is kept this visit");
    return;
  }
  bs_arena_init(&a, r);
  err[0] = 0;
  if (json.len == 0)
    rc = bj_doc_empty(bs_arena_take, &a, &doc);
  else
    rc = bj_doc_parse(json.utf8, json.len, BJ_MAX_DEPTH, bs_arena_take, &a, &doc, err, sizeof err, NULL);
  if (rc != BJ_OK || !doc) {
    snprintf(msg, sizeof msg, "the store is no JSON object for this Program (%s), so nothing is kept this visit", err);
    bs_say(r, "host.store", msg);
    bs_arena_free(&a);
    return;
  }
  for (i = 0; i < pg->nkept; i++) {
    const bs_kept *k = &pg->kept[i];
    const bh_desc *d = (const bh_desc *)pg->sdesc;
    uint8_t *reg = NULL;
    u32 rlen = 0;
    err[0] = 0;
    rc = bj_doc_read(d, k->node, k->hi, doc, k->name, BJ_MAX_DEPTH, bs_arena_take, &a, &reg, &rlen, err, sizeof err);
    if (rc != BJ_OK) {
      snprintf(msg, sizeof msg, "the kept value of `%s` is dropped: it is not the field's shape now (%s)", k->name, err);
      bs_say(r, "N027", msg);
      continue;
    }
    if (!reg) continue;
    k->walk(&r->x, pg->state_home, bs_drop_one);
    memcpy(r->x.mem + pg->state_home + k->lo, reg + k->lo, k->hi - k->lo);
    bs_imp(r, d, reg, rlen, k->node, pg->state_home, 0u);
    applied |= 1u << i;
  }
  bs_arena_free(&a);
  r->kept_read = 1;
  bs_rec_store(r, applied);
  r->doc = bs_hold(r, (const uint8_t *)json.utf8, (u32)json.len);
  r->doc_len = (u32)json.len;
  bs_hold_kept(r);
}

/* [host.persist]: after a step, the kept fields as they stand are offered when they differ from what was
 * last offered; the document is written whole unless it passes the cap. */
static wb_status bs_keep_write(bs_run *r) {
  const bs_prog *pg = r->prog;
  const wb_host *h = r->host;
  Cx *x = &r->x;
  bs_out o;
  bs_arena a;
  bj_doc *doc = NULL;
  bj_member m[BS_MAX_KEPT];
  char names[200], msg[300];
  u32 nm, unknown, len, at;
  int dropped = 0;
  if (!pg->nkept || !r->kept_read || !h || !h->store_write) return WB_OK;
  memset(&o, 0, sizeof o);
  o.cmp = r->held ? x->mem + r->held : (const uint8_t *)"";
  o.cmp_len = r->held_len;
  if (bs_write_doc(r, NULL, 0, &o) != BJ_OK) return WB_OK;
  if (!o.differs && o.len == r->held_len) return WB_OK;
  bs_hold_kept(r);
  nm = bs_members(r, m);
  bs_arena_init(&a, r);
  if (r->doc_len)
    (void)bj_doc_parse((const char *)x->mem + r->doc, r->doc_len, BJ_MAX_DEPTH, bs_arena_take, &a, &doc, NULL, 0, NULL);
  else
    (void)bj_doc_empty(bs_arena_take, &a, &doc);
  names[0] = 0;
  unknown = doc ? bj_doc_unknown(doc, m, nm, names, sizeof names) : 0u;
  memset(&o, 0, sizeof o);
  /* the whole document: what the store held of other fields stays while it fits */
  if (bs_write_doc(r, doc, 0, &o) != BJ_OK) {
    bs_arena_free(&a);
    return WB_NOT_KEPT;
  }
  if (o.len > BS_STORE_CAP && unknown) {
    /* a field the Program no longer keeps is what blocks it: those go, and the person is told */
    if (bs_write_doc(r, doc, 1, &o) == BJ_OK && o.len <= BS_STORE_CAP) {
      dropped = 1;
    }
  }
  if (o.len > BS_STORE_CAP) {
    bs_arena_free(&a);
    if (!r->said_over) {
      snprintf(msg, sizeof msg, "the kept values are %u bytes of JSON, past the cap of %u: they are not written", (unsigned)o.len, (unsigned)BS_STORE_CAP);
      bs_say(r, "host.store", msg);
      r->said_over = 1;
    }
    return WB_NOT_KEPT;
  }
  len = o.len;
  at = len ? pg->alloc_raw(x, len) : 0u;
  o.to = len ? x->mem + at : NULL;
  (void)bs_write_doc(r, doc, dropped, &o);
  bs_arena_free(&a);
  if (h->store_write(h->ctx, pg->program, (const char *)(len ? x->mem + at : (const uint8_t *)""), len) != 0) {
    if (len) pg->free_raw(x, at, len);
    bs_say(r, "host.store", "the store refused the kept values; they are offered again at the next change");
    return WB_NOT_KEPT;
  }
  if (dropped) {
    snprintf(msg, sizeof msg, "dropped %s: the Program no longer keeps them", names);
    bs_say(r, "host.store", msg);
  }
  r->said_over = 0;
  if (r->doc) pg->free_raw(x, r->doc, r->doc_len);
  r->doc = at;
  r->doc_len = len;
  return WB_OK;
}

/* `open`'s last step: an out of memory in the read is the run's trap, at `init`. */
static wb_status bs_keep_open(bs_run *r) {
  Cx *x = &r->x;
  if (setjmp(x->fail)) {
    bs_stop(r, 1, bs_hook_site(r->prog, BS_INIT));
    return WB_TRAPPED;
  }
  bs_keep_read(r);
  return WB_OK;
}
#endif /* BS_KEPT */

/* ---- requests ([host.effect]): what a step pushed is performed after it commits, in order ---- */

/* `[host.save]`: a name with an extension and no folder or control character. */
static int bs_save_name_ok(const uint8_t *s, u32 n) {
  u32 i, dot = n;
  for (i = 0; i < n; i++) {
    if (s[i] == '/' || s[i] == '\\' || s[i] < 0x20u || s[i] == 0x7fu) return 0;
    if (s[i] == 0xc2u && i + 1u < n && s[i + 1u] >= 0x80u && s[i + 1u] <= 0x9fu) return 0;
    if (s[i] == '.') dot = i;
  }
  return dot != n && dot != 0u && dot + 1u != n;
}

/* Appends `v` as Rust writes it in a Debug escape: `\u{...}`, the fewest lowercase hex digits. Returns the
 * offset past it. */
static u32 bs_hexu(uint8_t *m, u32 k, u32 v) {
  char d[7];
  u32 n = 0;
  m[k++] = '\\';
  m[k++] = 'u';
  m[k++] = '{';
  do {
    d[n++] = "0123456789abcdef"[v & 0xfu];
    v >>= 4;
  } while (v);
  while (n) m[k++] = d[--n];
  m[k++] = '}';
  return k;
}

/* Appends `s` (nl bytes, UTF-8) at offset k of `m` as Rust's Debug writes a str's characters: `\"`, `\\`,
 * `\n`, `\r`, `\t`, the C1 controls as `\u{...}`, and everything else as written. Past ASCII passes through:
 * Rust's printability table is not carried here, so a name a place rejects for a non-ASCII character alone
 * would word its reason differently (the rejection itself agrees). Returns the offset past. The block holds
 * nl * 8 + 96 bytes at least. */
static u32 bs_dbg_name(uint8_t *m, u32 k, const uint8_t *s, u32 n) {
  u32 i = 0;
  while (i < n) {
    uint8_t c = s[i];
    if (c < 0x80u) {
      if (c == '"' || c == '\\') {
        m[k++] = '\\';
        m[k++] = c;
      } else if (c == '\n') {
        m[k++] = '\\';
        m[k++] = 'n';
      } else if (c == '\r') {
        m[k++] = '\\';
        m[k++] = 'r';
      } else if (c == '\t') {
        m[k++] = '\\';
        m[k++] = 't';
      } else if (c < 0x20u || c == 0x7fu) {
        k = bs_hexu(m, k, c);
      } else {
        m[k++] = c;
      }
      i++;
    } else if (c == 0xc2u && i + 1u < n && s[i + 1u] >= 0x80u && s[i + 1u] <= 0x9fu) {
      k = bs_hexu(m, k, 0x80u + (s[i + 1u] - 0x80u));
      i += 2;
    } else {
      m[k++] = c;
      i++;
    }
  }
  return k;
}

/* The answer to one `Save` at `item` of its port, queued on the outcome input as the next step reads it. */
static void bs_save_one(bs_run *r, const bs_req *q, u32 item) {
  Cx *x = &r->x;
  const bs_prog *pg = r->prog;
  const uint8_t *name, *media, *bytes;
  u32 nl = bs_str_bytes(r, bs_u32(r, item + q->name_off), &name);
  u32 ml = bs_str_bytes(r, bs_u32(r, item + q->media_off), &media);
  u32 bl = bs_str_bytes(r, bs_u32(r, item + q->bytes_off), &bytes);
  wb_outcome o = WB_NOT_OFFERED;
  char why[200];
  int named = 0; /* the name itself is the reason, in wb-core's words, not the host's */
  u32 at, tag;
  why[0] = 0;
  /* a Bytes is a list of u8: its count is at +4 and its bytes from +12, as a string's are */
  if (r->host && r->host->save) {
    if (!bs_save_name_ok(name, nl)) {
      named = 1;
      o = WB_FAILED;
    } else {
      u32 tmp = pg->alloc_raw(x, nl + 1u + ml + 1u);
      memcpy(x->mem + tmp, name, nl);
      x->mem[tmp + nl] = 0;
      memcpy(x->mem + tmp + nl + 1u, media, ml);
      x->mem[tmp + nl + 1u + ml] = 0;
      o = r->host->save(r->host->ctx, (const char *)x->mem + tmp, (const char *)x->mem + tmp + nl + 1u, bytes, bl, why,
                        sizeof why);
      pg->free_raw(x, tmp, nl + 1u + ml + 1u);
      why[sizeof why - 1u] = 0;
    }
  }
  if (bs_answer_slot(r, q->answer, &at) != WB_OK) return;
  tag = o == WB_DONE ? q->tag_done : (o == WB_FAILED ? q->tag_failed : q->tag_refused);
  bs_wru(x, A(at, q->tag_at), tag, q->tag_w);
  {
    u32 req = o == WB_DONE ? q->req_done : (o == WB_FAILED ? q->req_failed : q->req_refused);
    bs_copy(x, at + req, item, q->req_size);
    pg->ports[q->port].walk(x, item, bs_lend_one); /* the request's blocks are the outcome's too */
  }
  if (o == WB_FAILED) {
    if (!named) {
      st_i32(x, A(at, q->why_failed), bs_str_new(r, bs_utf8(why) ? why : "the host's reason is not UTF-8"));
    } else {
      /* wb-core's words for the name (session_run/effects.rs's name_problem), the name quoted as Rust's Debug
       * writes it, so a Program that stores the reason hashes the same on every engine. Built in the run's
       * memory: exhaustion is the run's loud `memory` trap. */
      static const char PREFIX[] = "the file name ", SUFFIX[] = " needs an extension and no `/`, `\\` or control character";
      u32 cap = nl * 8u + 96u, blk = pg->alloc_raw(x, cap), k = 0;
      memcpy(x->mem + blk + k, PREFIX, sizeof PREFIX - 1);
      k += (u32)(sizeof PREFIX - 1);
      x->mem[blk + k++] = '"';
      k = bs_dbg_name(x->mem + blk, k, name, nl);
      x->mem[blk + k++] = '"';
      memcpy(x->mem + blk + k, SUFFIX, sizeof SUFFIX - 1);
      k += (u32)(sizeof SUFFIX - 1);
      x->mem[blk + k] = 0;
      st_i32(x, A(at, q->why_failed), bs_str_new(r, (const char *)x->mem + blk));
      pg->free_raw(x, blk, cap);
    }
  } else if (o != WB_DONE) {
    u32 refusal = o == WB_DECLINED ? 1u : (o == WB_TOO_LARGE ? 2u : 0u);
    bs_wru(x, A(at, q->why_refused), refusal, q->why_refused_w);
  }
  bs_rec_save(r, q, item, at); /* before the commit, which may move the record */
  bs_answer_commit(r, q->answer);
}

/* `Decode` and `Encode` ([host.decode]): the host's answer is a malloc'd buffer (a picture's pixels, a file's
 * bytes) that is freed on every path, a trap of the run's memory included. The answer's `Bytes` is a block of
 * the run: [count][length][capacity] then the bytes. */

/* A number of `w` bytes at `at` of the run's memory (a record's field), as an int: signed at 4 or 8 bytes. */
static i64 bs_rdn(const bs_run *r, u32 at, u32 w) {
  u64 v = 0;
  if (!bs_block(r, at, w)) return 0;
  memcpy(&v, r->x.mem + at, w < 8u ? w : 8u);
  if (w == 4u) return (i64)(i32)v;
  return (i64)v;
}

/* Queues the answer to the picture request at `item`. `buf`/`len` is the payload of a `.done` (the pixels of a
 * decode, the file of an encode: malloc'd, freed here), `w` and `h` the decoded picture's size. */
static void bs_pic_answer(bs_run *r, const bs_req *q, u32 item, wb_outcome o, const char *why, uint8_t *buf, size_t len,
                          u32 w, u32 h) {
  Cx *x = &r->x;
  const bs_prog *pg = r->prog;
  u32 at, tag, block = 0;
  if (bs_answer_slot(r, q->answer, &at) != WB_OK) {
    free(buf);
    return;
  }
  if (o == WB_DONE) {
    jmp_buf outer;
    memcpy(&outer, &x->fail, sizeof outer);
    if (setjmp(x->fail)) { /* the run's memory is full: the trap is the run's, the host's buffer is not leaked */
      memcpy(&x->fail, &outer, sizeof outer);
      free(buf);
      longjmp(x->fail, 1);
    }
    block = pg->alloc(x, 12u + (u32)len);
    memcpy(&x->fail, &outer, sizeof outer);
    st_i32(x, block + 4u, (u32)len);
    st_i32(x, block + 8u, (u32)len);
    if (len) {
      chk(x, A(block, 12u), len);
      memcpy(x->mem + block + 12u, buf, len);
    }
  }
  free(buf);
  tag = o == WB_DONE ? q->tag_done : (o == WB_FAILED ? q->tag_failed : q->tag_refused);
  bs_wru(x, A(at, q->tag_at), tag, q->tag_w);
  {
    u32 req = o == WB_DONE ? q->req_done : (o == WB_FAILED ? q->req_failed : q->req_refused);
    bs_copy(x, at + req, item, q->req_size);
    pg->ports[q->port].walk(x, item, bs_lend_one); /* the request's blocks are the outcome's too */
  }
  if (o == WB_DONE && q->kind == BS_REQ_DECODE) {
    bs_wru(x, A(at, q->pw_off), w, q->pw_w);
    bs_wru(x, A(at, q->ph_off), h, q->ph_w);
    st_i32(x, A(at, q->rgba_off), block);
  } else if (o == WB_DONE) {
    st_i32(x, A(at, q->done_bytes), block);
  } else if (o == WB_FAILED) {
    st_i32(x, A(at, q->why_failed), bs_str_new(r, bs_utf8(why) ? why : "the host's reason is not UTF-8"));
  } else {
    u32 refusal = o == WB_DECLINED ? 1u : (o == WB_TOO_LARGE ? 2u : 0u);
    bs_wru(x, A(at, q->why_refused), refusal, q->why_refused_w);
  }
  bs_rec_pic(r, q, item, at); /* before the commit, which may move the record */
  bs_answer_commit(r, q->answer);
}

/* The answer to one `Decode`: the blob read from the host, then its decode slot (a NULL slot is not offered). */
static void bs_decode_one(bs_run *r, const bs_req *q, u32 item) {
  const uint8_t *hash;
  char h[65], why[200];
  uint8_t *file = NULL;
  wb_picture pic;
  wb_outcome o = WB_NOT_OFFERED;
  why[0] = 0;
  memset(&pic, 0, sizeof pic);
  if (r->host && r->host->decode) {
    i64 size = -1, fit = bs_rdn(r, item + q->fit_off, q->fit_w);
    fit = fit < 0 ? 0 : (fit > 0xffffffffll ? 0xffffffffll : fit); /* below 0 asks for no scaling, as 0 does */
    h[0] = 0;
    if (bs_str_bytes(r, bs_u32(r, item + q->hash_off), &hash) == 64u && r->host->blob_size && r->host->blob_read) {
      memcpy(h, hash, 64);
      h[64] = 0;
      size = r->host->blob_size(r->host->ctx, h);
    }
    if (size > (i64)BS_BLOB_CAP) {
      o = WB_TOO_LARGE;
    } else if (size < 0 || !(file = (uint8_t *)malloc((size_t)size + 1u))) {
      snprintf(why, sizeof why, size < 0 ? "the bytes are not held" : "no memory to read the file into");
      o = WB_FAILED;
    } else if (size && r->host->blob_read(r->host->ctx, h, 0, file, (size_t)size) != 0) {
      snprintf(why, sizeof why, "the bytes are not held");
      o = WB_FAILED;
    } else {
      o = r->host->decode(r->host->ctx, file, (size_t)size, (uint32_t)fit, &pic, why, sizeof why);
      why[sizeof why - 1u] = 0;
    }
    free(file);
    if (o == WB_DONE && (!pic.rgba || (u64)pic.width * pic.height * 4u > BS_BLOB_CAP)) {
      free(pic.rgba);
      pic.rgba = NULL;
      o = WB_TOO_LARGE;
    }
  }
  bs_pic_answer(r, q, item, o, why, o == WB_DONE ? pic.rgba : NULL,
                o == WB_DONE ? (size_t)pic.width * pic.height * 4u : 0u, pic.width, pic.height);
}

/* The answer to one `Encode`: the picture's checks as the Rust run makes them, then its encode slot. */
static void bs_encode_one(bs_run *r, const bs_req *q, u32 item) {
  char why[200];
  wb_outcome o = WB_NOT_OFFERED;
  uint8_t *file = NULL;
  size_t flen = 0;
  why[0] = 0;
  if (r->host && r->host->encode) {
    i64 w = bs_rdn(r, item + q->pw_off, q->pw_w), h = bs_rdn(r, item + q->ph_off, q->ph_w);
    u32 rgba = bs_u32(r, item + q->rgba_off);
    u32 n = rgba && bs_block(r, rgba, 12u) ? bs_u32(r, rgba + 4u) : 0u;
    if (w < 1 || h < 1 || w > 0x7fffffffll || h > 0x7fffffffll || (u64)w * (u64)h * 4u != n || !bs_block(r, rgba + 12u, n)) {
      snprintf(why, sizeof why, "`rgba` has %u bytes, and a picture of %lld by %lld has width * height * 4", (unsigned)n, (long long)w,
               (long long)h);
      o = WB_FAILED;
    } else if ((u64)w * (u64)h > 67108864ull) {
      o = WB_TOO_LARGE;
    } else {
      wb_picture pic;
      i64 fmt = bs_rdn(r, item + q->fmt_off, q->fmt_w), quality = bs_rdn(r, item + q->q_off, q->q_w);
      pic.width = (uint32_t)w;
      pic.height = (uint32_t)h;
      pic.rgba = r->x.mem + rgba + 12u;
      o = r->host->encode(r->host->ctx, &pic, fmt == 1 ? WB_PICTURE_JPEG : WB_PICTURE_PNG, (int)quality, &file, &flen, why,
                          sizeof why);
      why[sizeof why - 1u] = 0;
      if (o == WB_DONE && (!file || flen > BS_BLOB_CAP)) {
        free(file);
        file = NULL;
        o = WB_TOO_LARGE;
      }
    }
  }
  bs_pic_answer(r, q, item, o, why, o == WB_DONE ? file : NULL, o == WB_DONE ? flen : 0u, 0u, 0u);
}

static void bs_requests(bs_run *r) {
  u32 i, k, n, list;
  for (i = 0; i < r->prog->nreqs; i++) {
    const bs_req *q = &r->prog->reqs[i];
    const bs_pcfg *c = &r->prog->ports[q->port];
    list = bs_cps(r, q->port)->q2;
    if (!list) continue;
    n = bs_u32(r, list + 4u);
    for (k = 0; k < n; k++) {
      u32 item = list + c->items_at + k * c->stride;
      if (q->kind == BS_REQ_DECODE) bs_decode_one(r, q, item);
      else if (q->kind == BS_REQ_ENCODE) bs_encode_one(r, q, item);
      else bs_save_one(r, q, item);
    }
  }
}

/* What a step that ran leaves to do: perform its requests, then offer its kept values. The instant has
 * committed, so a failure here is not the Program's: WB_NOT_KEPT says the values were not written. */
static wb_status bs_after(bs_run *r) {
  Cx *x = &r->x;
  if (!r->prog->nreqs
#ifdef BS_KEPT
      && !r->prog->nkept
#endif
  )
    return WB_OK;
  if (setjmp(x->fail)) {
    bs_stop(r, 1, bs_hook_site(r->prog, BS_STEP));
    return WB_TRAPPED;
  }
  bs_requests(r);
#ifdef BS_KEPT
  return bs_keep_write(r);
#else
  return WB_OK;
#endif
}

static void bs_host_close(bs_run *r) {
  const bs_prog *pg = r->prog;
  if (r->blobs) pg->free_raw(&r->x, r->blobs, r->cblobs * BS_BLOB_ENTRY);
  if (r->held) pg->free_raw(&r->x, r->held, r->held_len);
  if (r->doc) pg->free_raw(&r->x, r->doc, r->doc_len);
  r->blobs = r->held = r->doc = 0;
  bs_rec_free(r);
}

/* The buffer is laid out as: padding to 16, the run object, then the linear memory to the end. The whole
 * memory is cleared (a caller's malloc is not zeroed, and the allocator relies on zero past what it used),
 * unless the caller promised `buffer_zeroed`: then only the run object is, and the snapshot and `init` write
 * what else they need, so a calloc'd gibibyte stays unmapped past it. */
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
  head = ((size_t)pg->run_size + 15u) & ~(size_t)15u;
  if (size < pg->memory_min || size < pad + head) return WB_TOO_SMALL;
  room = size - pad - head;
  if (room > 0xffffffffu) room = 0xffffffffu;
  if (room < pg->mem_len) return WB_TOO_SMALL;
  r = (bs_run *)a;
  memset(r, 0, pg->run_size);
  r->trap.name = "";
  r->trap.file = "";
  r->trap.function = "";
  x = &r->x;
  x->mem = (uint8_t *)a + head;
  x->mem_limit = (u32)room;
  if (!options || !options->buffer_zeroed) memset(x->mem, 0, room);
  r->prog = pg;
  r->host = host;
  if (options) {
    r->opt.seed = options->seed;
    r->opt.record = options->record;
    r->opt.record_ctx = options->record_ctx;
    r->opt.note = options->note;
    r->opt.note_ctx = options->note_ctx;
  }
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
  {
    wb_status s = bs_call(r, BS_INIT, NULL);
    if (s == WB_OK && (pg->nports || pg->ntargets)) s = bs_ports_open(r);
    if (s == WB_OK) s = bs_rec_open(r);
#ifdef BS_KEPT
    if (s == WB_OK && pg->nkept) s = bs_keep_open(r);
#endif
    return s;
  }
}

/* ---- adjusts ---- */

/* The block the value of target `i` is written into: what it held is let go of. */
BFUNC u32 bs_tslot(bs_run *r, u32 i) {
  const bs_tcfg *c = &r->prog->targets[i];
  bs_tstate *s = bs_ts(r, i);
  c->walk(&r->x, s->q, bs_drop_one);
  mem_fill(&r->x, s->q, 0, c->slot);
  return s->q;
}

/* An added function's two arguments are in place but for their count: runs it. */
static wb_status bs_run_added(bs_run *r, const bs_fnc *f) {
  Cx *x = &r->x;
  BS_RESULT done;
  st_i32(x, f->args_at, 2u);
  done = f->fn(x, f->args_at, f->res_at);
  if (done.s != 0u) {
    if (done.s != 2u) x->why = "an added function ended with a status that is neither done nor a trap";
    bs_stop(r, 1, bs_hook_site(r->prog, BS_INIT));
    return WB_TRAPPED;
  }
  return WB_OK;
}

/* The value of target `i` is in its block: p takes it at once, the run at the next instant. */
BFUNC wb_status bs_adjust(bs_run *r, u32 i) {
  Cx *x = &r->x;
  const bs_prog *pg = r->prog;
  const bs_tcfg *c = &pg->targets[i];
  const bs_fnc *f = &c->set;
  u32 q = bs_ts(r, i)->q;
  bs_counters(r);
  bs_copy(x, f->args_at + f->a0, pg->p_home, pg->p_size);
  pg->walk_p(x, pg->p_home, bs_lend_one);
  bs_copy(x, f->args_at + f->a1, q, c->stride);
  c->walk(x, q, bs_lend_one);
  if (bs_run_added(r, f) != WB_OK) return WB_TRAPPED;
  pg->walk_p(x, pg->p_home, bs_drop_one);
  bs_copy(x, pg->p_home, f->res_at, pg->p_size);
  bs_ts(r, i)->dirty = 1;
  r->retarget = 1;
  return WB_OK;
}

/* The instant about to run takes what was adjusted: each place is logged once, at the value in force. */
static void bs_take_targets(bs_run *r) {
  u32 i;
  bs_rec_begin(r);
  for (i = 0; i < r->prog->ntargets; i++) {
    bs_tstate *s = bs_ts(r, i);
    if (s->dirty) bs_rec_target(r, i);
    s->dirty = 0;
  }
  r->retarget = 0;
  r->rec_force = 1;
}

/* The instant about to run takes the params that were adjusted: each is logged once, at the value in
 * force then (read from its table slot). A param of a Program with a `step` wakes the step, so this runs at
 * a step's instant; the step's own hash is kept at the record's checkpoints, as any step's is. */
static void bs_take_params(bs_run *r) {
  u32 i;
  if (!r->padj) return;
  bs_rec_begin(r);
  for (i = 0; i < r->prog->nparams; i++) {
    if (r->padj & (1u << i)) bs_rec_param(r, i);
  }
  r->padj = 0;
}

/* On demand, the instant that takes an adjust runs `init` again on the new p, carrying `keep` and `persist`
 * fields of the old state; the new state has read none of the held values. A trap leaves the old state. */
static wb_status bs_reinit(bs_run *r) {
  Cx *x = &r->x;
  const bs_prog *pg = r->prog;
  const bs_hook *h;
  u32 i, made;
  if (setjmp(x->fail)) {
    bs_stop(r, 1, bs_hook_site(pg, BS_INIT));
    return WB_TRAPPED;
  }
  h = &pg->init;
  bs_take_targets(r);
  bs_text_drop(r);
  bs_counters(r);
  st_i32(x, h->args_at, h->given);
  bs_copy(x, h->args_at + h->p_arg, pg->p_home, pg->p_size);
  pg->walk_p(x, pg->p_home, bs_lend_one);
  {
    BS_RESULT done = h->fn(x, h->args_at, h->res_at);
    if (done.s != 0u) {
      if (done.s != 2u) x->why = "a hook ended with a status that is neither done nor a trap";
      bs_stop(r, 1, bs_hook_site(pg, BS_INIT));
      return WB_TRAPPED;
    }
  }
  made = h->res_at + h->value_res;
  if (pg->carry.fn) {
    const bs_fnc *f = &pg->carry;
    bs_copy(x, f->args_at + f->a0, made, pg->state_size);
    bs_copy(x, f->args_at + f->a1, pg->state_home, pg->state_size);
    pg->walk_state(x, pg->state_home, bs_lend_one);
    if (bs_run_added(r, f) != WB_OK) return WB_TRAPPED;
    made = f->res_at;
  }
  pg->walk_state(x, pg->state_home, bs_drop_one);
  bs_copy(x, pg->state_home, made, pg->state_size);
  for (i = 0; i < pg->nports; i++) {
    if (pg->ports[i].kind == BS_P_VALUE) bs_ps(r, i)->reread = 1;
  }
  return WB_OK;
}

/* Whether the step would run at the next instant of a demand clock, or always on another. */
static int bs_would_step(const bs_run *r) {
  return r->prog->step.fn && (r->prog->clock != BS_CLOCK_DEMAND || r->due || bs_wake(r));
}

/* The next instant of the Program's own clock: a step runs it. WB_IDLE when a demand clock has nothing. */
BFUNC wb_status bs_step(bs_run *r, const wb_WallTime *now) {
  wb_status s;
  int took;
  if (!r || r->trapped || r->closed || (!r->prog->step.fn && !r->prog->ntargets)) return WB_BAD_CALL;
  if (r->prog->step.fn && r->prog->step.wall_arg != BS_NONE && !now) return WB_BAD_CALL;
  if (r->prog->clock == BS_CLOCK_DEMAND && !r->due && !r->retarget && !bs_wake(r)) {
    bs_ports_clear(r);
    return WB_IDLE;
  }
  if (bs_would_step(r) && !bs_ports_ready(r)) return WB_BAD_CALL;
  took = r->retarget;
  if (r->retarget && r->prog->clock == BS_CLOCK_DEMAND) {
    s = bs_reinit(r);
    if (s != WB_OK) {
      bs_rec_stopped(r);
      return s;
    }
  } else if (r->retarget) {
    bs_take_targets(r);
  }
  if (r->padj) bs_take_params(r);
  if (!bs_would_step(r)) {
    bs_ports_clear(r);
    r->due = 0;
    /* a stepless clocked Program's grid instant that took no adjust is none (wb-run: nothing but a target makes
     * an instant of a Program with no `step`): the grid moves on, nothing is recorded */
    if (took || r->prog->clock == BS_CLOCK_DEMAND) bs_rec_step(r); /* an instant that only took an adjust */
    r->tick++;
    s = bs_after(r);
  } else {
    r->due = 0;
    if (now) r->now = *now;
    s = bs_call(r, BS_STEP, NULL);
    if (s == WB_OK) s = bs_after(r);
  }
  if (s == WB_TRAPPED) bs_rec_stopped(r);
  return s;
}

BFUNC wb_status bs_text(bs_run *r, wb_text *text) {
  if (!r || !text || r->trapped || r->closed || !r->prog->text.fn) return WB_BAD_CALL;
  return bs_call(r, BS_TEXT, text);
}

static wb_status bs_close(bs_run *r) {
  wb_status s = WB_OK;
  if (!r || r->closed) return WB_BAD_CALL;
  bs_rec_close(r);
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
