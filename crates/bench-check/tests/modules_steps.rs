//! MODULES.md "Builders" ▸ steps with logic of their own: an ordinary function called through the
//! chain, and a `new` parameter that declares a name at the call.

mod common;

use bench_check::*;

macro_rules! module {
    () => {
        concat!(
            "name Op\n",
            "pub builder B { title: String, gain: f64 = 0.5, op: [new Op] }\n",
            "pub language B {}\n"
        )
    };
}

// ---- [step.function] a function whose first parameter is the builder is a step ----
ok!(
    step_function_ok,
    "step.function",
    concat!(
        module!(),
        "fn loud(p: B, by: f64) -> B { return p.with(gain: by * 2.0) }\n",
        "pub let p = B().title(\"t\").loud(1.0)"
    )
);
bad!(
    step_function_bad,
    "step.function",
    codes::MISMATCH,
    concat!(
        module!(),
        "fn loud(p: B, by: f64) -> B { return p.with(gain: by * 2.0) }\n",
        "pub let p = B().title(\"t\").loud(\"x\")"
    )
);

// ---- [step.new-param] a `new` parameter declares a name at the call ----
ok!(
    step_new_param_ok,
    "step.new-param",
    concat!(
        module!(),
        "fn tone(p: B, n: new Op, by: f64) -> B { return p.with(gain: by) }\n",
        "pub let p = B().title(\"t\").tone(a, 1.0).op(b)"
    )
);
bad!(
    step_new_param_declared_twice_bad,
    "step.new-param",
    codes::NAME_DECLARED,
    concat!(
        module!(),
        "fn tone(p: B, n: new Op, by: f64) -> B { return p.with(gain: by) }\n",
        "pub let p = B().title(\"t\").tone(a, 1.0).op(a)"
    )
);

// ---- [settle.new-params] a function with a `new` parameter is a step, called only in a chain ----
ok!(
    new_params_ok,
    "settle.new-params",
    concat!(
        module!(),
        "fn tone(p: B, n: new Op, by: f64) -> B { return p.with(gain: by) }\n",
        "pub let p = B().title(\"t\").tone(a, 2.0)"
    )
);
bad!(
    new_params_outside_chain_bad,
    "settle.new-params",
    codes::NAME_DECLARED,
    concat!(
        module!(),
        "fn tone(p: B, n: new Op, by: f64) -> B { return p.with(gain: by) }\n",
        "fn f(p: B) -> B { return tone(p, a, 1.0) }"
    )
);
bad!(
    new_params_string_bad,
    "settle.new-params",
    codes::NAME_DECLARED,
    concat!(
        module!(),
        "fn tone(p: B, n: new Op, by: f64) -> B { return p.with(gain: by) }\n",
        "pub let p = B().title(\"t\").tone(\"a\", 1.0)"
    )
);

// ---- [decide.partial-builder] a step function may not read a required field ----
ok!(
    partial_builder_ok,
    "decide.partial-builder",
    concat!(
        module!(),
        "fn boost(p: B) -> B { return p.with(gain: p.gain * 2.0 + f64(p.op.count)) }\n",
        "pub let p = B().title(\"t\").boost()"
    )
);
bad!(
    partial_builder_bad,
    "decide.partial-builder",
    codes::PARTIAL_BUILDER,
    concat!(
        module!(),
        "fn peek(p: B) -> B { return p.with(gain: f64(p.title.chars.count)) }\n",
        "pub let p = B().peek().title(\"t\")"
    )
);
