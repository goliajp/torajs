// §20.2.1.1.1 CreateDynamicFunction through the Function constructor
// reached as a value: every argument passes through ToString left to
// right, parameters then body (steps 8–10), and the first one that
// throws ends the call with that error; only then does
// HostEnsureCanCompileStrings (§19.2.1.2) run, which in a program that
// carries no compiler refuses the source with an EvalError. bun compiles
// the source, so the expected output is written from the spec plus that
// refusal.
const F = (function () {}).constructor;
const log: string[] = [];
const arg = (n: string) => ({
  toString() {
    log.push(n);
    return n;
  },
});

try {
  F({ toString() { throw 7; } }, "x");
} catch (err) {
  console.log("caught", err);
}

try {
  F(arg("a"), arg("b"), arg("return a + b"));
} catch (err) {
  console.log(err instanceof EvalError, log.join(","));
}

log.length = 0;
try {
  F(arg("p"), { toString() { throw "second"; } }, arg("never"));
} catch (err) {
  console.log(err, log.join(","));
}

try {
  new F("x");
} catch (err) {
  console.log("new", err instanceof EvalError);
}

try {
  F(Symbol("s"));
} catch (err) {
  console.log("symbol", err instanceof TypeError);
}

try {
  F();
} catch (err) {
  console.log("no args", err instanceof EvalError);
}
