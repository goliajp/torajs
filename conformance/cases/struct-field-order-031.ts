// A closure field let in through `any` with another signature than the
// class's, read out into a typed binding, handed as a callback and read
// through a receiver of another class, runs as the function it is.

class F { y = 0; f: (x: number) => number = (x) => x + 1 }
type FS = { f: (s: string) => string; y: number };
const ls: FS = { f: (s: string) => s + "?", y: 1 };
const as2: any = ls;
const hs: F = as2;
const g: (x: number) => number = hs.f;
console.log(g(3));
const arr = [1, 2].map(hs.f);
console.log(arr.join(","));
class N { y = 2; h: F = new F() }
class P { h: F = new F(); y = 3 }
const p = new P();
p.h = hs;
const n: N = p;
const g2 = n.h.f;
console.log(g2(4), n.h.f(5));
