// descriptor fields and `in` through each kind of [[Prototype]] link the runtime writes
const base: any = { value: 7 };
const viaCreate: any = Object.create(base);
const o1: any = {};
Object.defineProperty(o1, "a", viaCreate);
console.log(o1.a);

const viaSet: any = {};
Object.setPrototypeOf(viaSet, { writable: true, value: 3 });
const o2: any = {};
Object.defineProperty(o2, "b", viaSet);
const d2 = Object.getOwnPropertyDescriptor(o2, "b") as any;
console.log(d2.value, d2.writable);

class A {}
class B extends A {}
(A.prototype as any).value = "fromA";
const o4: any = {};
Object.defineProperty(o4, "d", new B() as any);
console.log(o4.d, "value" in (new B() as any), "nope" in (new B() as any));

class C {}
Object.setPrototypeOf(C.prototype, { configurable: true, value: 9 });
const o5: any = {};
Object.defineProperty(o5, "e", new C() as any);
const d5 = Object.getOwnPropertyDescriptor(o5, "e") as any;
console.log(d5.value, d5.configurable, "configurable" in (new C() as any));

class N {}
Object.setPrototypeOf(N.prototype, null);
console.log("toString" in (new N() as any), "value" in (new N() as any));

class P { tag = 1; }
(P.prototype as any).enumerable = true;
const o8: any = {};
Object.defineProperty(o8, "j", new P() as any);
console.log(Object.keys(o8).join(","), "enumerable" in (new P() as any));
delete (P.prototype as any).enumerable;
const o9: any = {};
Object.defineProperty(o9, "k", new P() as any);
console.log(Object.keys(o9).length, "enumerable" in (new P() as any));

function* g() { yield 1; }
const gp: any = Object.getPrototypeOf(g());
const o6: any = {};
Object.defineProperty(o6, "f", gp);
console.log(Object.getOwnPropertyDescriptor(o6, "f")!.value === undefined);

(Function.prototype as any).set = 1;
console.log("set" in (function () {} as any), "set" in ({} as any));
delete (Function.prototype as any).set;
console.log("set" in (function () {} as any), "get" in ([] as any), "get" in (new Map() as any));
