// The Definition API's types: what defineDialect and defineGrammar take, the tagged helper values,
// the Dialect value, and the diagnostics. The spec is scripts/define-trial/docs/api-draft.md.

import type { TAG } from "./tags.js";
import type { Environment, FnSig, SlotRef } from "../lower/environment.js";
import type { Type } from "../ir/ir.js";
import type { Diagnostic, Loc } from "../parse/ast.js";
import type { UnitDecl, Spelling } from "../dialects/fields/decls.js";

export type VectorTag = { [TAG]: "vector"; n: unknown; elem: unknown; options: unknown };
export type ScalarTag = { [TAG]: "scalar"; of: unknown; options: unknown };
export type ExactTag = { [TAG]: "exact" };
export type ToleranceTag = { [TAG]: "tolerance"; figure: unknown };
export type ListTag = { [TAG]: "list"; of: unknown; max: unknown };
export type OptTag = { [TAG]: "opt"; of: unknown };
export type StructTag = { [TAG]: "struct"; fields: unknown; options: unknown };
export type UnionTag = { [TAG]: "union"; of: unknown[] };
export type EnumTag = { [TAG]: "enum"; values: unknown };
export type ObjectTag = { [TAG]: "object"; label: unknown; members: unknown };
/** The argument specs. `as` is the record key a trailing `{ as }` named; `opts` that object, kept for validation. */
interface SpecBase { count: number; as: string | undefined; opts: unknown }
/** `within`: the construct whose nearest enclosing instance the name is unique in (absent: the whole Program). */
export type NameTag = { [TAG]: "name"; ns: unknown; within: unknown } & SpecBase;
export type RefTag = { [TAG]: "ref"; ns: unknown } & SpecBase;
export type DataTag = { [TAG]: "data"; shape: unknown } & SpecBase;
export type LambdaTag = { [TAG]: "lambda"; convention: unknown } & SpecBase;
export type RestTag = { [TAG]: "rest"; spec: unknown } & SpecBase;
export type ProgramTag = { [TAG]: "program"; ns: unknown; count: number; opts: unknown };
export type HandleTag = { [TAG]: "handle"; sides: unknown; count: number; opts: unknown };
export type OneOfTag = { [TAG]: "oneOf"; of: unknown[] };
export type RecordOfTag = { [TAG]: "recordOf"; of: unknown };
/** `opts`: the trailing `{ min }`, kept for validation; `count`: how many shapes it was given. */
export type ListOfTag = { [TAG]: "listOf"; of: unknown; count: number; opts: unknown };
export type Tagged = VectorTag | ScalarTag | ExactTag | ToleranceTag | ListTag | OptTag | StructTag | UnionTag | EnumTag | ObjectTag
  | NameTag | RefTag | DataTag | LambdaTag | RestTag | OneOfTag | RecordOfTag | ListOfTag | ProgramTag | HandleTag;

/** A type as a definition writes it: a name, or a helper's value. */
export type TypeDef = string | Tagged;

export interface IntrinsicDef {
  params: TypeDef[];
  returns: TypeDef;
  minArgs?: number;
  rest?: TypeDef;
  numeric?: "number" | "vector";
  componentwise?: boolean;
  /** On numbers; an argument that is no number (a sampler's image) is passed whole, and a vector result is an array of its components. */
  ref: (...args: any[]) => number | number[];
  spell: Record<string, string | Spelling>;
}

export type LibraryDef = { fn: string } | { const: string };

/**
 * A slot convention as declared: static, or a function of where the lambda sits. `may` lists the effects its lambda
 * may have, as patterns (`"write Plant"`, `"bump Totals"`, `"rng"`, `"read Totals.n"`); absent, none.
 */
export interface ConventionDef { params: TypeDef[]; returns: TypeDef | "infer"; space: string; may?: string[]; /** `"block"`: an expression body is an L error. */ body?: "block"; /** `"cpu"`: its lambdas run in the CPU tier (loops, recursion and growable lists under run-time budgets); default Bench. */ tier?: "bench" | "cpu" }
export type ConventionFn = (ref: DefineSlotRef, program: Record<string, unknown>, state: unknown) => ConventionDef | string;

