// An `any` argument for a fn-typed parameter of a function value: the
// call takes it as passed, and calling it is a TypeError when it holds
// no function.
function pick() {
  return (n: number, f: (x: number) => number) => f(n);
}
const a: any = (x: number) => x + 1;
console.log(pick()(1, a));

const s: any = (x: any) => x + "a";
const r: any = pick()(1, s);
console.log(r);

function outer(v: any) {
  const g = (n: number, f: (x: number) => number) => f(n);
  try {
    return g(2, v);
  } catch (e) {
    return e instanceof TypeError;
  }
}
console.log(outer((x: number) => x * 5), outer(undefined), outer("s"));

class K {
  g: (n: number, f: (x: number) => number) => number = (n, f) => f(n);
}
const b: any = (x: number) => x + 3;
console.log(new K().g(1, b));
const o: any = { x: 1 };
try {
  console.log(new K().g(1, o));
} catch (e) {
  console.log(e instanceof TypeError);
}

const vs: any[] = [(x: number) => x + 1, 7, null];
for (const v of vs) {
  try {
    console.log(pick()(1, v));
  } catch (e) {
    console.log("TypeError", e instanceof TypeError);
  }
}
console.log("after");
