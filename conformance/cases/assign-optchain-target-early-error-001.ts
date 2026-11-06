// §13.15.1 / §13.4.1 — an OptionalExpression has AssignmentTargetType
// invalid wherever the `?.` sits in the chain, so writing to one is an
// early SyntaxError for `=`, the compound and logical forms, updates and
// destructuring slots. Parentheses end the chain (§13.3.9): `(a?.b).c`
// is a member access of a parenthesized expression and a valid target.
function caught(fn: () => void): boolean {
  try {
    fn();
    return false;
  } catch (e) {
    return e instanceof SyntaxError;
  }
}

var a = { b: { c: 1 } };
console.log(caught(() => eval("a?.b = 1;")), caught(() => eval("(a?.b) = 1;")));
console.log(caught(() => eval("a?.b.c = 1;")), caught(() => eval("a?.b.c += 1;")));
console.log(caught(() => eval("a?.b.c ??= 1;")), caught(() => eval("a?.['b'].c = 1;")));
console.log(caught(() => eval("a?.b.c++;")), caught(() => eval("--a?.b.c;")));
console.log(caught(() => eval("[a?.b.c] = [1];")), caught(() => eval("({ x: a?.b.c } = { x: 1 });")));
console.log(caught(() => eval("[...a?.b.c] = [];")), caught(() => eval("[(a?.b.c)] = [1];")));

(a?.b).c = 2;
(a?.b).c += 3;
console.log(a.b.c);
