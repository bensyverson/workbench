//! The checker's diagnostic codes, letter `A` (the parser's are `E`; `J` is reserved).

use wb_base::{Code, Registry, Severity};

pub const UNKNOWN_NAME: &str = "A001";
pub const UNKNOWN_TYPE: &str = "A002";
pub const DUPLICATE_DECL: &str = "A003";
pub const CLASH: &str = "A004";
pub const USE_UNRESOLVED: &str = "A005";
pub const USE_CYCLE: &str = "A006";
/// A package named by a quoted string, `use "view"`: a package is named bare (`[lines.imports]`).
pub const USE_PACKAGE_QUOTED: &str = "A090";
pub const MISMATCH: &str = "A007";
pub const NUM_MIX: &str = "A008";
pub const LITERAL_RANGE: &str = "A009";
pub const NO_FUNCTION: &str = "A010";
pub const ARITY: &str = "A011";
pub const LABEL: &str = "A012";
pub const INOUT_MARK: &str = "A013";
pub const FAIL_CONTEXT: &str = "A014";
pub const NONE_COMPARE: &str = "A015";
pub const NESTED_OPTIONAL: &str = "A016";
pub const STRING_LENGTH: &str = "A017";
pub const PROPERTY_CALLED: &str = "A018";
pub const INTERP_TYPE: &str = "A019";
pub const MAP_COMPOUND: &str = "A020";
pub const NOT_BOOL: &str = "A021";
pub const NOT_EXHAUSTIVE: &str = "A022";
pub const MATCH_ARMS: &str = "A023";
pub const CANNOT_INFER: &str = "A024";
pub const OPAQUE: &str = "A025";
pub const NOT_ASSIGNABLE: &str = "A026";
pub const FOR_SOURCE: &str = "A027";
pub const CAPACITY: &str = "A028";
pub const NEG_EXPONENT: &str = "A029";
pub const TYPE_CYCLE: &str = "A030";
pub const CONST_RULE: &str = "A031";
pub const FN_VALUE: &str = "A032";
pub const NO_MEMBER: &str = "A033";
pub const NEEDS_TYPE: &str = "A034";
pub const NOT_OPTIONAL: &str = "A035";
pub const BAD_OPERAND: &str = "A036";
pub const BAD_PATTERN: &str = "A037";
pub const DUPLICATE_LOCAL: &str = "A038";
pub const LOOP_CONTROL: &str = "A039";
pub const RESERVED_NAME: &str = "A040";
pub const FAILURE_TYPE: &str = "A041";
pub const ASSIGN_CAPTURED: &str = "A042";
pub const TOO_DEEP: &str = "A043";
pub const POLY_RECURSION: &str = "A044";
pub const INOUT_DEFAULT: &str = "A045";
pub const NOT_A_CALL: &str = "A046";
pub const DUPLICATE_KEY: &str = "A047";
pub const NOT_NARROWED: &str = "A048";
pub const UNMARKED_FAILURE: &str = "A049";
pub const MISSING_RETURN: &str = "A050";
pub const OVERLAPPING_PLACES: &str = "A051";
pub const NOT_ASSIGNED: &str = "A052";
pub const ASSIGNED_TWICE: &str = "A053";
pub const EXPORT_OUTSIDE_PACKAGE: &str = "A054";
pub const RANGE_BOUNDS: &str = "A055";
pub const RANGE_PLACE: &str = "A056";
pub const CLAMPED_PLACE: &str = "A057";
pub const NEW_PLACE: &str = "A058";
pub const MODULE_SYNTAX_PENDING: &str = "A059";
pub const FILE_TYPE: &str = "A060";
pub const FILE_PATH: &str = "A061";
pub const NAME_KIND: &str = "A062";
pub const BUILDER_STEP: &str = "A063";
pub const BUILDER_COUNT: &str = "A064";
pub const NAME_DECLARED: &str = "A065";
pub const NAME_UNKNOWN: &str = "A066";
pub const LANGUAGE: &str = "A067";
pub const NAME_AMBIGUOUS: &str = "A068";
pub const NAME_CASE: &str = "A069";
pub const BUILD_ONLY: &str = "A070";
pub const SITE_PATH: &str = "A071";
pub const PORT: &str = "A072";
pub const KIT_OPAQUE: &str = "A073";
pub const PARTIAL_BUILDER: &str = "A074";
pub const FILE_DATA: &str = "A075";
pub const DATA_NAME: &str = "A076";
pub const FRAME: &str = "A077";
pub const BUILTIN_PACKAGE: &str = "A078";
pub const WB_FILE: &str = "A079";
pub const PARAM_WRITE: &str = "A080";
pub const EVENT_MAX_ZERO: &str = "A081";
/// What stands in a `Path<T>` place is no key path from a builder value (`[path.roots]`).
pub const PATH_PLACE: &str = "A082";
/// A `Path<T>` kept in a top-level `let` or a Program's state (`[path.value]`).
pub const PATH_KEPT: &str = "A083";
/// The `ui` block or one of its entries is wrong: not `pub`, a second block, no `language`, an
/// entry that is no entry, a view or frame or preview whose shape is not the block's
/// (`[ui.block]`, `[ui.view]`, `[ui.panel]`, `[ui.frame]`, `[ui.preview]`).
pub const UI_BLOCK: &str = "A084";
/// A `control` that plays no Event input of `step` (`[control.decl]`, `[ui.names]`).
pub const CONTROL_NAME: &str = "A085";
/// A `control` whose kind does not fit its input's record (`[control.kinds]`, `[control.record]`).
pub const CONTROL: &str = "A086";
// A087 (`to:` not `(p) => <key path>`) and A088 (a target the kind does not play) retired with
// B7gMem: the field is typed in the view package, so the first is the ordinary lambda check and the
// second A086. Their numbers are not used again.
/// A record that declares a type parameter: only functions are generic, the kit `view` package's
/// `Value<T>` aside (`[gen.functions-only]`).
pub const GENERIC_RECORD: &str = "A089";
/// A handle member the part lacks, or a handle of a Program that is no part (`[wb.handle-miss]`).
pub const HANDLE_MISS: &str = "B003";
/// A wrong type where a part goes (`[wb.part]`).
pub const HANDLE_TYPE: &str = "B004";
/// A Program `let` no workbench parts (`[wb.every-part]`).
pub const PART_UNUSED: &str = "B020";
/// A part that is a workbench (`[wb.part]`).
pub const PART_IS_WORKBENCH: &str = "S102";
/// A handle read as a value outside the workbench's steps (`[wb.handle-use]`).
pub const HANDLE_USE: &str = "S301";

