//! `<w>.c`: the schedule. Its shape is `wb-run`'s `WorkbenchRun` for parts on `.demand` clocks (`instant`,
//! `flush`, `send` and `deliver` in `crates/wb-run/src/workbench/flow.rs`), and each function says which.

use super::emit::{Plan, Read, args_text, open_inputs, params_text, pend_cap, public, sliders_open};
use super::{ComposeError, Ctx, fail};
use std::fmt::Write;
use wb_run::composed::Composed;

type Res<T> = Result<T, ComposeError>;

/// A part's seed: the run's seed mixed with the FNV-1a hash of the part's name (`part_seed`).
fn name_hash(name: &str) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    for b in name.bytes() {
        h ^= u32::from(b);
        h = h.wrapping_mul(0x0100_0193);
    }
    h
}

/// A C condition that holds when `x` is a value the param cannot take (`Run`'s `misfit`: not finite, not whole for
/// a `Param<int>`, or outside its `in:` range).
fn misfit(x: &str, info: &wb_run::ParamInfo) -> String {
    let mut terms = vec![format!("!(({x} - {x}) == 0.0)")];
    if info.int {
        terms.push(format!(
            "{x} < -9223372036854775808.0 || {x} >= 9223372036854775808.0 || {x} != (double)(long long){x}"
        ));
    }
    if let Some((lo, hi)) = info.range {
        terms.push(format!("{x} < {lo:?} || {x} > {hi:?}"));
    }
    terms.join(" || ")
}

/// A `switch` over the parts that runs `body(i, part)` and answers `default` for no part.
fn switch(ctx: &Ctx, var: &str, body: impl Fn(usize, &str) -> String, default: &str) -> String {
    let mut s = format!("  switch ({var}) {{\n");
    for (i, p) in ctx.parts.iter().enumerate() {
        let _ = writeln!(s, "  case {i}u: {}", body(i, &p.name));
    }
    let _ = writeln!(s, "  default: {default}\n  }}");
    s
}

