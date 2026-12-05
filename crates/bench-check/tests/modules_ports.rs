//! MODULES.md "Ports": the parameters of `step` after the state and the Program, and the state's
//! `out` fields. How two packages connect by shape (`port.shape`) and the `out <port> = <path>`
//! form (`port.out-path`, `settle.out-path`) wait for the connection and the parser.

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
