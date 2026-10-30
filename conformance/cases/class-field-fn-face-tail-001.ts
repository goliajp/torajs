// A function field typed `(x: number) => void` holding a function that
// declares more parameters (defaulted or optional): a call through the
// field passes one argument, so the rest bind undefined and take their
// defaults, whatever earlier calls left in the argument registers. A
// value-returning function stored there still answers its value when
// called through `any`.
function g(x: number, y = 5, z = "zz"): void { console.log("g", x, y, z); }
function h(x: number, y?: number, z?: string): void { console.log("h", x, y, z); }
function anys(a: any, b: any, c: any, d: any): any { return [a, b, c, d].length; }
function twos(a: string, b: string): string { return a + b; }

class P {
  f: (x: number) => void;
  constructor() { this.f = g; }
  run(n: number): void { anys("a", 7, {}, [1]); twos("x", "y"); this.f(n); }
}
const p = new P();
for (let i = 0; i < 2; i++) { anys(1, "two", 3, "four"); p.f(i); p.run(i + 10); }
p.f = h;
for (let i = 0; i < 2; i++) { anys(1, "two", 3, "four"); p.f(i); p.run(i + 20); }
for (const e of [new P(), p]) { twos("m", "n"); e.f(99); }

class Q { f: (x: number) => void = (x) => console.log("init", x); }
function viaParam(q: Q, k: (x: number, y?: number, z?: string) => void): void {
  q.f = k;
  anys(1, "two", 3, "four");
  q.f(1);
}
function mk(n: number): (x: number, y?: number) => void {
  return (x: number, y?: number) => console.log("mk", n, x, y);
}
const q = new Q();
viaParam(q, h);
viaParam(q, (x: number, y?: number, z?: string) => console.log("lit", x, y, z));
let k2: (x: number, y?: number) => void = mk(3);
q.f = k2;
anys(1, "two", 3, "four");
q.f(4);
k2 = h;
q.f = k2;
q.f(5);
const fs: ((x: number, y?: number) => void)[] = [h, mk(8)];
for (const e of fs) { q.f = e; anys(1, "two", 3, "four"); q.f(9); }

type T = { f: (x: number) => void };
const t: T = { f: (x) => console.log("t0", x) };
t.f = g;
anys(1, "two", 3, "four");
t.f(6);
const o: { f: (x: number) => void } = { f: (x) => console.log("o0", x) };
o.f = h;
anys(1, "two", 3, "four");
o.f(7);

class C { cb: (x: number) => void = (x) => [x]; }
const c = new C();
c.cb(0);
console.log((c.cb as any)(1));
c.cb = (x) => [x, x];
console.log((c.cb as any)(2));
const held: any = c.cb;
console.log(held(3));
