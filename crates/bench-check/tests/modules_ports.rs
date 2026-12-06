//! MODULES.md "Ports": the parameters of `step` after the state and the Program, and the state's
//! `out` fields, the `out <port> = <path>` form, a port's description and the shape of its records. How two
//! packages connect by shape waits for the workbench file (stage 4).

mod common;

use bench_check::*;

/// A module whose `step` takes `$ports` after the state and the Program.
macro_rules! step {
    ($ports:literal) => {
        concat!(
            "record Edit { at: int }\nunion Ev { a(x: int), b }\nunion Ev2 { c, d }\nrecord St { out level: f64 = 0.0, n: int }\n",
            "pub builder B { t: [int] }\npub language B {\n",
            "fn init(p: B) -> St { return St(n: 0) }\n",
            "fn step(st: inout St, p: B, ",
            $ports,
            ") { st.n += 1 }\n}\n"
        )
    };
}

// ---- [port.params] the parameters after `st` and `p` are the ports, named by their parameter ----
ok!(
    port_params_ok,
    "port.params",
    step!("edits: [Edit max 8], gain: f64 = 0.5, t: Time")
);
bad!(
    port_params_bad,
    "port.params",
    codes::LANGUAGE,
    "record St { n: int }\npub builder B { t: [int] }\npub language B {\nfn init(p: B) -> St { return St(n: 0) }\nfn step(st: inout St) {}\n}"
);

// ---- [port.events] `[<Rec> max <n>]`: the records since the last step, none lost ----
ok!(port_events_ok, "port.events", step!("edits: [Edit max 8]"));
bad!(port_events_bad, "port.events", codes::PORT, step!("edits: [Edit]"));

// ---- [port.last] `[<Rec> last <n>]` keeps only the latest ----
ok!(port_last_ok, "port.last", step!("edits: [Edit last 2]"));
bad!(
    port_last_bad,
    "port.last",
    codes::PORT,
    step!("edits: [Edit max 2 last 2]")
);

// ---- [port.union] one event input per case, one list in the order sent ----
ok!(port_union_ok, "port.union", step!("ev: [Ev max 8]"));
bad!(port_union_bad, "port.union", codes::PORT, step!("ev: [Ev last 2]"));

// ---- [port.value] `<port>: <T>` or with a default ----
ok!(
    port_value_ok,
    "port.value",
    step!("gain: f64, size: int = 4, mode: Level = .error")
);
bad!(
    port_value_bad,
    "port.value",
    codes::PORT,
    step!("gain: f64 = 0.5, f: (int) -> int")
);

// ---- [port.event-out] `inout [<Rec> max <n>]`: it starts empty, push what you send ----
ok!(port_event_out_ok, "port.event-out", step!("sent: inout [Edit max 4]"));
bad!(
    port_event_out_bad,
    "port.event-out",
    codes::PORT,
    step!("sent: inout [Edit]")
);

bad!(
    port_event_out_union_bad,
    "port.event-out",
    codes::PORT,
    step!("sent: inout [Ev max 4]"),
    "later.list"
);
bad!(
    port_event_default_bad,
    "port.value",
    codes::PORT,
    step!("edits: [Edit max 4] = []"),
    "no default"
);

// ---- [port.time] `t: Time`: not a port, found by type under any name ----
ok!(port_time_ok, "port.time", step!("clock: Time"));
bad!(port_time_bad, "port.time", codes::PORT, step!("t: Time, u: Time"));

// ---- [port.rng] `rng: inout Rng`: not a port ----
ok!(port_rng_ok, "port.rng", step!("dice: inout Rng"));
bad!(port_rng_bad, "port.rng", codes::PORT, step!("dice: Rng"));

// ---- [port.union-max] `<n>` is the most records per step of all the cases together ----
ok!(
    port_union_max_ok,
    "port.union-max",
    step!("ev: [Ev max 8], more: [Ev2 max 2]")
);
bad!(
    port_union_max_bad,
    "port.union-max",
    codes::PORT,
    step!("ev: [Ev last 2]"),
    "keeps every event"
);
bad!(
    port_union_names_bad,
    "port.union-max",
    codes::PORT,
    step!("ev: [Ev max 8], more: [Ev max 2]")
);

