// A function declaration passed for a parameter whose type is a union
// with a function type, then called after `typeof` narrows it.
type P = { n: number };
type VNode = { tag: string; text: string };
type C = string | ((p: P) => VNode);
function Comp(p: P): VNode { return { tag: "b", text: "c" + p.n }; }
function render(c: C, p: P): string {
  if (typeof c === "string") return "<" + c + ">";
  const v = c(p);
  return "<" + v.tag + ">" + v.text;
}
console.log(render(Comp, { n: 1 }));
console.log(render((p: P) => ({ tag: "i", text: "a" + p.n }), { n: 2 }));
console.log(render("s", { n: 3 }));
function same(a: string | (() => number), b: string | (() => number)): boolean { return a === b; }
function one(): number { return 1; }
console.log(same(one, one), typeof (one as string | (() => number)));
function call(f: number | ((x: number) => number)): number { return typeof f === "number" ? f : f(4); }
function dbl(x: number): number { return x * 2; }
console.log(call(dbl), call(5));
