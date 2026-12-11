//! MODULES.md "Names a data file declares", the names read in code: `<n>.entry`, `<Name>.<id>`,
//! `<Name>(<text>)`. What a data file lists is known only at build time, so a typo
//! (`[dataname.typo]`) is that leaf's.

use crate::common;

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

// ---- the data files the host holds, read when the program is checked ----

/// A data kind over `c.json`, with a Program that picks a name.
macro_rules! lang_module {
    ($pick:literal) => {
        concat!(
            "record Item { id: String, price: f64 }\nfile CAT: [Item] = \"c.json\"\nname Lang from CAT[].id\n",
            "pub builder T { lang: Lang, note: String = \"\" }\npub language T {}\n",
            "pub let p = T().lang(",
            $pick,
            ")"
        )
    };
}

const CAT: &[(&str, &str)] = &[(
    "c.json",
    "[{\"id\": \"en\", \"price\": 1.5}, {\"id\": \"fr\", \"price\": 2}, {\"id\": \"de\", \"price\": 3}]",
)];

// ---- [dataname.typo] a name the file does not list is refused with the nearest ----
ok_data!(dataname_typo_program_ok, "dataname.typo", lang_module!("fr"), &[], CAT);
bad_data!(
    dataname_typo_program_bad,
    "dataname.typo",
    codes::NAME_UNKNOWN,
    lang_module!("fre"),
    &[],
    CAT,
    "Did you mean `fr`?"
);
ok_data!(
    dataname_typo_module_ok,
    "dataname.typo",
    "record Item { id: String }\nfile CAT: [Item] = \"c.json\"\nname Lang from CAT[].id\nfn f() -> Lang { return Lang.de }",
    &[],
    &[("c.json", "[{\"id\": \"en\"}, {\"id\": \"de\"}]")]
);
bad_data!(
    dataname_typo_module_bad,
    "dataname.typo",
    codes::NAME_UNKNOWN,
    "record Item { id: String }\nfile CAT: [Item] = \"c.json\"\nname Lang from CAT[].id\nfn f() -> Lang { return Lang.dee }",
    &[],
    &[("c.json", "[{\"id\": \"en\"}, {\"id\": \"de\"}]")],
    "Did you mean `de`?"
);
bad_data!(
    dataname_typo_dot_form_bad,
    "dataname.typo",
    codes::NAME_UNKNOWN,
    "record Item { id: String }\nfile CAT: [Item] = \"c.json\"\nname Lang from CAT[].id\nfn f() -> Lang { return .dee }",
    &[],
    &[("c.json", "[{\"id\": \"en\"}, {\"id\": \"de\"}]")],
    "The names are: en, de."
);
// Past 20 names the tip gives the nearest only.
bad_data!(
    dataname_typo_many_names_bad,
    "dataname.typo",
    codes::NAME_UNKNOWN,
    "file CAT: [String] = \"c.json\"\nname N from CAT[]\nfn f() -> N { return N.zz }",
    &[],
    &[(
        "c.json",
        "[\"a1\",\"a2\",\"a3\",\"a4\",\"a5\",\"a6\",\"a7\",\"a8\",\"a9\",\"b1\",\"b2\",\"b3\",\"b4\",\"b5\",\"b6\",\"b7\",\"b8\",\"b9\",\"c1\",\"c2\",\"c3\"]"
    )],
    "Did you mean"
);
// No file held: the names are not known, so any identifier is taken (the build reads the file).
ok_data!(
    dataname_typo_no_file_ok,
    "dataname.typo",
    lang_module!("anything"),
    &[],
    &[]
);