// ---- [port.out] a value output is an `out` field of the state ----
ok!(port_out_ok, "port.out", step!("gain: f64"));
bad!(port_out_bad, "port.out", codes::PORT, step!("level: f64"));
bad!(
    port_out_not_state_bad,
    "port.out",
    codes::PORT,
    "record R { out x: int }\nfn f(r: R) -> int { return r.x }"
);
bad!(
    port_out_builder_bad,
    "port.out",
    codes::PORT,
    "builder B { out x: int }"
);

// ---- [settle.port-items] an event port's item is a record or a union; a value input is any type with no function ----
ok!(
    port_items_ok,
    "settle.port-items",
    step!("edits: [Edit max 8], ev: [Ev max 2], pair: (int, int), names: [String], xs: [f64 max 8]")
);
bad!(
    port_items_bad,
    "settle.port-items",
    codes::PORT,
    step!("counts: inout [int max 8]")
);

// ---- [settle.port-names] port names are unique, inputs and outputs together ----
ok!(
    port_names_ok,
    "settle.port-names",
    step!("a: f64, b: f64, t: Time, rng: inout Rng")
);
bad!(
    port_names_bad,
    "settle.port-names",
    codes::PORT,
    step!("a: f64, a: int")
);
bad!(
    port_names_rng_twice_bad,
    "settle.port-names",
    codes::PORT,
    step!("r: inout Rng, s: inout Rng")
);

// ---- [settle.port-default] a value input's default follows the defaults rule ----
ok!(
    port_default_ok,
    "settle.port-default",
    step!("gain: f64 = 0.5, n: int = 2")
);
bad!(
    port_default_bad,
    "settle.port-default",
    codes::MISMATCH,
    step!("gain: f64 = \"loud\"")
);

// ---- [settle.port-shape] a port's type may not hold a function ----
ok!(port_shape_ok, "settle.port-shape", step!("e: Edit, m: [String: Edit]"));
bad!(
    port_shape_bad,
    "settle.port-shape",
    codes::PORT,
    step!("cb: (int) -> int")
);

/// A module whose state `$state` holds records, with `step` reading what `$body` says.
macro_rules! state {
    ($state:literal, $init:literal) => {
        concat!(
            "record Osc { level: f64, depth: int }\nrecord Deep { osc: Osc }\n",
            "record St { ",
            $state,
            " }\n",
            "pub builder B { t: [int] }\npub language B {\n",
            "fn init(p: B) -> St { return St(",
            $init,
            ") }\n",
            "fn step(st: inout St, p: B) { st.n += 1 }\n}\n"
        )
    };
}

// ---- [port.out-path] `out <port> = <field>.<field>` reads a path of the state, its type the path's ----
ok!(
    port_out_path_ok,
    "port.out-path",
    state!(
        "osc: Osc, deep: Deep, n: int, out gain = osc.level, out depth = deep.osc.depth",
        "osc: Osc(level: 0.5, depth: 1), deep: Deep(osc: Osc(level: 0.0, depth: 2)), n: 0"
    )
);
bad!(
    port_out_path_unknown_bad,
    "port.out-path",
    codes::PORT,
    state!(
        "osc: Osc, n: int, out gain = osc.volume",
        "osc: Osc(level: 0.5, depth: 1), n: 0"
    ),
    "volume"
);
bad!(
    port_out_path_type_is_the_paths_bad,
    "port.out-path",
    codes::MISMATCH,
    concat!(
        "record Osc { level: f64, depth: int }\nrecord St { osc: Osc, out gain = osc.level }\n",
        "pub builder B { t: [int] }\npub language B {\n",
        "fn init(p: B) -> St { return St(osc: Osc(level: 0.5, depth: 1)) }\n",
        "fn step(st: inout St, p: B) { let n: int = st.gain }\n}\n"
    )
);
bad!(
    port_out_path_given_bad,
    "port.out-path",
    codes::LABEL,
    state!(
        "osc: Osc, n: int, out gain = osc.level",
        "osc: Osc(level: 0.5, depth: 1), n: 0, gain: 1.0"
    )
);
bad!(
    port_out_path_not_state_bad,
    "port.out-path",
    codes::PORT,
    "record Osc { level: f64 }\nrecord R { osc: Osc, out gain = osc.level }\nfn f(r: R) -> f64 { return r.gain }"
);

