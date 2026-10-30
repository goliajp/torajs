// more consumers of a function-or-undefined choice
type F = (x: number) => number;
function a1(x: number): number { return x + 10; }
const yes = Math.random() < 2;
const no = !yes;
const s = new Set<any>();
s.add(yes ? a1 : undefined);
s.add(no ? a1 : undefined);
console.log(s.size, s.has(undefined), s.has(a1));
class C { v: any = 0; }
const c = new C();
c.v = no ? a1 : undefined;
console.log(c.v);
c.v = yes ? a1 : undefined;
console.log(typeof c.v);
const cap = yes ? a1 : undefined;
const callIt = () => (cap ? cap(1) : -1);
console.log(callIt());
function* gen() { yield yes ? a1 : undefined; yield no ? a1 : undefined; }
const got = [...gen()];
console.log(got.length, typeof got[0], got[1]);
const xs = [1, 2, 3];
console.log(xs.indexOf(2), [a1, undefined].includes(no ? a1 : undefined));
console.log("" + (no ? a1 : undefined), (no ? a1 : undefined) ?? "dflt");
console.log(((no ? a1 : undefined) || a1)(5), ((yes ? a1 : undefined) && 7));
function takeAny(...rest: any[]) { return rest.map((r) => typeof r).join(","); }
console.log(takeAny(yes ? a1 : undefined, no ? a1 : undefined));
const merged = Object.assign({}, { f: no ? a1 : undefined });
console.log(merged.f, "f" in merged);
const arr2 = Array.from([1, 2], (n) => (n > 1 ? a1 : undefined));
console.log(arr2.length, arr2[0], arr2[1]?.(1));
const [d0 = a1] = [no ? a1 : undefined];
console.log(d0(2));
const p = Promise.resolve(no ? a1 : undefined);
p.then((v) => console.log("then", v));
const nested = yes ? (no ? a1 : undefined) : a1;
console.log(nested);
let reassigned = yes ? a1 : undefined;
reassigned = no ? a1 : undefined;
console.log(reassigned);