// Warnings: advice, reported beside the errors (`src/advice.rs`).
pub const INOUT_NOT_CHANGED: &str = "W001";
pub const FAILS_IGNORED: &str = "W002";
/// A `frame` entry of a `ui` block that no view draws in (`[ui.frame]`).
pub const UI_FRAME_UNUSED: &str = "W003";
/// A statement `match` whose every arm only assigns one place, or only returns
/// (`[rec.prefer-match-expression]`).
pub const MATCH_AS_EXPRESSION: &str = "W014";

/// Two params a run would hold under one name (`[param.id]`): a run addresses params by name, so
/// the checker refuses a duplicate instead of the run picking the first.
pub const PARAM_NAME_CLASH: &str = "A091";

// The `host` package's rules (bench/HOST.md); the builder leaf of each rule gives the checker its test.
/// A `persist` or `keep` field anywhere but the state record's own fields (`[host.persist]`, `[host.keep]`).
pub const PERSIST_PLACE: &str = "A092";
/// A `persist` field whose type holds a `Blob`, a function or a `Node` (`[host.persist]`).
pub const PERSIST_TYPE: &str = "A093";
/// A `persist` or `keep` field that is also an `out` field, or one field marked both `persist` and `keep`.
pub const PERSIST_OUT: &str = "A094";
/// A `WallTime` parameter of `step` that is `inout` or a second one (`[host.date]`).
pub const WALL_TIME_PARAM: &str = "A095";
/// A `.file` Control with a `to:` or `shows:`, or whose input is not `[File max <n>]` or `last <n>` (`[host.file-control]`).
pub const FILE_CONTROL: &str = "A096";
/// A `pick` or `drop` gesture that names no `.file` Control (`[host.gestures]`).
pub const FILE_GESTURE: &str = "A097";
/// A request pushed on an event output with no input of its outcome union (`[host.outcome-needed]`).
pub const OUTCOME_MISSING: &str = "A098";
/// A request type taken as an input, or an outcome type given as an output (`[host.outcome-needed]`).
pub const REQUEST_DIRECTION: &str = "A099";
/// `Blob(...)` written in code: only the host makes one (`[host.blob]`).
pub const BLOB_MADE: &str = "A100";
/// The `persist` fields' bounded size is past the cap (`[host.persist-size]`).
pub const PERSIST_SIZE: &str = "A101";