// ---- [settle.data-checked] the package's files are read when it is checked ----
ok_data!(
    data_checked_relative_path_ok,
    "settle.data-checked",
    "use \"lib/cat.bench\"\nfn f() -> int { return 1 }",
    &[(
        "lib/cat.bench",
        "file CAT: [String] = \"names.json\"\nname N from CAT[]\npub fn pick() -> N { return N.b }"
    )],
    &[("lib/names.json", "[\"a\", \"b\"]")]
);
bad_data!(
    data_checked_relative_path_bad,
    "settle.data-checked",
    codes::NAME_UNKNOWN,
    "use \"lib/cat.bench\"\nfn f() -> int { return 1 }",
    &[(
        "lib/cat.bench",
        "file CAT: [String] = \"names.json\"\nname N from CAT[]\npub fn pick() -> N { return N.c }"
    )],
    &[("lib/names.json", "[\"a\", \"b\"]")],
    "Did you mean"
);
bad_data!(
    data_checked_not_json_bad,
    "settle.data-checked",
    codes::FILE_DATA,
    "file CAT: [String] = \"c.json\"\nname N from CAT[]",
    &[],
    &[("c.json", "[\"a\",")],
    "c.json"
);

// ---- [file.missing] a missing key, or a value that does not decode, is a load error ----
ok_data!(
    file_missing_optional_and_default_ok,
    "file.missing",
    "record Item { id: String, tag: String?, price: f64 = 1.0 }\nfile CAT: [Item] = \"c.json\"\nname Lang from CAT[].id",
    &[],
    &[("c.json", "[{\"id\": \"en\"}]")]
);
bad_data!(
    file_missing_required_bad,
    "file.missing",
    codes::FILE_DATA,
    "record Item { id: String, price: f64 }\nfile CAT: [Item] = \"c.json\"\nname Lang from CAT[].id",
    &[],
    &[("c.json", "[{\"id\": \"en\", \"price\": 1}, {\"id\": \"fr\"}]")],
    "$[1].price"
);
bad_data!(
    file_missing_wrong_type_bad,
    "file.missing",
    codes::FILE_DATA,
    "record Item { id: String, price: f64 }\nfile CAT: [Item] = \"c.json\"\nname Lang from CAT[].id",
    &[],
    &[("c.json", "[{\"id\": \"en\", \"price\": \"x\"}]")],
    "$[0].price"
);
bad_data!(
    file_missing_unknown_key_bad,
    "file.missing",
    codes::FILE_DATA,
    "record Item { id: String }\nfile CAT: [Item] = \"c.json\"",
    &[],
    &[("c.json", "[{\"id\": \"en\", \"cost\": 1}]")],
    "cost"
);
ok_data!(
    file_missing_enum_map_and_numbers_ok,
    "file.missing",
    "enum Kind { a, b }\nrecord Rec { k: Kind, n: u8, m: [String: [int]], on: bool }\nfile R: Rec = \"r.json\"",
    &[],
    &[(
        "r.json",
        "{\"k\": \"b\", \"n\": 255, \"m\": {\"x\": [1, -2]}, \"on\": true}"
    )]
);
bad_data!(
    file_missing_number_range_bad,
    "file.missing",
    codes::FILE_DATA,
    "record Rec { n: u8 }\nfile R: Rec = \"r.json\"",
    &[],
    &[("r.json", "{\"n\": 256}")],
    "$.n"
);
bad_data!(
    file_missing_enum_member_bad,
    "file.missing",
    codes::FILE_DATA,
    "enum Kind { a, b }\nrecord Rec { k: Kind }\nfile R: Rec = \"r.json\"",
    &[],
    &[("r.json", "{\"k\": \"c\"}")],
    "$.k"
);

// ---- [settle.data-strings] every string a path reaches is an identifier, once ----
ok_data!(
    data_strings_ok,
    "settle.data-strings",
    "file CAT: [String] = \"c.json\"\nname N from CAT[]",
    &[],
    &[("c.json", "[\"en\", \"_x\", \"A1_b\"]")]
);
bad_data!(
    data_strings_not_identifier_bad,
    "settle.data-strings",
    codes::DATA_NAME,
    "file CAT: [String] = \"c.json\"\nname N from CAT[]",
    &[],
    &[("c.json", "[\"en\", \"en-US\"]")],
    "en-US"
);
bad_data!(
    data_strings_reserved_bad,
    "settle.data-strings",
    codes::DATA_NAME,
    "file CAT: [String] = \"c.json\"\nname N from CAT[]",
    &[],
    &[("c.json", "[\"match\"]")],
    "reserved"
);
bad_data!(
    data_strings_twice_bad,
    "settle.data-strings",
    codes::DATA_NAME,
    "file CAT: [String] = \"c.json\"\nname N from CAT[]",
    &[],
    &[("c.json", "[\"en\", \"fr\", \"en\"]")],
    "twice"
);
bad_data!(
    data_strings_empty_bad,
    "settle.data-strings",
    codes::DATA_NAME,
    "file CAT: [String] = \"c.json\"\nname N from CAT[]",
    &[],
    &[("c.json", "[\"\"]")],
    "identifier"
);

