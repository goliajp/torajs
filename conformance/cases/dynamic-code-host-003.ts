// §27.7.1.1 AsyncFunction, §27.3.1.1 GeneratorFunction and §27.4.1.1
// AsyncGeneratorFunction all run §20.2.1.1.1 CreateDynamicFunction:
// ToString of every argument in order (steps 8–10), then
// HostEnsureCanCompileStrings (§19.2.1.2), which in a program that
// carries no compiler refuses the source with an EvalError. Called or
// constructed, the answer is the same. bun compiles the source, so the
// expected output is written from the spec plus that refusal.
const AF = (async function () {}).constructor;
const GF = (function* () {}).constructor;
const AGF = (async function* () {}).constructor;
const seen: string[] = [];
const arg = (n: string) => ({
  toString() {
    seen.push(n);
    return n;
  },
});

function probe(name: string, C: any) {
  seen.length = 0;
  try {
    C(arg("x"), arg("return x"));
    console.log(name, "no throw");
  } catch (err) {
    console.log(name, "call", err instanceof EvalError, seen.join(","));
  }
  try {
    new C("yield 1");
    console.log(name, "no throw");
  } catch (err) {
    console.log(name, "new", err instanceof EvalError);
  }
  try {
    C({ toString() { throw name; } });
  } catch (err) {
    console.log(name, "abrupt", err);
  }
}

probe("AsyncFunction", AF);
probe("GeneratorFunction", GF);
probe("AsyncGeneratorFunction", AGF);