// ---- [settle.out-path] the path goes through the state's record fields only: no optional, no list ----
ok!(
    settle_out_path_ok,
    "settle.out-path",
    state!(
        "osc: Osc, n: int, out gain = osc.level",
        "osc: Osc(level: 0.5, depth: 1), n: 0"
    )
);
bad!(
    settle_out_path_optional_bad,
    "settle.out-path",
    codes::PORT,
    state!("osc: Osc?, n: int, out gain = osc.level", "osc: none, n: 0")
);
bad!(
    settle_out_path_list_bad,
    "settle.out-path",
    codes::PORT,
    state!("oscs: [Osc], n: int, out gain = oscs.level", "oscs: [], n: 0")
);
bad!(
    settle_out_path_to_path_bad,
    "settle.out-path",
    codes::PORT,
    state!(
        "osc: Osc, n: int, out a = osc.level, out b = a",
        "osc: Osc(level: 0.5, depth: 1), n: 0"
    )
);

// ---- [port.doc] a `///` doc comment on a port's parameter or field is its description ----
ok!(
    port_doc_ok,
    "port.doc",
    concat!(
        "record Edit { at: int }\nrecord St {\n/// How loud.\nout level: f64 = 0.0,\nn: int }\n",
        "pub builder B { t: [int] }\npub language B {\n",
        "fn init(p: B) -> St { return St(n: 0) }\n",
        "fn step(st: inout St, p: B,\n/// The edits since the last step.\nedits: [Edit max 8],\n/// Gain.\ngain: f64 = 1.0) { st.n += 1 }\n}\n"
    )
);
bad!(
    port_doc_not_a_port_bad,
    "port.doc",
    codes::PORT,
    concat!(
        "record St { n: int }\npub builder B { t: [int] }\npub language B {\n",
        "fn init(p: B) -> St { return St(n: 0) }\n",
        "fn step(st: inout St, p: B,\n/// The clock.\nt: Time) { st.n += 1 }\n}\n"
    ),
    "description"
);

// ---- [port.shape] inside a module a record is its name: two records of one shape are two types ----
ok!(
    port_shape_same_record_ok,
    "port.shape",
    step!("a: [Edit max 8], b: [Edit last 2]")
);
bad!(
    port_shape_name_inside_a_module_bad,
    "port.shape",
    codes::MISMATCH,
    "record Edit { at: int }\nrecord Cut { at: int }\nfn f(e: Edit) -> int { return e.at }\nfn g(c: Cut) -> int { return f(c) }"
);

// A derived (`out <port> = <path>`) field is read from its path: no place writes it.
macro_rules! derived_step {
    ($body:literal) => {
        concat!(
            "record Osc { level: f64 }\nrecord St { osc: Osc, n: int, out gain = osc.level }\n",
            "fn bump(x: inout f64) { x += 1.0 }\n",
            "pub builder B { t: [int] }\npub language B {\n",
            "fn init(p: B) -> St { return St(osc: Osc(level: 0.5), n: 0) }\n",
            "fn step(st: inout St, p: B) { ",
            $body,
            " }\n}\n"
        )
    };
}
ok!(
    port_out_path_read_ok,
    "port.out-path",
    derived_step!("let g: f64 = st.gain\n st.osc.level = g")
);
bad!(
    port_out_path_assign_bad,
    "port.out-path",
    codes::PORT,
    derived_step!("st.gain = 1.0"),
    "gain"
);
bad!(
    port_out_path_compound_assign_bad,
    "port.out-path",
    codes::PORT,
    derived_step!("st.gain += 1.0")
);
bad!(
    port_out_path_inout_arg_bad,
    "port.out-path",
    codes::PORT,
    derived_step!("bump(&st.gain)")
);
bad!(
    port_out_path_with_bad,
    "port.out-path",
    codes::PORT,
    derived_step!("st = st.with(gain: 1.0)")
);

// ---- [port.each] and following: a port per declared name (stage 4, WORKBENCH.md `[wb.each-in]`) ----

/// A module whose `step` takes `$ports` after the state and the Program, and runs `$body`; the Program
/// declares `Probe` names with `.probe(<n>)`.
macro_rules! each {
    ($ports:literal, $body:literal) => {
        concat!(
            "name Probe\nrecord Hit { at: int }\nunion Ev { a(x: int), b }\nrecord St { out total: f64 = 0.0, n: int }\n",
            "pub builder B { probe: [new Probe] }\npub language B {\n",
            "fn init(p: B) -> St { return St(n: 0) }\n",
            "fn step(st: inout St, p: B, ",
            $ports,
            ") {\n",
            $body,
            "\n}\n}\n"
        )
    };
}