// ---- a glob lists one name per matching file (`[dataname.glob]`), read at check time too ----
ok_data!(
    dataname_typo_glob_ok,
    "dataname.typo",
    "file CSVS: [String: String] = \"data/*.csv\"\nname Sheet from CSVS\nfn f() -> Sheet { return Sheet.sales }",
    &[],
    &[("data/sales.csv", "a,b"), ("data/notes.txt", "x")]
);
bad_data!(
    dataname_typo_glob_bad,
    "dataname.typo",
    codes::NAME_UNKNOWN,
    "file CSVS: [String: String] = \"data/*.csv\"\nname Sheet from CSVS\nfn f() -> Sheet { return Sheet.sals }",
    &[],
    &[("data/sales.csv", "a,b"), ("data/notes.txt", "x")],
    "Did you mean `sales`?"
);
bad_data!(
    data_strings_glob_file_name_bad,
    "settle.data-strings",
    codes::DATA_NAME,
    "file CSVS: [String: String] = \"data/*.csv\"\nname Sheet from CSVS\n",
    &[],
    &[("data/sales-2024.csv", "a,b")],
    "sales-2024"
);

// A provider that holds data files answers a glob definitively: a pattern that matches nothing
// lists no name, so every name read from it is a typo.
bad_data!(
    dataname_typo_glob_matching_nothing_bad,
    "dataname.typo",
    codes::NAME_UNKNOWN,
    "file CSVS: [String: String] = \"data/*.csv\"\nname Sheet from CSVS\nfn f() -> Sheet { return Sheet.sales }",
    &[],
    &[("data/sales.txt", "x")],
    "No name of this kind"
);

/// A package's files map (wb-package's `Files`, path to bytes) is a provider: its `.bench` files by
/// path, everything else data.
#[test]
fn a_files_map_is_a_source_provider_for_files_and_data() {
    let mut files: wb_base::OrderedMap<String, Vec<u8>> = wb_base::OrderedMap::new();
    files.insert(
        "lib/n.bench".into(),
        b"bench 1\npub fn one() -> int { return 1 }\n".to_vec(),
    );
    files.insert("lib/names.json".into(), b"[\"a\", \"b\"]".to_vec());
    let entry = "bench 1\nuse \"lib/n.bench\"\nfile CAT: [String] = \"lib/names.json\"\nname N from CAT[]\nfn f() -> N { return N.a }\nfn g() -> int { return n.one() }\n";
    let c = check("main.bench", entry, &files);
    assert!(c.ok(), "{}", common::describe(&c));
    let bad = entry.replace("N.a", "N.c");
    let c = check("main.bench", &bad, &files);
    assert!(c.codes().contains(&codes::NAME_UNKNOWN), "{:?}", c.codes());
}

// ---- a map's `max` holds a data file's entries, as a list's holds its items ([decide.capacity]) ----
bad_data!(
    data_map_past_max_bad,
    "file.missing",
    codes::FILE_DATA,
    "record Rec { m: [String: int max 1] }\nfile R: Rec = \"r.json\"",
    &[],
    &[("r.json", "{\"m\": {\"x\": 1, \"y\": 2}}")],
    "at most 1"
);
ok_data!(
    data_map_at_max_ok,
    "file.missing",
    "record Rec { m: [String: int max 2] }\nfile R: Rec = \"r.json\"",
    &[],
    &[("r.json", "{\"m\": {\"x\": 1, \"y\": 2}}")]
);
bad_data!(
    data_glob_past_max_bad,
    "file.missing",
    codes::FILE_DATA,
    "file CSVS: [String: String max 1] = \"data/*.csv\"",
    &[],
    &[("data/a.csv", "x"), ("data/b.csv", "y")],
    "at most 1"
);
