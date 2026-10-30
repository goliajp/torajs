// Value-returning arrows at more `=> void` positions: a non-generic
// class method, an explicit type argument, a plain and a generic type
// alias, optional and nullable parameters, a generic static method, an
// object-literal method and an array of callbacks.
class K { run(f: (x: number) => void): void { f(1); } }
new K().run((x) => [x]);
new K().run((x) => console.log("K", x));
function gen<T>(v: T, f: (x: T) => void): void { f(v); }
gen<number>(3, (x) => [x]);
gen<string>("z", (x) => console.log("explicit", x));
type CB = (x: number) => void;
function viaAlias(f: CB): void { f(2); }
viaAlias((x) => [x]);
viaAlias((x) => console.log("alias", x));
type GCB<T> = (x: T) => void;
function viaGAlias<T>(v: T, f: GCB<T>): void { f(v); }
viaGAlias(4, (x) => [x]);
viaGAlias(5, (x) => console.log("galias", x));
function opt(f?: (x: number) => void): void { if (f) f(6); }
opt((x) => [x]);
opt((x) => console.log("opt", x));
function nul(f: ((x: number) => void) | null): void { if (f) f(7); }
nul((x) => [x]);
nul((x) => console.log("nul", x));
class Box<T> {
  static with<U>(v: U, f: (x: U) => void): void { f(v); }
}
Box.with(10, (x) => [x]);
Box.with(11, (x) => console.log("static", x));
const o: { run(f: (x: number) => void): void } = { run(f) { f(14); } };
o.run((x) => [x]);
o.run((x) => console.log("lit", x));
const cbs: Array<(x: number) => void> = [(x) => [x], (x) => console.log("arr", x)];
cbs[0](15);
cbs[1](16);
console.log("done");
