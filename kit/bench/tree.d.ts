// The syntax tree the Bench parser produces. Every node has `range` (character
// offsets, start inclusive and end exclusive) and `loc` (line from 1, column from
// 0), as in kit/parse's tree. A parenthesized expression is a `Paren` node, so a
// later pass can see the parentheses ([absent.chain-fallback], [decide.narrowing-forms]).

export type { Diagnostic, Edit, Loc, Position } from "../parse/ast.js";
import type { Diagnostic, Loc } from "../parse/ast.js";

export type Range = [number, number];
interface Base { range: Range; loc: Loc }

// ---- tokens (lexer.js) ----

export interface StringPart {
  kind: "text" | "expr";
  value?: string;
  start: number;
  end: number;
  /** For `expr`: the `{` and `}` offsets. */
  open?: number;
  close?: number;
  format?: string;
  formatRange?: Range;
}
export interface Token {
  kind: "ident" | "kw" | "int" | "float" | "string" | "char" | "punct" | "eof";
  text: string;
  start: number;
  end: number;
  /** A newline came before this token. */
  nl: boolean;
  line: number;
  column: number;
  /** The `///` lines directly before this token. */
  doc?: string;
  /** int and float: the number; char: the character. */
  value?: number | string;
  parts?: StringPart[];
}

// ---- types ----

export interface NamedType extends Base { type: "NamedType"; name: string; qualifier: string | null }
export interface OptionalType extends Base { type: "OptionalType"; inner: TypeNode }
export interface ListType extends Base { type: "ListType"; elem: TypeNode; max: Expr | null }
export interface MapType extends Base { type: "MapType"; key: TypeNode; value: TypeNode }
export interface SetType extends Base { type: "SetType"; elem: TypeNode }
export interface TupleType extends Base { type: "TupleType"; items: TypeNode[] }
export interface FuncType extends Base { type: "FuncType"; params: TypeNode[]; ret: TypeNode | null; fails: boolean; failType: TypeNode | null }
export type TypeNode = NamedType | OptionalType | ListType | MapType | SetType | TupleType | FuncType;

// ---- expressions ----

export interface Int extends Base { type: "Int"; value: number; raw: string }
export interface Float extends Base { type: "Float"; value: number; raw: string }
export interface Text extends Base { type: "Text"; value: string }
export interface Interp extends Base { type: "Interp"; expr: Expr; format: string | null }
export interface StringLit extends Base { type: "String"; parts: Array<Text | Interp> }
export interface CharLit extends Base { type: "Char"; value: string }
export interface Bool extends Base { type: "Bool"; value: boolean }
export interface None extends Base { type: "None" }
export interface Ident extends Base { type: "Ident"; name: string }
export interface Arg extends Base { type: "Arg"; label: string | null; inout: boolean; value: Expr }
/** `.case` (args null) or `.case(label: v, ...)`. */
export interface Dot extends Base { type: "Dot"; name: string; args: Arg[] | null }
/** `.(field: v, ...)`. */
export interface AnonRecord extends Base { type: "AnonRecord"; args: Arg[] }
export interface ListLit extends Base { type: "List"; items: Expr[] }
export interface MapLit extends Base { type: "Map"; entries: Array<{ key: Expr; value: Expr }> }
/** `[T]()`, `[K: V]()`, `Set<T>()`. */
export interface Collection extends Base { type: "Collection"; collectionType: ListType | MapType | SetType }
export interface TupleLit extends Base { type: "Tuple"; items: Expr[] }
export interface Paren extends Base { type: "Paren"; expr: Expr }
export interface LambdaParam extends Base { type: "LambdaParam"; name: string; paramType: TypeNode | null }
export interface Lambda extends Base { type: "Lambda"; params: LambdaParam[]; ret: TypeNode | null; body: Expr | Block }
export interface Unary extends Base { type: "Unary"; op: "-" | "!" | "~"; operand: Expr }
export interface Try extends Base { type: "Try"; operand: Expr }
export interface Binary extends Base { type: "Binary"; op: string; left: Expr; right: Expr }
export interface Is extends Base { type: "Is"; operand: Expr; pattern: Pattern }
export interface Member extends Base { type: "Member"; object: Expr; name: string; optional: boolean }
export interface Call extends Base { type: "Call"; callee: Expr; args: Arg[] }
export interface Index extends Base { type: "Index"; object: Expr; index: Expr; default: Expr | null }
export interface Fail extends Base { type: "Fail"; arg: Expr }
export interface IfExpr extends Base { type: "IfExpr"; cond: Expr; then: Expr; else: Expr }
export interface MatchExpr extends Base { type: "MatchExpr"; subject: Expr; arms: MatchArm[] }
/** `a ..< b`, only as a `for`'s source. */
export interface Range_ extends Base { type: "Range"; start: Expr; end: Expr }

