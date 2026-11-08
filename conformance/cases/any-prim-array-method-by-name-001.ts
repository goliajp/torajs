// An array method called by name on a number or a boolean held as `any`
// reads it off Number.prototype or Boolean.prototype, which have none, so
// the call is a TypeError (§13.3.6.2 EvaluateCall, §7.3.14 Call). The
// same method reached through Array.prototype runs against the
// primitive's wrapper, whose length is 0.
function attempt(tag: string, f: () => unknown): void {
  try {
    console.log(tag, f());
  } catch (e) {
    console.log(tag, "threw", (e as Error).constructor.name);
  }
}
const vals: any[] = [5, 2.5, true, false];
for (const v of vals) {
  attempt("push", () => v.push(7));
  attempt("pop", () => v.pop());
  attempt("map", () => v.map((x: any) => x));
  attempt("every", () => v.every(() => false));
  attempt("keyed push", () => v["push"](7));
  attempt("proto push", () => Array.prototype.push.call(v, 7));
  attempt("proto every", () => Array.prototype.every.call(v, () => false));
  attempt("proto map", () => Array.prototype.map.call(v, (x: any) => x).length);
}
const n: any = 3;
attempt("toFixed", () => n.toFixed(1));
attempt("toString", () => vals[2].toString());
