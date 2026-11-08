// a class accessor under a symbol key is named `get [desc]` / `set [desc]`,
// and `get ` / `set ` when the symbol has no description
const s1 = Symbol("desc");
const s2 = Symbol();
class C {
  get [s1]() {
    return 1;
  }
  set [s1](v: any) {}
  get [s2]() {
    return 2;
  }
  static get [s1]() {
    return 3;
  }
  static set [s2](v: any) {}
}
const d = Object.getOwnPropertyDescriptor(C.prototype, s1)!;
console.log(JSON.stringify(d.get!.name), JSON.stringify(d.set!.name));
console.log(JSON.stringify(Object.getOwnPropertyDescriptor(C.prototype, s2)!.get!.name));
console.log(JSON.stringify(Object.getOwnPropertyDescriptor(C, s1)!.get!.name));
console.log(JSON.stringify(Object.getOwnPropertyDescriptor(C, s2)!.set!.name));
console.log((new C() as any)[s1], (C as any)[s1]);
const E = class {
  get [Symbol.asyncIterator]() {
    return 4;
  }
  set ["x"](v: any) {}
};
console.log(
  JSON.stringify(Object.getOwnPropertyDescriptor(E.prototype, Symbol.asyncIterator)!.get!.name),
  JSON.stringify(Object.getOwnPropertyDescriptor(E.prototype, "x")!.set!.name),
);