const fn error(code: &'static str, title: &'static str) -> Code {
    Code {
        code,
        severity: Severity::Error,
        title,
    }
}

const fn warning(code: &'static str, title: &'static str) -> Code {
    Code {
        code,
        severity: Severity::Warning,
        title,
    }
}

/// Every code this crate reports, in code order: the `A` errors, then the `W` warnings.
pub const CODES: &[Code] = &[
    error(UNKNOWN_NAME, "A name that is not in scope"),
    error(UNKNOWN_TYPE, "A type name that is not declared, imported or built in"),
    error(DUPLICATE_DECL, "Two declarations of one name in a file"),
    error(CLASH, "A name two of your sources give, used without saying which"),
    error(USE_UNRESOLVED, "A `use` that names no file, package or exported name"),
    error(USE_CYCLE, "Files that import each other in a cycle"),
    error(USE_PACKAGE_QUOTED, "A package named in quotes: only a file is quoted"),
    error(MISMATCH, "A value of one type where another is expected"),
    error(NUM_MIX, "Two number types in one operation"),
    error(LITERAL_RANGE, "A literal that does not fit the type its place needs"),
    error(NO_FUNCTION, "No function of that name takes this first argument"),
    error(ARITY, "The wrong number of arguments or parameters"),
    error(
        LABEL,
        "A label a record, union case or `with` does not have, or is missing or repeated",
    ),
    error(
        INOUT_MARK,
        "An `inout` parameter passed without `&`, or `&` on a plain parameter",
    ),
    error(
        FAIL_CONTEXT,
        "`fail` or `try` where the function cannot fail with that type",
    ),
    error(NONE_COMPARE, "A comparison with `none` of a value that is not optional"),
    error(NESTED_OPTIONAL, "An optional of an optional"),
    error(STRING_LENGTH, "`<s>.length`: say which unit you mean"),
    error(PROPERTY_CALLED, "A property such as `count` called with parentheses"),
    error(
        INTERP_TYPE,
        "A value of a type `{...}` cannot print, or a bad format for it",
    ),
    error(
        MAP_COMPOUND,
        "`<m>[<k>] += <v>` or a changing call on a map read: use `default:`",
    ),
    error(NOT_BOOL, "A condition that is not `bool`"),
    error(NOT_EXHAUSTIVE, "A `match` that leaves a case uncovered"),
    error(MATCH_ARMS, "A duplicate `match` arm, or an arm after `_`"),
    error(CANNOT_INFER, "A generic call whose arguments do not settle its types"),
    error(
        OPAQUE,
        "An operation on a type parameter that only allows moving and `==`",
    ),
    error(
        NOT_ASSIGNABLE,
        "An assignment or change to something that is not a `var` place",
    ),
    error(FOR_SOURCE, "A `for` over something that is not a list, map or range"),
    error(
        CAPACITY,
        "A list `max` that is not a literal or constant, or a larger list in a smaller place",
    ),
    error(NEG_EXPONENT, "An integer `**` with a negative literal exponent"),
    error(TYPE_CYCLE, "An alias or record that contains itself"),
    error(
        CONST_RULE,
        "A constant that depends on itself, calls a failing function or breaks a default's rule",
    ),
    error(
        FN_VALUE,
        "A generic or overloaded function used by name where the place does not fix its type",
    ),
    error(NO_MEMBER, "A field, member or case the type does not have"),
    error(NEEDS_TYPE, "An expression whose type the place does not give"),
    error(NOT_OPTIONAL, "`?.` or `??` on a value that is not optional"),
    error(BAD_OPERAND, "An operator applied to a type it does not take"),
    error(BAD_PATTERN, "A pattern that does not fit what is matched"),
    error(DUPLICATE_LOCAL, "A local declared twice in one scope"),
    error(LOOP_CONTROL, "`break` or `continue` outside a loop"),
    error(RESERVED_NAME, "A declaration of a built-in type name or `core`"),
    error(
        FAILURE_TYPE,
        "A failing function where a non-failing one is needed, or failure types that differ",
    ),
    error(ASSIGN_CAPTURED, "A lambda assigning a variable from around it"),
    error(TOO_DEEP, "Expressions and statements nested more than 150 levels deep"),
    error(
        POLY_RECURSION,
        "A generic function that calls itself, directly or through others, at a growing type",
    ),
    error(INOUT_DEFAULT, "An `inout` parameter with a default"),
    error(NOT_A_CALL, "An expression statement that is not a call"),
    error(DUPLICATE_KEY, "The same constant key twice in a map literal"),
    error(
        NOT_NARROWED,
        "An optional used as a plain value where no test has ruled out `none`",
    ),
    error(
        UNMARKED_FAILURE,
        "A failing call that is neither marked `try` nor taken apart with `match`",
    ),
    error(
        MISSING_RETURN,
        "A function that gives a value, with a path that ends without returning",
    ),
    error(
        OVERLAPPING_PLACES,
        "A place changed by a call and named again in the same call",
    ),
    error(
        NOT_ASSIGNED,
        "A `let x: T` read, or left, before every path has assigned it",
    ),
    error(ASSIGNED_TWICE, "A `let x: T` assigned more than once, or inside a loop"),
    error(
        EXPORT_OUTSIDE_PACKAGE,
        "`export` in a file that is not part of a package: nothing is outside it to export to",
    ),
    error(
        RANGE_BOUNDS,
        "A range whose bounds are not literals or constants of the base type, or are not finite, ordered or whole",
    ),
    error(
        RANGE_PLACE,
        "A plain number where a ranged place is expected: it needs `.clamped()` or a conversion",
    ),
    error(CLAMPED_PLACE, "`.clamped()` where the place has no range"),
    error(
        NEW_PLACE,
        "`new` in a place that does not declare names: only a builder field, a case's field or a parameter",
    ),
    error(
        MODULE_SYNTAX_PENDING,
        "A module construct the checker does not check yet (a stage 2 section that is not built)",
    ),
    error(
        FILE_TYPE,
        "A `file` whose type cannot be decoded from the file, or does not match its path",
    ),
    error(
        FILE_PATH,
        "A `file` path that leaves the package, or a glob that is not `<dir>/*.<ext>`",
    ),
    error(
        NAME_KIND,
        "A `name` declaration whose listed types or data source do not make a kind of name",
    ),
    error(
        BUILDER_STEP,
        "A call in a builder chain that is no step of the builder, or a chain that does not start with `<B>()`",
    ),
    error(
        BUILDER_COUNT,
        "A step called more often or less often than its field allows, or a required step never called",
    ),
    error(
        NAME_DECLARED,
        "A name declared twice in one Program, or a name that is not a bare identifier",
    ),
    error(
        NAME_UNKNOWN,
        "A name no field of the Program declares, with the nearest declared name",
    ),
    error(
        NAME_AMBIGUOUS,
        "A bare name that is a name of more than one of the kinds a place takes",
    ),
    error(
        NAME_CASE,
        "A union of names written with its case, where the bare name is the one form, or a bare name for a union that is not one of names",
    ),
    error(
        BUILD_ONLY,
        "A build-time helper (`reads`) called from code `check` does not call",
    ),
    error(
        SITE_PATH,
        "A `site(...)` of something other than a path from a builder value",
    ),
    error(
        PORT,
        "A `step` parameter or `out` field that is no port: an event port without its limit, a port that holds a function, a name used twice",
    ),
    error(
        KIT_OPAQUE,
        "A kit type made or opened by hand: `Site` is made by `site`, `Rng` is given to `step`, a param by `param`",
    ),
    error(
        PARTIAL_BUILDER,
        "A step function that reads a required field of its builder, which may not have been called yet",
    ),
    error(
        FILE_DATA,
        "A data file that is not JSON, or does not decode into its declared type: a load error naming the file and the path",
    ),
    error(
        DATA_NAME,
        "A string a `name ... from` path reaches that is no identifier, is a reserved word or appears twice",
    ),
    error(
        FRAME,
        "A frame, a unit or a tag that does not fit reference/MODULES.md: a bad number of axes, a tag on the wrong type, a unit tagging a point, a tag where no port carries it, a frame named like an imported unit",
    ),
    error(
        BUILTIN_PACKAGE,
        "A package a host holds under the name of a built-in kit package (`workbench`, `units`) and with other text: the kit's own is used",
    ),
    error(
        WB_FILE,
        "A declaration a workbench file may not hold: `language`, `builder`, `name`, `frame`, `file` or `export`, since a workbench file is no package",
    ),
    error(
        PARAM_WRITE,
        "A write through a param's `.value`: a param's value is the host's, so read it into a local to change a copy",
    ),
    error(
        EVENT_MAX_ZERO,
        "An event input with `max 0`: it could never queue an event",
    ),
    error(
        PATH_PLACE,
        "A `Path<T>` place given what is no key path: a path starts at a builder value and goes down by fields and indexes, and may end in a param's `.value`",
    ),
    error(
        PATH_KEPT,
        "A `Path<T>` in a top-level `let` or a Program's state: a path names a place in one built Program, so it is a value of one render",
    ),
    error(
        UI_BLOCK,
        "A `ui` block that is not `pub`, is a second one, names no `language`, holds a word that is no entry, or has a view, frame or preview of the wrong shape",
    ),
    error(
        CONTROL_NAME,
        "A `control` that plays no Event input of `step`, with the nearest input",
    ),
    error(
        CONTROL,
        "A `control` whose kind does not fit the record it plays: its Event input's, or its `to:` target's",
    ),
    error(
        GENERIC_RECORD,
        "A record that declares a type parameter: only functions are generic (the kit `view` package's `Value<T>` is the one generic record)",
    ),
    error(
        PARAM_NAME_CLASH,
        "Two params in reach of one name: a run holds params by name and would play only the first",
    ),
    error(
        PERSIST_PLACE,
        "A `persist` or `keep` field that is not one of the state record's own fields (the type `init` returns): not on another record, not inside a record the state holds",
    ),
    error(
        PERSIST_TYPE,
        "A `persist` field whose type is not plain data: it holds a `Blob`, a function or a `Node`",
    ),
    error(
        PERSIST_OUT,
        "A field marked both `persist` or `keep` and `out` (a kept value is state, an output is not), or both `persist` and `keep`",
    ),
    error(
        WALL_TIME_PARAM,
        "A `WallTime` parameter of `step` that is `inout`, or a second one: `step` takes at most one, read-only",
    ),
    error(
        FILE_CONTROL,
        "A `.file` Control with `to:` or `shows:`, or whose Event input is not `[File max <n>]` or `[File last <n>]`",
    ),
    error(
        FILE_GESTURE,
        "A `pick` or `drop` gesture whose argument is no `.file` Control of the file",
    ),
    error(
        OUTCOME_MISSING,
        "A request pushed on an event output with no event input of its outcome union (a failure outside the Program is a value to handle), or two outputs of one request type, or two inputs of one outcome union",
    ),
    error(
        REQUEST_DIRECTION,
        "A request type taken as an input of `step`, or an outcome type given as an output: the Program sends requests and receives outcomes",
    ),
    error(
        BLOB_MADE,
        "a `Blob` made or changed in code (`Blob(...)`, `.(...)`, a field written): only the host makes a `Blob`",
    ),
    error(
        PERSIST_SIZE,
        "The `persist` fields can write more JSON than the cap allows: bound their lists and maps with a smaller `max`",
    ),
    error(
        HANDLE_MISS,
        "A part's `in`, `out` or `frame` handle names a port, case, declared name, field or frame the part lacks, with the nearest",
    ),
    error(
        HANDLE_TYPE,
        "A value that is no part where `.part(...)` takes one: a part is a top-level `let` of a Program",
    ),
    error(PART_UNUSED, "A Program `let` that no `.part(...)` of a workbench takes"),
    error(
        PART_IS_WORKBENCH,
        "A workbench handed to `.part(...)`: a workbench is no part",
    ),
    error(
        HANDLE_USE,
        "A handle read where only the workbench's steps take one: a function, a `let`, a string",
    ),
    error(
        LANGUAGE,
        "A `language` block whose root, hooks or the shapes of its hooks do not fit reference/MODULES.md",
    ),
    warning(INOUT_NOT_CHANGED, "An `inout` parameter the function never changes"),
    warning(
        FAILS_IGNORED,
        "A private failing function whose every caller ignores the reason: an optional is simpler",
    ),
    warning(UI_FRAME_UNUSED, "A `frame` entry of a `ui` block that no view draws in"),
    warning(
        MATCH_AS_EXPRESSION,
        "A statement `match` whose every arm only assigns one place or only returns: a `match` expression is shorter",
    ),
];

pub fn registry() -> Registry {
    let mut r = Registry::new();
    r.add_all(CODES).expect("codes are unique and well formed");
    r
}
