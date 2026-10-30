// A method taking a bare function value, called through a generic view
// and on instances of its own class that never leave this function: the
// body keeps `this` a view (its by-name call could not box the function)
// and reads it by name, so a view holding a `Box<any>` with a string
// throws where the field's type cannot hold it. bun keeps the value as
// it is (an annotation does nothing at run time), so this case is
// checked against its .expected (RFC 20260922).
class Box<T> {
  v: T;
  n: number;
  constructor(v: T) { this.v = v; this.n = 0; }
  each(cb: (x: T) => void): void { this.n = this.n + 1; cb(this.v); }
  twice(cb: (x: T) => void, k: number): number { cb(this.v); cb(this.v); return this.n + k; }
}
function showNum(x: number): void { console.log("num", x, typeof x); }
function showAny(x: any): void { console.log("any", x, typeof x); }
function report(e: unknown): void { console.log((e as Error).constructor.name, (e as Error).message); }
const a = new Box<any>("s");
const w: Box<number> = a;
try { w.each(showNum); } catch (e) { report(e); }
try { console.log(w.twice(showNum, 0.5)); } catch (e) { report(e); }
const b = new Box<number>(1.5);
b.each(showNum);
console.log(b.twice(showNum, 2));
const c: Box<any> = new Box<number>(2.25);
c.each(showAny);
console.log(c.twice(showAny, 1), c.n);
