// An Array method hung on Number.prototype, Boolean.prototype or
// Object.prototype is found by name from a number or a boolean held as
// `any`, primitive or wrapper, and its body runs over ToObject(this)
// (§13.3.6.2 EvaluateCall, §23.1.3 "intentionally generic").
function attempt(tag: string, f: () => unknown): void {
  try {
    console.log(tag, f());
  } catch (e) {
    console.log(tag, "threw", (e as Error).constructor.name);
  }
}
const methods = ["push", "every", "indexOf", "join"];
const calls: Record<string, (v: any) => unknown> = {
  push: (v) => v.push(7),
  every: (v) => v.every(() => false),
  indexOf: (v) => v.indexOf(1),
  join: (v) => v.join("-"),
};
function run(where: string, proto: any, prims: any[], wraps: () => any[]): void {
  for (const m of methods) proto[m] = (Array.prototype as any)[m];
  for (const m of methods) {
    for (const v of prims) attempt(`${where} ${m} ${typeof v} ${v}`, () => calls[m](v));
    for (const w of wraps()) {
      attempt(`${where} ${m} wrapper ${w.valueOf()}`, () => calls[m](w));
    }
  }
  for (const m of methods) delete proto[m];
}
run("Number", Number.prototype, [5, 2.5], () => [new Number(5)]);
run("Boolean", Boolean.prototype, [true, false], () => [new Boolean(false)]);
run("Object", Object.prototype, [5, 2.5, true], () => [new Number(5), new Boolean(true)]);
const gone: any = 5;
attempt("after delete", () => gone.push(7));
