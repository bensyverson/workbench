//! MODULES.md "Names that carry a type" and "Names a data file declares", at the declaration:
//! the listed types and the data source. The rules that read names in a Program's chain are
//! tested with the builder checks.

use bench_check::*;

// ---- [typed.kind] ----
ok!(
    typed_kind_ok,
    "typed.kind",
    "enum Unit { hz, ms }\nname Col<T in f64, String, bool, Unit>"
);
bad!(
    typed_kind_bad,
    "typed.kind",
    codes::UNKNOWN_TYPE,
    "name Col<T in f64, Nothing>"
);

// ---- [typed.list] the list is the module's choice ----
ok!(
    typed_list_ok,
    "typed.list",
    "name Col<T in int, f64, String>\nname Flag<T in bool>"
);
bad!(
    typed_list_bad,
    "typed.list",
    codes::NAME_KIND,
    "record Pt { x: f64 }\nname Col<T in f64, Pt>"
);

// ---- [settle.typed-list] each listed once, each a printable, orderable type ----
ok!(
    typed_list_types_ok,
    "settle.typed-list",
    "enum Mode { a, b }\nname Col<T in int, u8, f64, String, Char, bool, Mode>"
);
bad!(
    typed_list_wide_i64_bad,
    "settle.typed-list",
    codes::NAME_KIND,
    "name Col<T in i64>",
    "use `int` or `f64`"
);
bad!(
    typed_list_wide_u64_bad,
    "settle.typed-list",
    codes::NAME_KIND,
    "name Col<T in u64>",
    "use `int` or `f64`"
);
bad!(
    typed_list_types_bad,
    "settle.typed-list",
    codes::NAME_KIND,
    "name Col<T in f64, f64>"
);
bad!(
    typed_list_types_list_bad,
    "settle.typed-list",
    codes::NAME_KIND,
    "name Col<T in [f64]>"
);

// ---- [dataname.kind] names are the strings at a path in a file ----
ok!(
    dataname_kind_ok,
    "dataname.kind",
    "record Item { id: String, price: f64 }\nrecord Catalog { items: [Item], tags: [String] }\nfile CATALOG: Catalog = \"catalog.json\"\nname Lang from CATALOG.items[].id\nname Tag from CATALOG.tags[]"
);
bad!(
    dataname_kind_bad,
    "dataname.kind",
    codes::UNKNOWN_NAME,
    "name Lang from CATALOG.items[].id"
);
bad!(
    dataname_kind_not_file_bad,
    "dataname.kind",
    codes::NAME_KIND,
    "let ITEMS: [String] = []\nname Lang from ITEMS[]"
);
bad!(
    dataname_kind_path_bad,
    "dataname.kind",
    codes::NAME_KIND,
    "record Item { id: String }\nfile CAT: [Item] = \"c.json\"\nname Lang from CAT[].nope"
);
bad!(
    dataname_kind_not_string_bad,
    "dataname.kind",
    codes::NAME_KIND,
    "record Item { id: String, price: f64 }\nfile CAT: [Item] = \"c.json\"\nname Lang from CAT[].price"
);

// ---- [dataname.glob] one name per matching file ----
ok!(
    dataname_glob_ok,
    "dataname.glob",
    "file GLASSES: [String: String] = \"glasses/*.json\"\nname Glass from GLASSES"
);
bad!(
    dataname_glob_bad,
    "dataname.glob",
    codes::NAME_KIND,
    "file GLASSES: [String: String] = \"glasses/*.json\"\nname Glass from GLASSES.items"
);

// ---- [settle.data-entry] a path goes through records and lists only, not maps ----
ok!(
    data_entry_ok,
    "settle.data-entry",
    "record Row { id: String }\nrecord Doc { rows: [Row] }\nfile DOC: Doc = \"doc.json\"\nname Id from DOC.rows[].id"
);
bad!(
    data_entry_bad,
    "settle.data-entry",
    codes::NAME_KIND,
    "record Row { id: String }\nrecord Doc { rows: [String: Row] }\nfile DOC: Doc = \"doc.json\"\nname Id from DOC.rows[].id"
);