/** What a slot convention function receives: the core SlotRef plus the call's position. */
export interface DefineSlotRef extends SlotRef {
  /**
   * The call's position among its instance's calls of the same slot, from 0: the `#<n>` of its Ref id (per slot since
   * 2026-11-27, leaf IlUYzu; before, it counted the instance's calls across every slot).
   */
  index?: number;
  /** The lambda's key inside a `recordOf`; else the declared name when the slot's first argument is a `name()`. */
  key?: string;
}

/**
 * What `environment(program)` returns: objects (members merge into declared ones), globals, and `state`: the fields
 * the Program's declarations add to the Dialect's extensible state struct, in state types.
 */
export interface EnvironmentAddition {
  objects?: Record<string, { label?: string; members?: Record<string, unknown> }>;
  globals?: Record<string, TypeDef>;
  state?: Record<string, TypeDef>;
}

/** A space: pure (its lambdas change nothing), or an instance space (each lambda is handed one `instance` and may change only it). */
export type SpaceDef = { pure: true } | { instance: string };

/**
 * A declared object. A member is a type, `{ value, size?, write?, bump? }`, `{ fn, effects? }` or `{ keyed }`;
 * `call` makes the object itself callable, with `effects` saying what calling it does.
 */
export interface ObjectDef {
  label?: string;
  members?: Record<string, unknown>;
  call?: { params: TypeDef[]; returns: TypeDef; minArgs?: number; rest?: TypeDef };
  effects?: string[];
  /** Members a lambda may not use, each with why: a lambda that does gets the message instead of "has no member" (L002). A name here may not also be a member (D007). */
  rejected?: Record<string, { message: string; tip?: string; fix?: string }>;
}

export interface DialectDef {
  name: string;
  /** Required with `slots`; a data-only Dialect (no lambdas) leaves it out, and it is "f64". */
  numberType?: "f32" | "f64";
  types?: Record<string, Tagged>;
  /** Required with `slots`; left out, there are none. */
  spaces?: Record<string, SpaceDef>;
  objects?: Record<string, ObjectDef>;
  globals?: Record<string, TypeDef>;
  intrinsics?: Record<string, IntrinsicDef>;
  library?: Record<string, LibraryDef>;
  conversions?: Record<string, "f32" | "f64">;
  list?: Record<string, unknown>;
  queries?: string[];
  /** Required with `slots`; left out, there are none. */
  targets?: Record<string, { accepts: "*" | string[]; compare: ExactTag | ToleranceTag }>;
  /** The slot conventions lambdas run under; left out, the language has no lambdas. */
  slots?: Record<string, ConventionDef | ConventionFn>;
  /** What a constant may call: `"pure"` lets it call a pure helper; `"none"`, the default, forbids every call. */
  constants?: { calls: ConstantCalls };
  environment?: (program: Record<string, any>) => EnvironmentAddition;
  /** What a helper may do: reads only. Absent, a read of each instance space's object. */
  helpers?: { may?: string[]; check?: HelperCheck };
  /** The text view: the Dialect's screen and state as characters, sized for a model. What `state` is, the Dialect says. Required (D020). */
  /** The text view; required beside `state`. A Dialect with no state may leave it out, and its text is "". */
  text?: (state: any) => string;
  /**
   * The RUN's state: the shape of the value `text(state)` and the UI's views are handed. Not a Grammar construct's build-time state.
   * A plain object of member types in this Dialect's vocabulary ("f64", "bool", "str", a declared vector or scalar, enumOf, opt, list(of, max)); write a nested object as struct({ … }). Optional; malformed is D023.
   */
  state?: Record<string, TypeDef>;
  /** The object a lambda reads the Program's params through, the name it reads it by, and the members known only at run time, which build-time code may not read (B014). */
  params?: { object: string; name: string; runtime?: string[] };
  /** What the Dialect offers and accepts across a seam: its outputs and inputs, in seam types (kit/seam). */
  ports?: { out?: Record<string, OutPortDef>; in?: Record<string, InPortDef> };
  /** The coordinate spaces and units the Dialect measures in, by name. The kit's `s` (seconds) needs no declaring. */
  frames?: Record<string, FrameDef>;
  /** The edges between the Dialect's own frames, from the built record. */
  edges?: (record: Record<string, any>) => Array<{ from: string; to: string; scale: number | number[]; offset?: number | number[] }>;
  /** The object a lambda reads the value inputs through, and the global it reads it by (`inp.radius`). */
  inputs?: { object: string; name: string };
}

