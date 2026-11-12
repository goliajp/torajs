// A binding annotated with an array type holds an `any` value as it is,
// wherever the value comes from: a local `let` or `const`, a module
// global, and a later assignment of each. The annotation converts
// nothing, so the value need not be an array: an object, a string, a
// number, null or undefined is held with its identity, `length` and
// `[0]` read what the value has, and `push` or `for...of` raise only
// where the value has no such method or iterator.
function attempt(tag: string, f: () => unknown): void {
  try {
    console.log(tag, f());
  } catch (e) {
    console.log(tag, "threw", (e as Error).constructor.name);
  }
}
function give(v: any): any {
  return v;
}
function shape(s: any, v: any): string {
  return [typeof s, s === v, s?.length, s?.[0]].join(" ");
}
const vals: any[] = [[1, 2], { s: "x" }, "ab", 5, null, undefined];
let g: number[] = [];
const gc: string[] = give(vals[1]);
console.log("global const", shape(gc, vals[1]));
for (const v of vals) {
  attempt("let", () => {
    let s: number[] = give(v);
    return [typeof s, s === v, s?.length, s?.[0]].join(" ");
  });
  attempt("let push", () => {
    let s: number[] = give(v);
    s.push(7);
    return s.length;
  });
  attempt("const", () => {
    const s: string[] = v;
    return [typeof s, s === v, s?.length, s?.[0]].join(" ");
  });
  attempt("const of", () => {
    const s: number[] = v;
    let sum = 0;
    for (const x of s) sum += x;
    return sum;
  });
  attempt("assign", () => {
    let s: number[] = [9];
    s = v;
    return [typeof s, s === v, s?.length, s?.[0]].join(" ");
  });
  attempt("assign push", () => {
    let s: number[] = [9];
    s = v;
    s.push(7);
    return s.length;
  });
  attempt("nullable", () => {
    let s: number[] | undefined = undefined;
    s = v;
    return [typeof s, s === v, s?.length].join(" ");
  });
  g = v;
  attempt("global", () => shape(g, v));
  attempt("global read", () => [typeof g, g === v, g?.length, g?.[0]].join(" "));
}
