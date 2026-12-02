// The text each box starts with. Shared by the UI (a Control's `value`) and the runtime (init).
export const START_SOURCE = `let rate = 0.07
fn area(r) = 3.14159 * r ^ 2
fn hyp(a, b) = sqrt(a ^ 2 + b ^ 2)

let r = 2.5
area(r) * (1 + rate) + hyp(3, 4) - max(1, 2, 3)
`;

export const START_GRAMMAR = `# A calculator with variables and functions. The first rule is where parsing starts.
Program  = Blank Stmt (Sep Stmt)* Blank !.
Stmt     = Let / Fn / Expr
Let      = "let" !IdChar Sp Name Sp "=" Sp Expr
Fn       = "fn" !IdChar Sp Name Sp "(" Sp Params Sp ")" Sp "=" Sp Expr
Params   = Name (Sp "," Sp Name)*

# '^' binds tighter than '*' '/', which bind tighter than '+' '-'.
# A unary '-' binds looser than '^', so -2 ^ 2 is -4; '^' is right-associative.
Expr     = Sum
Sum      = Term (Sp AddOp Sp Term)*
Term     = Unary (Sp MulOp Sp Unary)*
Unary    = "-" Sp Unary / Power
Power    = Atom (Sp "^" Sp Exponent)?
Exponent = "-" Sp Exponent / Power
Atom     = Number / Call / Name / Parens
Parens   = "(" Sp Expr Sp ")"
Call     = Name "(" Sp Args Sp ")"
Args     = Expr (Sp "," Sp Expr)*
AddOp    = "+" / "-"
MulOp    = "*" / "/"

Number   = [0-9]+ ("." [0-9]+)?
Name     = [A-Za-z_] [A-Za-z0-9_]*
IdChar   = [A-Za-z0-9_]

# Statements are separated by a newline or a ';'.
Sep      = Sp [\\n;] Blank
Blank    = [ \\t\\n]*
Sp       = [ \\t]*
`;