/** One output port as written: a value output reads the run's state by a path or a value lambda; an Event output has no `from` (a runtime pushes its records). */
export interface OutPortDef { seam: string; from?: string | ((s: any) => unknown); note?: string }
/** One input port as written. A value input has a `default` or `required: true`; an Event input a `delivery` and, when lambdas read its record, a `record`. */
export interface InPortDef { seam: string; note?: string; default?: unknown; required?: true; type?: string; delivery?: Delivery; record?: { name: string; slots: string[] } }
/** How an Event input takes its records: every one (the default), or only the newest n. */
export type Delivery = "reliable" | { keepLast: number };
/** One frame as written: a unit (1 dims) or a space (2 or 3), its note, and optionally the box it spans for a built record. */
export interface FrameDef { dims: 1 | 2 | 3; note: string; extent?: (record: Record<string, any>) => { min: number[]; max: number[] } }

/** One output port, parsed. */
export interface OutPort { name: string; seam: import("../seam/seam.js").Seam; seamText: string; from?: string | Function; declared?: Function; note: string | null }
/**
 * A port with members, one per name the Program declares in `of` (`each`), or one per input of a Program held in `of`
 * that it names with a handle (`to`, whose members each take that input's seam, so it has none of its own). A family
 * of inputs has what an input has.
 */
export interface Family { name: string; family: "each" | "to"; of: string; seam: import("../seam/seam.js").Seam | null; seamText: string | null; note: string | null; default?: unknown; required?: boolean; delivery?: Delivery }
/** One member of a family for a Program: a `to` member has the input it names (`member` too, for one of an input family). */
export interface FamilyMember { to?: { part: string; side: "in"; name: string; member?: string } }
/** What lowering hands on of a Program's families: every family the Dialect declares, its members by name. */
export interface LoweredFamilies { out: Record<string, Record<string, FamilyMember>>; in: Record<string, Record<string, FamilyMember>> }
/** One input port, parsed. */
export interface InPort { name: string; seam: import("../seam/seam.js").Seam; seamText: string; note: string | null; default?: unknown; required: boolean; delivery?: Delivery; record?: { name: string; slots: string[] } }
/** One frame, parsed. */
export interface Frame { name: string; dims: 1 | 2 | 3; note: string; extent: Function | null }
/** What a Dialect declares at its seams, parsed. */
export interface Seams { out: Record<string, OutPort>; in: Record<string, InPort>; families: { out: Record<string, Family>; in: Record<string, Family> }; frames: Record<string, Frame>; edges: Function | null; inputs: { object: string; name: string } | null }
/** An Event input's record as lambdas read it: the global's name, the slot conventions that see it, its fields' local types. */
export interface EventRecord { input: string; name: string; slots: string[]; members: Record<string, unknown> }

/** Which top-level helpers lowering checks: `"called"` (the default) those a lambda reaches, `"all"` every function, reached or not (their parameters then stay untyped, so what they do through one is not checked). */
export type HelperCheck = "called" | "all";

/** What a Dialect's constants may call. Stores and emits stay forbidden either way. */
export type ConstantCalls = "none" | "pure";

/** One intrinsic as the backends read it: the shape of kit/dialects/fields/intrinsics.js entries, one spelling per target. */
export interface Intrinsic {
  sig: FnSig;
  /** On numbers; an argument that is no number (a sampler's image) is passed whole, and a vector result is an array of its components. */
  ref: (...args: any[]) => number | number[];
  componentwise?: boolean;
  [target: string]: unknown;
}

export type Compare = { kind: "exact" } | { kind: "tolerance"; figure: number };

/**
 * One place a run's state does not fit its declaration: the path ("" for the root) and what was expected. `outside`
 * marks a field in the extensible struct that the Program does not declare (a run reports it as N003).
 */
export interface StateMismatch { path: string; message: string; outside?: true }

