//! The run's codes. N is the retired JS run module's letter; a code keeps its retired JS run module number where the meaning
//! carries over (the retired JS run module's README, "Codes"), and the new ones start at N021, past the retired JS run module's last.

use wb_base::{Code, Severity};

const fn error(code: &'static str, title: &'static str) -> Code {
    Code {
        code,
        severity: Severity::Error,
        title,
    }
}

pub const N001: &str = "N001";
pub const N004: &str = "N004";
pub const N005: &str = "N005";
pub const N006: &str = "N006";
pub const N008: &str = "N008";
pub const N009: &str = "N009";
pub const N011: &str = "N011";
pub const N012: &str = "N012";
pub const N015: &str = "N015";
pub const N016: &str = "N016";
pub const N017: &str = "N017";
pub const N021: &str = "N021";
pub const N022: &str = "N022";
pub const N023: &str = "N023";
pub const N024: &str = "N024";
pub const N025: &str = "N025";
/// A call the Program uses that the place does not offer (`[host.refuse-up-front]`, bench/HOST.md).
pub const N026: &str = "N026";
/// A kept `persist` value that is not its field's shape now: it is dropped and `init`'s value stays (`[host.persist]`).
pub const N027: &str = "N027";
/// A file or a blob over the cap: one blob over `blobs::MAX_BLOB_BYTES`, or a record's blobs over `MAX_RECORD_BLOB_BYTES`.
pub const N028: &str = "N028";
/// A target entry the run does not apply live: the clock reads it, or a constant needs the Program's `let`.
pub const N029: &str = "N029";

/// Every code this crate gives; the README's Codes table is this list.
pub const CODES: &[Code] = &[
    Code {
        code: N001,
        severity: Severity::Warning,
        title: "A note, not a refusal: records a rebuild could not carry over to the rebuilt Program were dropped",
    },
    error(
        N004,
        "A hook stopped with what is not a trap: the interpreter met a tree it does not run (a kit bug)",
    ),
    error(
        N005,
        "A replay diverged: a state hash differs at an instant, the instants differ, the run stopped elsewhere, or a param's value at the start (or after a rebuild) differs",
    ),
    error(
        N006,
        "The Program's clock is not one: a tick of zero, a negative or non-finite number, or less than a microsecond (`[decide.default-clock]`)",
    ),
    error(
        N008,
        "A param or target input whose value does not fit: for a param, not a number, not whole for a `Param<int>`, or outside its `in:` range; for a target, not a value of the place's type",
    ),
    error(N009, "No Program of that name in the checked files"),
    error(
        N011,
        "An input naming no input of the Program's `step`, or of another kind (an event to a value input, a value to an event input, any input to an output, `t` or `rng`), or no param, or a target that names no place of the builder or a `Param`",
    ),
    error(N012, "An input whose value does not read as the input's type"),
    error(
        N015,
        "A hook trapped (a budget ran out, an index, an overflow, a capacity): the run stops there",
    ),
    error(
        N016,
        "A Program whose clock is a tick or a frame in a run with no clock (`Pacing::None`): T is no time there, so only a `.demand` Program plays",
    ),
    error(
        N017,
        "A param input whose value the build refuses: the constants that read it do not build with it, so the param stays as it was",
    ),
    error(
        N021,
        "An input stamped at or before the last instant run: what is run cannot take it any more",
    ),
    error(
        N022,
        "A Program the run cannot play: it does not build or its language has no `init`; or a workbench wire that names no port or part, or a rebuild that cannot be built",
    ),
    error(
        N023,
        "A step whose value input has no default and no value yet: give it one with a value input at or before the step",
    ),
    error(
        N024,
        "A rebuild input in a run with no source to rebuild from: it was started from a checked program, not from text",
    ),
    error(
        N025,
        "A step left an audio output with a list that is not `block` samples long: nothing is padded or cut, and the run stops at that step (`[audio.block]`)",
    ),
    error(
        N026,
        "A call the Program uses that the place does not offer: the run is refused, naming the capability and where it is offered (`[host.refuse-up-front]`)",
    ),
    Code {
        code: N027,
        severity: Severity::Warning,
        title: "A note, not a refusal: a kept `persist` value is not its field's shape now, so it is dropped and the field keeps what `init` gave (`[host.persist]`)",
    },
    error(
        N028,
        "A file or blob over the cap: one blob over 128 MiB, or the blobs of one record over 256 MiB together; nothing is held or played, and a record past either is not written (`[host.blob-cap]`)",
    ),
    Code {
        code: N029,
        severity: Severity::Warning,
        title: "A note, not a refusal: a target entry is not applied, since the Program cannot take it live: the clock reads it, or a constant needs the Program's `let`",
    },
];