ok!(
    port_each_ok,
    "port.each",
    each!(
        "level: [Probe: f64], hint: [Probe: f64?]",
        "for n in p.probe { st.total += level[n] + (hint[n] ?? 0.0) }"
    )
);
bad!(
    port_each_bad,
    "port.each",
    codes::PORT,
    each!("level: [Probe: f64] = []", "st.n += 1"),
    "no default"
);

ok!(
    port_each_events_ok,
    "port.each-events",
    each!(
        "hits: [Probe: [Hit max 4]], late: [Probe: [Hit last 1]], ev: [Probe: [Ev max 4]]",
        "for n in p.probe { for h in hits[n] { st.n += h.at } }"
    )
);
bad!(
    port_each_events_bad,
    "port.each-events",
    codes::PORT,
    each!("hits: [Probe: [Hit]]", "st.n += 1"),
    "`max <n>` or `last <n>`"
);
bad!(
    port_each_events_last_union_bad,
    "port.each-events",
    codes::PORT,
    each!("ev: [Probe: [Ev last 2]]", "st.n += 1"),
    "union list"
);

ok!(
    port_each_kind_ok,
    "port.each-kind",
    each!("level: [Probe: f64]", "st.n += 1")
);
bad_data!(
    port_each_kind_bad,
    "port.each-kind",
    codes::PORT,
    "record Item { id: String }\nfile CAT: [Item] = \"c.json\"\nname Lang from CAT[].id\nrecord St { out total: f64 = 0.0, n: int }\npub builder B { t: [int] }\npub language B {\nfn init(p: B) -> St { return St(n: 0) }\nfn step(st: inout St, p: B, level: [Lang: f64]) { st.n += 1 }\n}\n",
    &[],
    &[("c.json", "[{\"id\": \"en\"}, {\"id\": \"de\"}]")],
    "the names are the Program's"
);

ok!(
    port_each_read_ok,
    "port.each-read",
    each!(
        "level: [Probe: f64], hint: [Probe: f64?]",
        "for n in p.probe {\n let a: f64 = level[n]\n let b: f64? = hint[n]\n st.total += a + (b ?? 0.0) }"
    )
);
bad!(
    port_each_read_bad,
    "port.each-read",
    codes::MISMATCH,
    each!(
        "hint: [Probe: f64?]",
        "for n in p.probe {\n let b: f64 = hint[n]\n st.total += b }"
    ),
    "f64?"
);

// [port.each-required]: that every input is wired is the composition's (S113); here an input per name
// takes no default, so the fallback is `step`'s.
ok!(
    port_each_required_ok,
    "port.each-required",
    each!("level: [Probe: f64], hint: [Probe: f64?]", "st.n += 1")
);
bad!(
    port_each_required_bad,
    "port.each-required",
    codes::PORT,
    each!("level: [Probe: f64] = []", "st.n += 1"),
    "fallback in `step`"
);

ok!(
    port_each_family_ok,
    "port.each-family",
    each!(
        "level: [Probe: f64], hits: [Probe: [Hit max 2]], gain: f64 = 1.0",
        "st.n += 1"
    )
);
bad!(
    port_each_family_bad,
    "port.each-family",
    codes::PORT,
    each!("sent: inout [Probe: [Hit max 2]]", "st.n += 1"),
    "not in this stage"
);
bad!(
    port_each_family_name_twice_bad,
    "port.each-family",
    codes::PORT,
    each!("level: [Probe: f64], level: f64 = 1.0", "st.n += 1"),
    "used twice"
);

// ---- [port.events] an event input that can never queue is a mistake ----
bad!(
    port_events_max_zero_bad,
    "port.events",
    codes::EVENT_MAX_ZERO,
    each!("hit: [Hit max 0]", "st.n += 1"),
    "at least 1"
);
bad!(
    port_each_events_max_zero_bad,
    "port.each-events",
    codes::EVENT_MAX_ZERO,
    each!("hit: [Probe: [Hit max 0]]", "st.n += 1"),
    "at least 1"
);
ok!(
    port_events_max_one_ok,
    "port.events",
    each!("hit: [Hit max 1], per: [Probe: [Hit max 1]]", "st.n += 1")
);