export type Expr =
  | Int | Float | StringLit | CharLit | Bool | None | Ident | Dot | AnonRecord | ListLit | MapLit | Collection
  | TupleLit | Paren | Lambda | Unary | Try | Binary | Is | Member | Call | Index | Fail | IfExpr | MatchExpr | Range_;

// ---- patterns ----

export interface Binder extends Base { type: "Binder"; field: string; local: string }
/** `.case`, `.case(a, b: c)`, `Enum.member`, `.ok(v)`, `.failed(e)`. `binders` is null when there are no parentheses. */
export interface CasePattern extends Base { type: "CasePattern"; qualifier: string | null; name: string; binders: Binder[] | null }
export interface LiteralPattern extends Base { type: "LiteralPattern"; value: Int | CharLit | StringLit }
export interface WildcardPattern extends Base { type: "WildcardPattern" }
export type Pattern = CasePattern | LiteralPattern | WildcardPattern;

// ---- statements ----

export interface Block extends Base { type: "Block"; stmts: Stmt[] }
export interface Binding extends Base { type: "Binding"; name: string }
export interface TuplePattern extends Base { type: "TuplePattern"; items: Binding[] }
export interface Let extends Base { type: "Let"; mutable: boolean; pattern: Binding | TuplePattern; declType: TypeNode | null; value: Expr | null }
export interface Assign extends Base { type: "Assign"; op: "=" | "+=" | "-=" | "*=" | "/=" | "%="; target: Expr; value: Expr }
export interface If extends Base { type: "If"; cond: Expr; then: Block; else: Block | If | null }
export interface MatchArm extends Base { type: "MatchArm"; patterns: Pattern[]; body: Expr | Block }
export interface Match extends Base { type: "Match"; subject: Expr; arms: MatchArm[] }
export interface For extends Base { type: "For"; binding: Binding | TuplePattern; iter: Expr; body: Block }
export interface While extends Base { type: "While"; cond: Expr; body: Block }
export interface Break extends Base { type: "Break" }
export interface Continue extends Base { type: "Continue" }
export interface Return extends Base { type: "Return"; value: Expr | null }
export interface ExprStmt extends Base { type: "ExprStmt"; expr: Expr }
export type Stmt = Let | Assign | If | Match | For | While | Break | Continue | Return | ExprStmt;

// ---- declarations ----

export interface Use extends Base { type: "Use"; path: string; isFile: boolean; names: Array<{ name: string; as: string | null; range: Range }> | null }
export interface Param extends Base { type: "Param"; name: string; paramType: TypeNode; inout: boolean; default: Expr | null }
export interface Field extends Base { type: "Field"; name: string; fieldType: TypeNode; default: Expr | null }
export interface FnDecl extends Base {
  type: "FnDecl"; name: string; pub: boolean; doc: string | null; typeParams: string[]; params: Param[];
  ret: TypeNode | null; fails: { errorType: TypeNode | null } | null; body: Block;
}
export interface RecordDecl extends Base { type: "RecordDecl"; name: string; pub: boolean; doc: string | null; fields: Field[] }
export interface EnumMember extends Base { type: "EnumMember"; name: string }
export interface EnumDecl extends Base { type: "EnumDecl"; name: string; pub: boolean; doc: string | null; members: EnumMember[] }
export interface UnionCase extends Base { type: "UnionCase"; name: string; fields: Field[] }
export interface UnionDecl extends Base { type: "UnionDecl"; name: string; pub: boolean; doc: string | null; cases: UnionCase[] }
export interface AliasDecl extends Base { type: "AliasDecl"; name: string; pub: boolean; doc: string | null; aliasOf: TypeNode }
export interface ConstDecl extends Base { type: "ConstDecl"; name: string; pub: boolean; doc: string | null; declType: TypeNode | null; value: Expr }
export type Decl = FnDecl | RecordDecl | EnumDecl | UnionDecl | AliasDecl | ConstDecl;

export interface BenchFile extends Base { type: "File"; edition: number | null; uses: Use[]; decls: Decl[] }

/** What `parseBench` returns; `tree` is present even when `ok` is false (best effort). */
export interface ParseResult { ok: boolean; tree: BenchFile; diagnostics: Diagnostic[] }
