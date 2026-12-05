//! MODULES.md "Names a data file declares", the names read in code: `<n>.entry`, `<Name>.<id>`,
//! `<Name>(<text>)`. What a data file lists is known only at build time, so a typo
//! (`[dataname.typo]`) is that leaf's.

mod common;

use bench_check::*;

/// A data kind over a file of records.
macro_rules! data {
    ($tail:literal) => {
        concat!(
            "record Item { id: String, price: f64 }\nfile CAT: [Item] = \"c.json\"\nname Lang from CAT[].id\n",
            $tail
        )
    };
}

// ---- [dataname.entry] `<n>.entry` is the record the name came from ----
ok!(
    dataname_entry_ok,
    "dataname.entry",
    data!("fn price(n: Lang) -> f64 { return n.entry.price }")
);
bad!(
    dataname_entry_bad,
    "dataname.entry",
    codes::MISMATCH,
    data!("fn f(n: Lang) -> String { return n.entry }")
);
bad!(
    dataname_entry_not_data_bad,
    "dataname.entry",
    codes::NO_MEMBER,
    "name K\nfn f(n: K) -> int { return n.entry }"
);
ok!(
    dataname_entry_glob_ok,
    "dataname.entry",
    "file G: [String: String] = \"g/*.json\"\nname Glass from G\nfn f(n: Glass) -> String { return n.entry }"
);

// Declarations come in any order (`[mod.order]`): the `name ... from` line may come before its `file`.
ok!(
    dataname_entry_file_declared_after_ok,
    "mod.order",
    "name Lang from CAT[].id\nrecord Item { id: String, price: f64 }\nfile CAT: [Item] = \"c.json\"\nfn price(n: Lang) -> f64 { return n.entry.price }"
);
ok!(
    dataname_entry_glob_declared_after_ok,
    "mod.order",
    "name Glass from G\nfile G: [String: String] = \"g/*.json\"\nfn f(n: Glass) -> String { return n.entry }"
);

// ---- [dataname.in-module] `<Name>.<id>` and `.<id>` name a data name in the module's code ----
ok!(
    dataname_in_module_ok,
    "dataname.in-module",
    data!("builder B { lang: Lang = .en, t: String }\npub let p = B().t(\"a\")\nfn f() -> Lang { return Lang.fr }")
);
bad!(
    dataname_in_module_bad,
    "dataname.in-module",
    codes::NO_MEMBER,
    "name K\nfn f() -> K { return K.x }"
);

// ---- [dataname.from-text] `<Name>(<text>)` gives a `<Name>?` ----
ok!(
    dataname_from_text_ok,
    "dataname.from-text",
    data!("fn f(t: String) -> Lang? { return Lang(t) }\nfn g(t: String) -> bool { return Lang(t) != none }")
);
bad!(
    dataname_from_text_bad,
    "dataname.from-text",
    codes::MISMATCH,
    data!("fn f(t: String) -> Lang { return Lang(t) }")
);
bad!(
    dataname_from_text_arg_bad,
    "dataname.from-text",
    codes::MISMATCH,
    data!("fn f(t: int) -> Lang? { return Lang(t) }")
);

// ---- [settle.name-from-text] `<Name>(<text>)` of a kind the Program declares ----
ok!(
    name_from_text_ok,
    "settle.name-from-text",
    "name K\nfn f(t: String) -> K? { return K(t) }\nfn g(t: String) -> bool { return K(t) == none }"
);
bad!(
    name_from_text_bad,
    "settle.name-from-text",
    codes::ARITY,
    "name K\nfn f(t: String) -> K? { return K(t, t) }"
);
