// exit-code: 1
// an exit listener reads top-level bindings after a throw that escaped a
// call: they are still alive when it runs
const xs = [1, 2];
const m = new Map<string, number[]>([["k", xs]]);
process.on("exit", (code: number) => console.log(code, xs.length, m.get("k")?.length));
process.on("beforeExit", () => console.log("never: the run failed"));
function fail(n: number): number {
  if (n > 0) throw new Error("failed " + n);
  return n;
}
console.log(fail(0));
console.log(fail(xs.length));