/** What defineDialect returns. */
export interface Dialect {
  readonly name: string;
  readonly numberType: "f32" | "f64";
  readonly def: DialectDef;
  readonly intrinsics: Record<string, Intrinsic>;
  readonly library: UnitDecl[];
  readonly targets: Record<string, { accepts: "*" | string[]; compare: Compare }>;
  /** The text view, as the definition gave it; with `state` declared it first checks its argument and throws an error naming the paths that do not fit. */
  text(state: any, program?: Record<string, any>): string;
  /** The declared run's state, as written (absent when the Dialect declares none). */
  readonly state?: Record<string, TypeDef>;
  /** The declared run's state as a core Type (a struct), for lowering lambdas that read it. */
  readonly stateType?: Type;
  /** Every place `value` does not fit the declared state, by path (`player.x`, `bodies[1].mass`); [] when it fits. Present only with `state`. */
  readonly checkState?: (value: unknown, program?: Record<string, any>) => StateMismatch[];
  /** The run's state for one Program: `stateType` with the Program's fields added to the extensible struct (stateType itself when there is none). Present only with `state`. */
  readonly stateTypeFor?: (program: Record<string, any>) => Type;
  /** The fields one Program adds to the run's state, as environment(program) declares them ({} when none). */
  stateFields(program: Record<string, any>): Record<string, unknown>;
  /** The ports, frames, edges and inputs the Dialect declares, parsed (empty when it declares none). */
  readonly seams: Seams;
  /** Where defineDialect was called: a seam problem found when a Program lowers is placed there. */
  readonly site: { file: string; loc: import("../parse/ast.js").Loc };
  /** The Library units the sources use, in dependency order. */
  libraryFor(sources: string[]): UnitDecl[];
  /** The Environment for one Program record; `states` gives each stateful lambda's construct state, by slot id. */
  environment(program: Record<string, any>, states?: Map<string, unknown>): Environment;
}

/** A problem in a definition: where in it (a path of keys), what, and the fix. */
export interface DefineDiagnostic {
  code: string;
  severity: "error";
  message: string;
  tip: string;
  path: Array<string | number>;
  /** A U007 inside a lambda: the line within that lambda (1-based) the problem is on. */
  line?: number;
  /** The define call's place in the author's file. */
  file: string;
  loc: Loc;
}

/** A diagnostic of the generated builder: the kit's shape, at the builder call, plus its file. */
export interface BuildDiagnostic extends Diagnostic {
  file: string;
  /** The argument it is about: a position, or a path into it. */
  arg?: number | Array<string | number>;
  /** The mechanical replacement text, when there is one (no range: the builder does not read the file). */
  fix?: string;
  /** The construct instance and slot a step's `ctx.error` refused. */
  on?: string;
  slot?: string;
  /** The Runtime Lambda it is about, on a refusal found when lowering (B011). */
  ref?: DefineSlotRef;
  /** The Runtime Lambda a B007, B008, B012 or B013 is about: its source, and the place inside it when known (the first line is 1). */
  lambda?: { src: string; loc?: Loc };
}

/**
 * What a host passes to `.check(options)` and `.build(options)`: the Program file's module scope.
 * `scope` is its top-level bindings by name (a lambda's free name one of them holds resolves into the record's
 * units: an arrow function as a helper, plain data as a constant); `sources` each top-level declaration's
 * initializer text by name (`topLevelBindings(text)`, and `topLevelFunctions(text)` for `function` declarations), since an arrow is a helper only when its text is its
 * declaration's (else B012: another function made it, and its closure is lost); `buildTime` the names the file
 * declares only inside build-time code (`buildTimeNames(text)`), which a lambda reading one is told it cannot
 * see (B013).
 */
