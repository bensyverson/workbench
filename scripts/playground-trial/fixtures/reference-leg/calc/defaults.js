// @ts-nocheck
// The texts the page starts with: the Controls show them, and the runtime's first state parses them.

export const DEFAULT_GRAMMAR = `# a calculator: statements, the last an expression; a rule named _x leaves no node
program = _ws stmts _ws !.
stmts   = stmt (_sep stmt)*
_sep    = _ [;\\n] _ws
stmt    = let / fn / expr
let     = "let" !_nc _ name _ "=" _ expr
fn      = "fn" !_nc _ name _ "(" _ params? ")" _ "=" _ expr
params  = name (_ "," _ name)* _
expr    = sum
sum     = prod (_ addop _ prod)*
addop   = [+-]
prod    = unary (_ mulop _ unary)*
mulop   = [*/]
unary   = "-" _ unary / power
power   = atom (_ "^" _ unary)?
atom    = number / call / name / "(" _ expr _ ")"
call    = name _ "(" _ args? ")"
args    = expr (_ "," _ expr)* _
number  = [0-9]+ ("." [0-9]+)?
name    = [A-Za-z_] _nc*
_nc     = [A-Za-z0-9_]
_       = [ \\t]*
_ws     = [ \\t\\r\\n;]*
`;

export const DEFAULT_SOURCE = "let r = 2\nfn area(x) = 3 * x ^ 2\nmax(area(r), 10)";
