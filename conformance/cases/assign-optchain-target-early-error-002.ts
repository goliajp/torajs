// §13.15.1 / §13.4.1 / §14.7.5.1 — a chain that goes on past an optional
// call (`a?.().c`, `a?.()[0]`) is still an OptionalExpression, so it has
// AssignmentTargetType invalid: writing to it is an early SyntaxError for
// `=`, the compound and logical forms, updates, destructuring slots and a
// for-in / for-of head. Parentheses end the chain (§13.3.9), so
// `(a?.()).c` and `(a?.b()).c` are member accesses and valid targets.
function caught(fn: () => void): boolean {
  try {
    fn();
    return false;
  } catch (e) {
    return e instanceof SyntaxError;
  }
}

var a = () => ({ c: 1 });
var o = { b: () => ({ c: 1 }) };
console.log(caught(() => eval("a?.().c = 1;")), caught(() => eval("a?.()[0] = 1;")));
console.log(caught(() => eval("a?.().c += 1;")), caught(() => eval("a?.().c ??= 1;")));
console.log(caught(() => eval("a?.().c++;")), caught(() => eval("--a?.().c;")));
console.log(caught(() => eval("[a?.().c] = [1];")), caught(() => eval("({ x: a?.().c } = { x: 1 });")));
console.log(caught(() => eval("for (a?.().c of [1]) {}")), caught(() => eval("for (o?.b.c in { x: 1 }) {}")));
console.log(caught(() => eval("for (o?.b() of [1]) {}")), caught(() => eval("for (o?.b().c of [1]) {}")));

const r = { c: 0 };
const f = () => r;
const p = { b: () => r };
(f?.()).c = 2;
(p?.b()).c += 3;
for ((f?.()).c of [4]) {}
console.log(r.c);
[(p?.b()).c] = [7];
(f?.()).c++;
console.log(r.c);
