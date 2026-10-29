class K { m(o?: string) { return o ?? "dflt" } }
const k = new K();
console.log(k.m(), k.m("v"));
const obj = { f(o?: string) { return o === undefined } , g: (o?: string) => o ?? "g" };
console.log(obj.f(), obj.f("x"), obj.g(), obj.g("y"));
const arr = [(o?: string) => o ?? "a0"];
console.log(arr[0](), arr[0]("b"));
let maybe: ((o?: string) => string) | undefined = (o) => o ?? "mb";
console.log(maybe?.(), maybe?.("q"));
const curry = (a: string) => (o?: string) => a + (o ?? "!");
console.log(curry("x")(), curry("x")("y"));
const xs = (o?: number[]) => (o ?? [7]).length;
console.log(xs(), xs([1, 2]));
const st = (o?: { a: number }) => (o ?? { a: 9 }).a;
console.log(st(), st({ a: 1 }));
class P { constructor(public v: number) {} }
const cp = (o?: P) => (o ?? new P(5)).v
console.log(cp(), cp(new P(2)))
const ar2 = (n: number, o?: string[]) => n + (o?.length ?? -1)
console.log(ar2(1), ar2(1, ["a"]))
function holder() { const loc = (o?: { a: number }) => o?.a; return [loc(), loc({ a: 3 })] }
console.log(holder())