export interface BuildOptions {
  scope?: Record<string, unknown>;
  sources?: Record<string, string>;
  /** Where each helper's text starts in the Program file (`helperPlaces(text)`), by name: its line (the first is 1), its column (the first is 0) and the text. A diagnostic about a helper whose own text this is (its `lambda.loc` is inside it) is reported at that place in the file; with no place for it, or another text, it is reported at the call that reaches it (for a lowering's, the Program's opening). */
  places?: Record<string, { src: string; line: number; column: number }>;
  buildTime?: string[];
  /** The subset of `buildTime` the file binds as a `const`/`let`/`var`, `catch` or loop variable (`buildTimeBindings(text)`): such a name is a build-time local even when another lambda also has a parameter of it, so B013 keeps its build-time wording. Absent, a name that is another lambda's parameter is told so. */
  buildTimeBindings?: string[];
  /** The keyword each top-level binding is declared with (`topLevelBindings` gives `const` and `let`, `topLevelFunctions` `function`), copied onto the units as `keyword`, so a Dialect's root `check` can refuse a top-level `let`. Absent, a unit has no `keyword`. */
  keywords?: Record<string, "const" | "let" | "function">;
  /** Names to treat as declared at the top level and again below it; a lambda that reads one is B013, since its text cannot say which it means. A host that has the file's text passes `file` instead, which is exact for a Runtime Lambda's own parameters; given both, either refuses. */
  shadowed?: string[];
  /** The Program file's source text (`moduleScope` passes it). The builder runs the shadow scan on it (`buildTimeShadows(file, handed)`), leaving out the Runtime Lambdas it was handed as functions, so a lambda's own parameter beside a query callback shadows nothing; a name another function or build code declares again is B013 when a lambda reads it. Throws a ScanError when the text does not parse. */
  file?: string;
}

/** What a slot's or construct's `check` receives besides the call or record. */
export interface CheckContext {
  /** The record so far (at `.build()`, the whole record). */
  program: Record<string, any>;
  /** The construct's state before the call; undefined at build, since state needs lowering (see README). */
  state: unknown;
  error(code: string, message: string, options?: ErrorOptions | string): void;
  /** As `error`, but a warning: reported with the errors, and nothing is stopped by it. */
  warn(code: string, message: string, options?: ErrorOptions | string): void;
  /**
   * What the Programs this Program holds declare, by name: `{ name, dialect, out, in, frame, edges, param, view }`, a port as
   * data (`{ seam, kind, fields?, note }`, an input also `required`, `default?`, `delivery?`), never a record. A slot's check sees the Programs handed over before its
   * call and those its own arguments name; a construct's sees all. A read by a name that is not there is refused (D037).
   */
  readonly programs: Record<string, HeldProgram>;
  /** Every value of a named shape in the arguments of a slot's calls, parents before children: in a slot's own check, its call's (no argument); in a construct's, those of every call of the slot named. A call whose argument did not fit its shape gives none. */
  nodes(slot?: string): import("./tree.js").Node[];
}

/** A field of a port's record seam, as `ctx.programs` gives it: its type as seam text, its default, an enum's values. */
export interface HeldField { type: string; default?: unknown; options?: readonly string[] }
/** A port of a held Program, as data: its seam as text, whether it is an Event or a value port, a record seam's fields. */
export interface HeldPort {
  seam: string; kind: "event" | "value"; fields?: Record<string, HeldField>; note: string;
  /** An input's only. `default`: a value input that has one. `delivery`: an Event input's. */
  required?: boolean; default?: unknown; delivery?: "reliable" | { keepLast: number };
}
/** One held Program in `ctx.programs`: what its language declares, and the params it declares. Never its record. */
export interface HeldProgram {
  name: string; dialect: string;
  out: Record<string, HeldPort>; in: Record<string, HeldPort>;
  /** `extent`: the box the frame spans for the Program as built, on a frame that declares one. */
  frame: Record<string, { dims: number; extent?: { min: number[]; max: number[] } }>;
  /** The Dialect's own edges between its frames, for the Program as built. */
  edges: Array<{ from: string; to: string; scale: number[]; offset: number[] }>;
  param: Record<string, any>; view: Record<string, any>;
}

/**
 * What a check's or a step's `ctx.error` takes after the code and message (a string is taken as `{ tip }`):
 * the tip, the argument it is about (a did-you-mean against `suggest` when that argument is a string), and a
 * mechanical replacement (the tip defaults to `write <fix>`).
 */
export interface ErrorOptions {
  tip?: string; arg?: number | Array<string | number>; suggest?: string[]; fix?: string;
  /** A construct's or slot's check only: place the error at a call of the construct instance being checked (its own calls, not a parent's or a child's), instead of the construct's opening call (a slot's own check: instead of its call). `slot` is the call's slot; `name` picks the call whose name() argument is that name, `index` its position among that slot's calls (the first by default). No such call throws, as an `at` with no `slot` does. */
  at?: { slot: string; name?: string; index?: number; arg?: number; path?: Array<string | number> };
}

