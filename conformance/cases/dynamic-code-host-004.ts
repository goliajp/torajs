// §20.2.1.1 `Function(...)` named directly with an argument that is not
// a compile-time constant: the source is known only at run time, so
// the call runs CreateDynamicFunction (ToString of every argument in
// order, steps 8–10) and then HostEnsureCanCompileStrings (§19.2.1.2),
// which in a program that carries no compiler refuses it with an
// EvalError. All-constant arguments are still assembled at compile
// time. bun compiles the runtime source, so the expected output is
// written from the spec plus that refusal.
function f(s: string) {
  try {
    return Function(s);
  } catch (e) {
    return e instanceof EvalError;
  }
}
console.log(f("x"));

function g(p: string) {
  try {
    return new Function(p, "return 1");
  } catch (e) {
    return e instanceof EvalError;
  }
}
console.log(g("a"));

try {
  Function(Symbol());
} catch (e) {
  console.log("symbol", e instanceof TypeError);
}

const order: string[] = [];
const arg = (n: string) => ({
  toString() {
    order.push(n);
    return n;
  },
});
try {
  Function(arg("a"), arg("b"), arg("return a"));
} catch (e) {
  console.log(e instanceof EvalError, order.join(","));
}

try {
  Function("a", { toString() { throw 9; } });
} catch (e) {
  console.log("abrupt", e);
}

const add = Function("a", "b", "return a + b");
console.log(add(2, 3));