pub(super) fn unit(composed: &Composed, ctx: &Ctx, plan: &Plan) -> Res<String> {
    let w = composed.workbench.as_str();
    let n = ctx.parts.len();
    if n == 0 {
        return fail(format!("the workbench `{w}` has no parts"));
    }
    let nw = plan.wires.len();
    let mut c = String::new();
    let _ = writeln!(
        c,
        "/* {w}.c: the schedule of the workbench `{w}` (src/compose.rs). */\n"
    );
    let _ = writeln!(c, "#include \"{w}.h\"\n#include <string.h>\n");
    for p in &ctx.parts {
        let (prefix, run) = (&p.name, &p.session.header.run_ty);
        let _ = write!(
            c,
            "wb_status {prefix}_wbx_step({run} *run, uint64_t ms);\nint {prefix}_wbx_due(const {run} *run);\nvoid {prefix}_wbx_wake({run} *run);\nuint32_t {prefix}_wbx_queued(const {run} *run, uint32_t port, uint32_t sel);\nvoid {prefix}_wbx_drop({run} *run, uint32_t port, uint32_t sel, uint32_t n);\nuint32_t {prefix}_wbx_cap(const {run} *run, uint32_t port, uint32_t sel);\nwb_status {prefix}_wbx_param({run} *run, uint32_t slot, double x);\n"
        );
    }
    // what a wire carries: the consumer's arguments, kept as typed values
    c.push('\n');
    let mut union_members = String::new();
    for (j, wire) in plan.wires.iter().enumerate() {
        let members: String = wire
            .arg_tys
            .iter()
            .enumerate()
            .map(|(k, ty)| format!(" {ty} a{k};"))
            .collect();
        let none = if wire.arg_tys.is_empty() { " char none;" } else { "" };
        let _ = writeln!(c, "typedef struct {{{members}{none} }} {w}_w{j};");
        let _ = write!(union_members, " {w}_w{j} w{j};");
        if let Some(eq) = &wire.eq {
            let _ = writeln!(
                c,
                "static int {w}_eq{j}(const {w}_w{j} *a, const {w}_w{j} *b) {{\n  (void)a;\n  (void)b;\n  return {eq};\n}}"
            );
        }
    }
    let _ = writeln!(
        c,
        "\n/* a delivery waiting for its consumer: when it is due, which wire (or param wire, from {nw}) and what it carries */\ntypedef struct {{\n  uint64_t at;\n  uint32_t wire;\n  union {{{union_members} double x; }} u;\n}} {w}_pend;\n"
    );
    // the run object
    let _ = writeln!(
        c,
        "struct {w}_run {{\n  wb_options opt;\n  uint8_t ran;\n  uint64_t last_ms;\n  uint8_t stopped[{n}];\n  uint8_t stepped[{n}];\n  uint32_t nq[{n}];"
    );
    for (i, p) in ctx.parts.iter().enumerate() {
        let _ = writeln!(
            c,
            "  {} *r{i};\n  {w}_pend q{i}[{}];",
            p.session.header.run_ty,
            pend_cap(plan, i)
        );
    }
    for (j, wire) in plan.wires.iter().enumerate() {
        if !wire.event {
            let _ = writeln!(c, "  {w}_w{j} last{j};\n  uint8_t has{j};");
        }
    }
    for k in 0..plan.params.len() {
        let _ = writeln!(c, "  double psent{k};\n  uint8_t phas{k};");
    }
    c.push_str("};\n\n");
    let t = |s: &str| s.replace("$W", w);
    // A workbench with no wire and no param wire has nothing to deliver: the delivery machinery
    // (_say, _pq, _push) and the two dispatchers would be static functions no one calls, which
    // -Wall -Wextra warns of, so they are not emitted at all.
    let has_delivery = !plan.wires.is_empty() || !plan.params.is_empty();
    if has_delivery {
        // what wb-run's `Run` answers for a part
        c.push_str(&t("static void $W_say(const $W_run *w, const char *code, const char *message) {\n  if (w->opt.note) w->opt.note(w->opt.note_ctx, code, message);\n}\n\n"));
        let _ = writeln!(c, "static {w}_pend *{w}_pq({w}_run *w, uint32_t to, uint32_t *cap) {{");
        c.push_str(&switch(
            ctx,
            "to",
            |i, _| format!("*cap = {}u; return w->q{i};", pend_cap(plan, i)),
            "*cap = 0; return NULL;",
        ));
        c.push_str("}\n\n");
        // `deliver`: a value wire's newer value at the same stamp replaces its older one, and so does a slider's
        c.push_str(&t("static void $W_push($W_run *w, uint32_t to, const $W_pend *e, int replace) {\n  uint32_t cap, k;\n  $W_pend *q = $W_pq(w, to, &cap);\n  if (!q) return;\n  if (replace)\n    for (k = 0; k < w->nq[to]; k++)\n      if (q[k].wire == e->wire && q[k].at == e->at) {\n        q[k] = *e;\n        return;\n      }\n  if (w->nq[to] < cap) q[w->nq[to]++] = *e;\n  else $W_say(w, \"N012\", \"a delivery found no room and was dropped\");\n}\n\n"));
    }
    for (name, ret, args, call) in [
        ("pstep", "wb_status", ", uint64_t ms", "_wbx_step(w->r{i}, ms)"),
        ("pdue", "int", "", "_wbx_due(w->r{i})"),
    ] {
        let _ = writeln!(c, "static {ret} {w}_{name}({w}_run *w, uint32_t i{args}) {{");
        let default = if ret == "int" {
            "return 0;"
        } else {
            "return WB_BAD_CALL;"
        };
        c.push_str(&switch(
            ctx,
            "i",
            |i, p| format!("return {p}{};", call.replace("{i}", &i.to_string())),
            default,
        ));
        c.push_str("}\n\n");
    }
    // `send`: a part's new records and changed outputs, onto its wires
    for (j, wire) in plan.wires.iter().enumerate() {
        let (prod, cons) = (&ctx.parts[wire.from], &ctx.parts[wire.to]);
        let _ = writeln!(c, "/* wire {j}: {}.out... into {} */", prod.name, cons.name);
        let _ = writeln!(c, "static void {w}_sw{j}({w}_run *w, uint64_t at) {{");
        let setup = format!(
            "    memset(&e, 0, sizeof e);\n    e.at = at;\n    e.wire = {j}u;\n    it = &e.u.w{j};\n    (void)it;\n    (void)s;\n"
        );
        match &wire.read {
            Read::Event { count, at, ty } => {
                let _ = write!(
                    c,
                    "  uint32_t n = {count}(w->r{}), q;\n  for (q = 0; q < n; q++) {{\n    {w}_pend e;\n    {w}_w{j} *it;\n    {ty} s = {at}(w->r{}, q);\n{setup}",
                    wire.from, wire.from
                );
                for l in wire.make.lines() {
                    let _ = writeln!(c, "  {l}");
                }
                let _ = writeln!(c, "    {w}_push(w, {}u, &e, 0);\n  }}\n}}\n", wire.to);
            }
            Read::Value { state, ty, member } => {
                let _ = write!(
                    c,
                    "  {w}_pend e;\n  {w}_w{j} *it;\n  {ty} st = {state}(w->r{});\n  __typeof__(st.{member}) s = st.{member};\n  {}",
                    wire.from,
                    setup.trim_start_matches("    ").replace("\n    ", "\n  ")
                );
                for l in wire.make.lines() {
                    let _ = writeln!(c, "{l}");
                }
                let _ = writeln!(
                    c,
                    "  if (w->has{j} && {w}_eq{j}(&w->last{j}, it)) return;\n  w->last{j} = *it;\n  w->has{j} = 1;\n  {w}_push(w, {}u, &e, 1);\n}}\n",
                    wire.to
                );
            }
        }
    }
    for (k, p) in plan.params.iter().enumerate() {
        let _ = writeln!(
            c,
            "static void {w}_pw{k}({w}_run *w, uint64_t at) {{\n  {} st = {}(w->r{});\n  double x = (double)st.{};\n  {w}_pend e;",
            p.ty, p.state, p.from, p.member
        );
        let _ = writeln!(
            c,
            "  if (w->phas{k} && w->psent{k} == x) return;\n  w->psent{k} = x;\n  w->phas{k} = 1;\n  memset(&e, 0, sizeof e);\n  e.at = at;\n  e.wire = {}u;\n  e.u.x = x;",
            nw + k
        );
        for (r, _) in &p.readers {
            let _ = writeln!(c, "  {w}_push(w, {r}u, &e, 1);");
        }
        c.push_str("}\n\n");
    }
    if has_delivery {
        let _ = writeln!(
            c,
            "/* after part `i` stepped at `t`: its wires, then its param wires; a delayed wire and a param wire deliver a\n * millisecond later */\nstatic void {w}_send({w}_run *w, uint32_t i, uint64_t t) {{\n  (void)t;"
        );
        c.push_str(&switch(
            ctx,
            "i",
            |i, _| {
                let mut s = String::new();
                for (j, wire) in plan.wires.iter().enumerate().filter(|(_, x)| x.from == i) {
                    let _ = write!(s, "{w}_sw{j}(w, {}); ", if wire.delay { "t + 1u" } else { "t" });
                }
                for k in plan
                    .params
                    .iter()
                    .enumerate()
                    .filter(|(_, x)| x.from == i)
                    .map(|(k, _)| k)
                {
                    let _ = write!(s, "{w}_pw{k}(w, t + 1u); ");
                }
                s + "break;"
            },
            "break;",
        ));
        c.push_str("}\n\n");
    }
    // `flush`: what waits for part `i` at `t` is handed over, an overflow policy keeping what one step takes
    for (i, p) in ctx.parts.iter().enumerate() {
        let into: Vec<usize> = (0..nw).filter(|j| plan.wires[*j].to == i).collect();
        let params: Vec<usize> = plan
            .params
            .iter()
            .enumerate()
            .filter(|(_, x)| x.readers.iter().any(|(r, _)| *r == i))
            .map(|(k, _)| k)
            .collect();
        if into.is_empty() && params.is_empty() {
            continue;
        }
        let cap = pend_cap(plan, i);
        let _ = writeln!(
            c,
            "static void {w}_flush{i}({w}_run *w, uint64_t t) {{\n  {w}_pend *q = w->q{i};\n  {w}_pend now[{cap}];\n  uint8_t drop[{cap}];\n  uint32_t n = w->nq[{i}], kept = 0, nn = 0, k;\n  wb_status st;\n  (void)st;\n  if (n == 0) return;\n  for (k = 0; k < n; k++) {{\n    if (q[k].at <= t) now[nn++] = q[k];\n    else q[kept++] = q[k];\n  }}\n  w->nq[{i}] = kept;\n  memset(drop, 0, sizeof drop);"
        );
        for &j in &into {
            let wire = &plan.wires[j];
            let Some(keep_last) = wire.keep_last else { continue };
            let pn = &p.name;
            let _ = write!(
                c,
                "  {{\n    uint32_t mine[{cap}], nm = 0, queued, room, over, z;\n    for (k = 0; k < nn; k++)\n      if (now[k].wire == {j}u) mine[nm++] = k;\n    queued = {pn}_wbx_queued(w->r{i}, {}u, {});\n    room = {pn}_wbx_cap(w->r{i}, {}u, {});\n    over = queued + nm > room ? queued + nm - room : 0;\n    if (over) {{\n",
                wire.port, wire.sel, wire.port, wire.sel
            );
            if keep_last {
                let _ = write!(
                    c,
                    "      uint32_t from_queue = over < queued ? over : queued;\n      {pn}_wbx_drop(w->r{i}, {}u, {}, from_queue);\n      for (z = 0; z < over - from_queue && z < nm; z++) drop[mine[z]] = 1;\n",
                    wire.port, wire.sel
                );
            } else {
                c.push_str("      for (z = 0; z < over && z < nm; z++) drop[mine[nm - 1u - z]] = 1;\n");
            }
            c.push_str("    }\n  }\n");
        }
        let _ = writeln!(
            c,
            "  for (k = 0; k < nn; k++) {{\n    if (drop[k]) continue;\n    switch (now[k].wire) {{"
        );
        for &j in &into {
            let wire = &plan.wires[j];
            let args: String = (0..wire.arg_tys.len()).map(|a| format!(", it->a{a}")).collect();
            let _ = writeln!(
                c,
                "    case {j}u: {{\n      const {w}_w{j} *it = &now[k].u.w{j};\n      (void)it;\n      st = {}(w->r{i}{args});\n      if (st != WB_OK) {w}_say(w, \"N012\", \"a wire's delivery was refused by its consumer\");\n      break;\n    }}",
                wire.func
            );
        }
        for &k in &params {
            for (r, slot) in &plan.params[k].readers {
                if *r == i {
                    let name = &plan.params[k].slider;
                    let Some(info) = p.lang.params.iter().find(|x| x.name == *name) else {
                        return fail(format!("part `{}` reads the slider `{name}` with no param", p.name));
                    };
                    let _ = writeln!(
                        c,
                        "    case {}u:\n      if ({}) {w}_say(w, \"N008\", \"a param wire's value does not fit its slider\");\n      else (void){}_wbx_param(w->r{i}, {slot}u, now[k].u.x);\n      break;",
                        nw + k,
                        misfit("now[k].u.x", info),
                        p.name
                    );
                }
            }
        }
        c.push_str("    default: break;\n    }\n  }\n}\n\n");
    }
    if has_delivery {
        c.push_str(&format!(
            "static void {w}_flush({w}_run *w, uint32_t i, uint64_t t) {{\n  (void)t;\n"
        ));
        c.push_str(&switch(
            ctx,
            "i",
            |i, _| {
                let has = plan.wires.iter().any(|x| x.to == i)
                    || plan.params.iter().any(|x| x.readers.iter().any(|(r, _)| *r == i));
                if has {
                    format!("{w}_flush{i}(w, t); break;")
                } else {
                    "break;".to_string()
                }
            },
            "break;",
        ));
        c.push_str("}\n\n");
    }
    // `instant`
    let order: Vec<String> = composed
        .order
        .iter()
        .filter_map(|o| ctx.parts.iter().position(|p| p.name == *o))
        .map(|i| format!("{i}u"))
        .collect();
    let _ = writeln!(
        c,
        "static const uint32_t {w}_order[{}] = {{ {} }};\n",
        order.len().max(1),
        if order.is_empty() {
            "0u".to_string()
        } else {
            order.join(", ")
        }
    );
    c.push_str(&t("static void $W_instant($W_run *w, uint64_t t) {\n  uint32_t o, i;\n  wb_status s;\n  memset(w->stepped, 0, sizeof w->stepped);\n  for (o = 0; o < "));
    let _ = writeln!(c, "{}u; o++) {{\n    i = {w}_order[o];", order.len());
    // a workbench with no delivery has nothing to flush or send: the two calls are left out with them
    let flush_call = if has_delivery { "$W_flush(w, i, t);\n" } else { "" };
    let send_call = if has_delivery { "$W_send(w, i, t);\n" } else { "" };
    c.push_str(&t("    if (!w->stopped[i]) {\n      "));
    c.push_str(&t(flush_call));
    c.push_str(&t("      if ($W_pdue(w, i)) {\n        s = $W_pstep(w, i, t);\n        if (s == WB_OK) {\n          w->stepped[i] = 1;\n          "));
    c.push_str(&t(send_call));
    c.push_str(&t("        } else {\n          w->stopped[i] = 1;\n        }\n      }\n    }\n    if (w->stopped[i]) w->nq[i] = 0;\n  }\n  w->ran = 1;\n  w->last_ms = t;\n}\n\n"));
    c.push_str(&t("wb_status $W_step($W_run *w) {\n  uint64_t t;\n  uint32_t i;\n  if (!w) return WB_BAD_CALL;\n  t = w->ran ? w->last_ms + 1u : 0u;\n  if (w->ran) {\n    int any = 0;\n    for (i = 0; i < "));
    let _ = writeln!(
        c,
        "{n}u; i++)\n      if (!w->stopped[i] && ({w}_pdue(w, i) || w->nq[i])) any = 1;\n    if (!any) return WB_IDLE;\n  }}\n  {w}_instant(w, t);\n  return WB_OK;\n}}\n"
    );
    // open: the parts in their share of the buffer, then the instant at 0's inputs
    let mins: Vec<String> = ctx
        .parts
        .iter()
        .map(|p| format!("{}u", p.session.header.memory_min))
        .collect();
    let _ = writeln!(
        c,
        "wb_status {w}_open(void *buffer, size_t size, const wb_host *host, const wb_options *options, {w}_run **out) {{"
    );
    let _ = writeln!(c, "  static const size_t mins[{n}] = {{ {} }};", mins.join(", "));
    let _ = writeln!(
        c,
        "  static const uint32_t seeds[{n}] = {{ {} }};",
        ctx.parts
            .iter()
            .map(|p| format!("{}u", name_hash(&p.name)))
            .collect::<Vec<_>>()
            .join(", ")
    );
    c.push_str(&t("  uintptr_t a;\n  size_t pad, head, need = 0, share, i;\n  uint8_t *base;\n  $W_run *w;\n  wb_options o;\n  wb_status s = WB_OK;\n  if (!out) return WB_BAD_CALL;\n  *out = NULL;\n  if (!buffer) return WB_BAD_CALL;\n  a = ((uintptr_t)buffer + 15u) & ~(uintptr_t)15u;\n  pad = (size_t)(a - (uintptr_t)buffer);\n  head = (sizeof($W_run) + 15u) & ~(size_t)15u;\n  for (i = 0; i < "));
    let _ = writeln!(c, "{n}u; i++) need += (mins[i] + 31u) & ~(size_t)15u;");
    c.push_str(&t(
        "  if (size < pad + head + need) return WB_TOO_SMALL;\n  share = ((size - pad - head - need) / ",
    ));
    let _ = writeln!(c, "{n}u) & ~(size_t)15u;");
    c.push_str(&t("  w = ($W_run *)a;\n  memset(w, 0, sizeof *w);\n  if (options) w->opt = *options;\n  base = (uint8_t *)a + head;\n"));
    for (i, p) in ctx.parts.iter().enumerate() {
        let pn = &p.name;
        let _ = writeln!(
            c,
            "  o = w->opt;\n  o.seed = w->opt.seed ^ seeds[{i}];\n  o.record = NULL;\n  o.record_ctx = NULL;\n  {{\n    size_t sz = ((mins[{i}] + 31u) & ~(size_t)15u) + share;\n    s = {pn}_open((void *)base, sz, host, &o, &w->r{i});\n    base += sz;\n  }}\n  if (s != WB_OK) {{"
        );
        for part in ctx.parts.iter().take(i + 1).enumerate().map(|(k, p)| (k, &p.name)) {
            let (k, name) = part;
            let _ = writeln!(c, "    if (w->r{k}) (void){name}_close(w->r{k});");
        }
        c.push_str("    return s;\n  }\n");
    }
    for (i, p) in ctx.parts.iter().enumerate() {
        let _ = writeln!(c, "  {}_wbx_wake(w->r{i});", p.name);
    }
    // a value wire carries its producer's `init` output from the start (the delayed ones too, stamped 0)
    for (j, wire) in plan.wires.iter().enumerate() {
        if !wire.event {
            let _ = writeln!(c, "  {w}_sw{j}(w, 0u);");
        }
    }
    c.push_str("  *out = w;\n  return WB_OK;\n}\n\n");
    c.push_str(&t("wb_status $W_close($W_run *w) {\n  if (!w) return WB_BAD_CALL;\n"));
    for (i, p) in ctx.parts.iter().enumerate() {
        let _ = writeln!(c, "  (void){}_close(w->r{i});", p.name);
    }
    c.push_str("  return WB_OK;\n}\n\n");
    let _ = writeln!(
        c,
        "uint64_t {w}_instant_ms(const {w}_run *run) {{ return run ? run->last_ms : 0u; }}\n"
    );
    for (i, p) in ctx.parts.iter().enumerate() {
        let (pn, rt) = (&p.name, &p.session.header.run_ty);
        let _ = writeln!(
            c,
            "{rt} *{w}_part_{pn}(const {w}_run *run) {{ return run ? run->r{i} : NULL; }}\nbool {w}_stepped_{pn}(const {w}_run *run) {{ return run && run->stepped[{i}]; }}\nbool {w}_stopped_{pn}(const {w}_run *run) {{ return run && run->stopped[{i}]; }}\n"
        );
    }
    for (i, p) in ctx.parts.iter().enumerate() {
        for f in open_inputs(ctx, composed, i) {
            let _ = writeln!(
                c,
                "wb_status {}({}) {{ return run ? {}(run->r{i}{}) : WB_BAD_CALL; }}\n",
                public(w, &p.name, &f.name),
                params_text(&f, &format!("{w}_run")),
                f.name,
                args_text(&f)
            );
        }
    }
    // a slider: `Run::input` refuses what the param cannot take (`misfit`), then each reader part has it live
    for s in sliders_open(composed) {
        let readers: Vec<usize> = s
            .read_by
            .iter()
            .filter_map(|r| ctx.parts.iter().position(|p| p.name == *r))
            .collect();
        let Some(info) = readers
            .first()
            .and_then(|r| ctx.parts[*r].lang.params.iter().find(|p| p.name == s.name))
        else {
            return fail(format!("the slider `{}` is read by no part", s.name));
        };
        let _ = writeln!(c, "wb_status {w}_adjust_{}({w}_run *run, double value) {{", s.name);
        let _ = writeln!(
            c,
            "  if (!run) return WB_BAD_CALL;\n  if ({}) return WB_REFUSED;",
            misfit("value", info)
        );
        for r in readers {
            if let Some(slot) = ctx.parts[r].sliders.iter().position(|x| *x == s.name) {
                let _ = writeln!(
                    c,
                    "  if (!run->stopped[{r}]) (void){}_wbx_param(run->r{r}, {slot}u, value);",
                    ctx.parts[r].name
                );
            }
        }
        c.push_str("  return WB_OK;\n}\n\n");
    }
    c.push_str(&t("#ifdef WB_TEST_HOOKS\nsize_t $W_test_run_bytes(void);\nsize_t $W_test_run_bytes(void) { return sizeof($W_run); }\n#endif\n"));
    Ok(c)
}
