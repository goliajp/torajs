// A `number[]` binding handed an `any` value that is an integer array
// the program also holds typed: a fractional write through the binding
// is an ordinary element store, seen through every other holder.
function held(o: any) {
  const s: number[] = o.items();
  s[0] = 7.5;
  console.log("held", o.xs[0], s[0], s === o.xs);
}
const box = { xs: [1, 2], items() { return this.xs; } };
held(box);
console.log("held-typed", box.xs[0] + box.xs[1]);

const xs = [1, 2];
function get(): any {
  return xs;
}
function returned() {
  const s: number[] = get();
  s[0] = 7.5;
  console.log("returned", s[0], s === get(), xs[0] + xs[1]);
}
returned();

const ps = [1, 2];
const u: any = {};
u.k = ps;
function prop() {
  const s: number[] = u.k;
  s[0] = 7.5;
  console.log("prop", s[0], s === u.k, ps[0]);
}
prop();

const ys = [3, 4];
const m = new Map<string, any>();
m.set("a", ys);
function mapped() {
  const s: number[] = m.get("a");
  s[1] = 0.25;
  console.log("map", s[1], ys[1], s === ys);
}
mapped();

const zs = [5, 6];
const arr: any[] = [];
arr.push(zs);
function element() {
  const s: number[] = arr[0];
  s[0] = 1.5;
  console.log("any-elem", s[0], zs[0]);
}
element();

class C {
  v: number[] = [1, 2];
  get() {
    return this.v;
  }
}
function viaCallback(f: () => any) {
  const s: number[] = f();
  s[1] = 2.5;
  return s;
}
const c = new C();
viaCallback(() => c.get());
console.log("callback", c.v[1]);

const ws = [7, 8];
function caught() {
  try {
    throw ws;
  } catch (e) {
    const s: number[] = e as any;
    s[0] = 0.5;
  }
  console.log("caught", ws[0] + ws[1]);
}
caught();