export interface SlotDef {
  kind: "decl" | "unit";
  args?: Tagged[];
  unit?: "fn" | "const";
  once?: boolean;
  required?: boolean;
  as?: string;
  check?: (call: { slot: string; args: any[] }, ctx: CheckContext) => void;
}

/** What `step` receives besides the state, the call and the inferred types. */
export interface StepContext {
  /** The record, as init's `program`. */
  program: Record<string, any>;
  /** Another stateful instance's final state, by instance name, as init's `stateOf`; a loop through it is B010. */
  stateOf(name: string): any;
  /** Refuses this call with the Dialect's own code, pinned at the call, as a check's does. The state `step` returns still applies. */
  error(code: string, message: string, options?: ErrorOptions | string): void;
}

export interface StateDef {
  init(opened: Record<string, any>, ctx: { program: Record<string, any>; stateOf(name: string): any }): any;
  step(state: any, call: { slot: string; args: any[] }, inferred: any, ctx: StepContext): any;
  names?: Record<string, (state: any) => string[]>;
}

export interface ConstructDef {
  opens?: Tagged[];
  parent?: string;
  /** A child construct its parent must open at least once (B005 when a parent instance has none). */
  required?: boolean;
  slots?: Record<string, SlotDef>;
  record?: "calls";
  state?: StateDef;
  /** A stateless construct's namespaces, each a function of its record and other instances' final states; its refs into them are checked when lowered (B003). */
  names?: Record<string, (record: Record<string, any>, ctx: { program: Record<string, any>; stateOf(name: string): unknown }) => string[]>;
  rejected?: Record<string, { message: string; tip?: string; fix?: string }>;
  check?: (record: Record<string, any>, ctx: CheckContext) => void;
}

export interface GrammarDef {
  root: string;
  constructs: Record<string, ConstructDef>;
  /** Shapes by a name of the author's, written wherever a kit shape name may be; a named shape may hold itself. An entry may be `data(shape, { depth })`. */
  shapes?: Record<string, unknown>;
  /** The root slot that declares the Program's params (name, declaration with its `value`), which `run` reads them from. */
  params?: { slot: string };
}

/** What defineGrammar returned: the builder function, with its Dialect and definition. */
export type GrammarBuilder = ((...args: unknown[]) => any) & { dialect: Dialect; grammar: GrammarDef; lower: (record: Record<string, any>) => import("./lower.js").Lowered };

/** The UI declaration `defineUI` takes: what is left after the generated views. The run's state is not here; the Dialect declares it. A value is a path into the Dialect's state ("bounds.width") or a lambda `(s, $) => …` (a table column's: `(row, s, $) => …`). */
export interface UIDef {
  /** The package's web views, by name (none: the package is shown by its Dialect's `text`): `{ element: "<pkg>-<tag>", module: "./<file>.js", label?, frame?, hits?, reads? }` (`hits`: one of `VIEW_HITS`). A view's element is handed one `snapshot` whenever the shown instant changes; `reads` are lambdas `(s, $) => <value>` whose values it carries. */
  views?: Record<string, Record<string, unknown>>;
  /** Where the views go when the package is shown alone: `tabs(...)`, `split(direction, fractions, ...)` or `stack(...)` over the views' names and the generated views' (`GENERATED_VIEWS`). */
  layout?: unknown;
  /** The declared Controls, by the name of the Event input each plays (or, with `to`, part-local): `{ kind, label?, … }`, a kind from the closed table (ui/controls.js). */
  controls?: Record<string, Record<string, unknown>>;
  /** Draggable handles a view draws, each bound to a target: `{ each?, kind, at, to, axis?, center?, unit?, step?, label?, frame? }`: `axis` is required by a `length` Grip and `center` by `rotate` and `scale` (U018); `at`, `to`, `axis` and `center` are lambdas. */
  grips?: Record<string, Record<string, unknown>>;
  /** Trusted functions the host runs: `{ label, module: "./<file>.js", export: "<name>", gives: "file" | "edits" }`. */
  actions?: Record<string, Record<string, unknown>>;
  /** Your panels by id: `{ title, body: [readouts] }`, a readout being a `stat`, `check`, `table`, `plot`, `runs` or `text`. */
  tiles?: Record<string, Record<string, unknown>>;
  /** Marks on the generated `traces` and `params` views. */
  annotate?: Record<string, Record<string, Record<string, unknown>>>;
}

