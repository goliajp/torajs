// a function whose own `name` or `length` was deleted reads the one its [[Prototype]] has
const GF: any = Object.getPrototypeOf(function* () {}).constructor;
const AF: any = Object.getPrototypeOf(async function () {}).constructor;
const AGF: any = Object.getPrototypeOf(async function* () {}).constructor;
for (const C of [GF, AF, AGF]) {
  console.log(delete C.name, JSON.stringify(C.name), Object.hasOwn(C, "name"), "name" in C);
  console.log(delete C.length, C.length, Object.hasOwn(C, "length"));
}
const f: any = function f0(a: any, b: any) {};
console.log(delete f.name, JSON.stringify(f.name), delete f.length, f.length);
const k: any = function k0(a: any) {};
Object.setPrototypeOf(k, { name: "OBJ", length: 9, foo: 1 });
console.log(k.name, k.length, k.foo);
delete k.name;
delete k.length;
console.log(k.name, k.length, Object.keys(k).length);
const n: any = function n0() {};
Object.setPrototypeOf(n, null);
delete n.name;
delete n.length;
console.log(n.name, n.length);
const ar: any = (x: any) => x;
const bd: any = f.bind(null);
delete ar.name;
delete bd.name;
console.log(JSON.stringify(ar.name), JSON.stringify(bd.name));
const pi: any = parseInt;
delete pi.name;
console.log(JSON.stringify(pi.name));
const U: any = Uint8Array;
delete U.name;
delete U.length;
console.log(U.name, U.length);
Object.defineProperty(Function.prototype, "name", { value: "P", configurable: true });
console.log(f.name, ar.name, bd.name, pi.name, k.name, n.name);
