/* compose_part.c: a part's side of a composition. src/compose.rs appends this text to the part's unit
 * (after `c/session.c` and the Program's glue), replacing `@P@` with the Program's prefix, so it reaches the
 * run object's own state: the workbench's scheduler (`<w>.c`) calls these and nothing else of the run that
 * the part's header does not declare. Each is `wb-run`'s `Run` call the composed run makes of a part:
 * `next_instant` and `step` (an instant the workbench names), `queued` and `drop_queued` (the overflow
 * policies), `wake_at_zero`, and a slider's live value (bench-lir's `write_params`). */

wb_status @P@_wbx_step(@P@_run *run, uint64_t ms);
int @P@_wbx_due(const @P@_run *run);
void @P@_wbx_wake(@P@_run *run);
int @P@_wbx_trapped(const @P@_run *run);
uint32_t @P@_wbx_queued(const @P@_run *run, uint32_t port, uint32_t sel);
void @P@_wbx_drop(@P@_run *run, uint32_t port, uint32_t sel, uint32_t n);
uint32_t @P@_wbx_cap(const @P@_run *run, uint32_t port, uint32_t sel);
wb_status @P@_wbx_param(@P@_run *run, uint32_t slot, double x);

/* The part steps at the workbench's instant `ms`, in whole milliseconds: Time is that instant and dt the
 * difference from the part's last step (0 on its first), as wb-run's `run_step` makes them. */
wb_status @P@_wbx_step(@P@_run *run, uint64_t ms) {
  bs_run *r;
  if (!run) return WB_BAD_CALL;
  r = &run->bs;
  r->at_set = 1;
  r->at_ms = ms;
  return bs_step(r, NULL);
}

/* Whether the part steps at the next instant: it was given or set something, a value input changed, a slider
 * moved, or records waited past a `max` (wb-run's `woken`, and the instant at 0). */
int @P@_wbx_due(const @P@_run *run) {
  const bs_run *r;
  if (!run) return 0;
  r = &run->bs;
  return !r->trapped && !r->closed && (r->retarget || (r->prog->step.fn && (r->due || bs_wake(r))));
}

void @P@_wbx_wake(@P@_run *run) {
  if (run) run->bs.due = 1;
}

int @P@_wbx_trapped(const @P@_run *run) { return run && run->bs.trapped; }

/* Whether queued record `at` of event input `port` is the one `sel` names (a union's case, else any). */
static int bs_@P@_selects(const bs_run *r, const bs_pcfg *c, const bs_pstate *s, uint32_t at, uint32_t sel) {
  return sel == BS_NONE || bs_tagat(r, s->q + at * c->slot + c->tag_at, c->tag_w) == sel;
}

/* How many records wait on the input (of the case `sel`, when the address names one). */
uint32_t @P@_wbx_queued(const @P@_run *run, uint32_t port, uint32_t sel) {
  const bs_run *r;
  const bs_pcfg *c;
  const bs_pstate *s;
  uint32_t i, n = 0;
  if (!run) return 0;
  r = &run->bs;
  if (r->trapped || r->closed || port >= r->prog->nports) return 0;
  c = &r->prog->ports[port];
  s = bs_cps(r, port);
  for (i = 0; i < s->count; i++)
    if (bs_@P@_selects(r, c, s, i, sel)) n++;
  return n;
}

/* The oldest `n` records waiting on the input (of the case `sel`) are dropped. */
void @P@_wbx_drop(@P@_run *run, uint32_t port, uint32_t sel, uint32_t n) {
  bs_run *r;
  const bs_pcfg *c;
  bs_pstate *s;
  uint32_t i, w = 0;
  if (!run) return;
  r = &run->bs;
  if (r->trapped || r->closed || port >= r->prog->nports) return;
  c = &r->prog->ports[port];
  s = bs_ps(r, port);
  for (i = 0; i < s->count; i++) {
    if (n > 0 && bs_@P@_selects(r, c, s, i, sel)) {
      c->walk(&r->x, s->q + i * c->slot, bs_drop_one);
      n--;
      continue;
    }
    if (w != i) bs_copy(&r->x, s->q + w * c->slot, s->q + i * c->slot, c->slot);
    w++;
  }
  s->count = w;
}

/* What the input takes a step: its `max` or `last`, a case's own limit inside it. */
uint32_t @P@_wbx_cap(const @P@_run *run, uint32_t port, uint32_t sel) {
  const bs_pcfg *c;
  if (!run || port >= run->bs.prog->nports) return 0;
  c = &run->bs.prog->ports[port];
  if (sel != BS_NONE && c->ncases && sel < c->ncases && c->case_max && c->case_max[sel] != BS_NO_LIMIT)
    return c->case_max[sel] < c->limit ? c->case_max[sel] : c->limit;
  return c->limit;
}

/* A slider's live value, in the slot the build gave its param (`bs_@P@_pslots`: the address and whether the
 * bits are an f64 or an i32). The part steps at the next instant, as a moved param wakes a demand Program. */
wb_status @P@_wbx_param(@P@_run *run, uint32_t slot, double x) {
  bs_run *r;
  const bs_pslot *s;
  if (!run || slot >= BS_@P@_NPSLOTS) return WB_BAD_CALL;
  r = &run->bs;
  if (r->trapped || r->closed) return WB_BAD_CALL;
  s = &bs_@P@_pslots[slot];
  if (s->kind == 0u) st_f64(&r->x, s->at, x);
  else if (s->kind == 1u) st_i32(&r->x, s->at, (u32)(int32_t)x);
  r->due = 1;
  return WB_OK;
}