/** One declared Control as the UI holds it. */
export interface UIControl {
  readonly kind: string;
  /** The record seam it makes: `Event<{ … }>`, with `key: str` when it is keyed. */
  readonly seam: string;
  readonly records: "state" | "delta";
  readonly perFrame: number;
  /** The Event input it plays, by its name; null when it is part-local (it has `to` and no input). */
  readonly input: string | null;
  readonly local: boolean;
  readonly keyed: boolean;
  readonly label?: string;
  readonly latency?: "direct";
  readonly decl: Readonly<Record<string, any>>;
}

/** What a host passes defineUI beyond the declaration. */
export interface UIOptions {
  /** A package file's text by its `"./<file>.js"` path, or null when it is not a readable file. A host that cannot read files omits it, and the custom element module checks (a module that exists and defines its tag) are skipped. */
  moduleText?: (path: string) => string | null;
}

/** What defineUI returns: the checked, frozen UI. */
export interface UI {
  readonly package: string;
  readonly builder: GrammarBuilder;
  readonly dialect: Dialect;
  /** The declared views, by name (none: `{}`), each `{ element, module, label?, frame?, reads? }`. */
  readonly views: Readonly<Record<string, Readonly<Record<string, any>>>>;
  /** The declared layout, as `tabs`, `split` or `stack` made it (or one view's name); absent when the UI declares none. */
  readonly layout?: unknown;
  readonly controls: Readonly<Record<string, UIControl>>;
  readonly grips: Readonly<Record<string, Readonly<Record<string, any>>>>;
  readonly actions: Readonly<Record<string, Readonly<Record<string, any>>>>;
  readonly tiles: Readonly<Record<string, Readonly<Record<string, unknown>>>>;
  readonly annotate: Readonly<Record<string, unknown>>;
  /**
   * Lowers every UI lambda through kit/lower against one Program's record (what `run` or `.build()` gives): an
   * implied pure space (any effect is L004), `s` the Dialect's state Type, `$` its params object as
   * environment(program) fills it, a column's `row` the item Type of its table's list, and each key's result Type
   * (badIf, expect: bool; value, max, y: a number; a stat's or column's value: a number or str; a text's value: str;
   * badge: str or null; tone: one of the tones or null). Kernels by id (`tiles.live.body[0].badIf`,
   * `annotate.params.rate.badge`); each diagnostic carries the `id`, `path`, `tile` (null in annotate) and `key` it came from.
   */
  lower(record: Record<string, any>): import("./ui/lower.js").UILowered;
  /**
   * Lowers every UI lambda against one Program's record (as `lower`), then emits and instantiates each Kernel as
   * kit/run does a Program's: `evaluate(state, $)` gives every tile's components and every annotation as data,
   * `value(id, ...args)` one value by its id, `annotation(view, key, state, $)` one key's marks, `reads(view, state, $)`
   * one view's reads by name (a failed one is `{ error }` at its key).
   */
  compile(record: Record<string, any>): import("./ui/compile.js").UICompiled;
}

/** One view of a tool: a panel file of its package, and what a tab shows. */
export interface ToolView {
  readonly panel: string;
  readonly label?: string;
}

/** The declaration `defineTool` takes: the facts its views are handed, what they may do, and the views. */
export interface ToolDef {
  reads?: string[];
  acts?: string[];
  views: Record<string, ToolView>;
}

/** `<tool>.view.<view>`: what a workbench file places. A view there is none of carries `has`, the views there are. */
export type ToolViewRef = { tool: string; view: string; panel?: string; label?: string; has?: string[] };

/** What defineTool returns: the checked, frozen tool. */
export interface Tool {
  readonly name: string;
  readonly reads: readonly string[];
  readonly acts: readonly string[];
  readonly views: Readonly<Record<string, ToolView>>;
  readonly view: Readonly<Record<string, ToolViewRef>>;
}
