// class instances as descriptors: fields inherited through the class prototype
let calls = 0;
class D1 { get value() { calls++; return 42; } enumerable = true; }
const o1: any = {};
Object.defineProperty(o1, "a", new D1() as any);
const d1 = Object.getOwnPropertyDescriptor(o1, "a") as any;
console.log(d1.value, d1.writable, d1.enumerable, d1.configurable, calls);
class D2 { get() { return "via method"; } }
const o2: any = {};
Object.defineProperty(o2, "b", new D2() as any);
console.log(o2.b, typeof Object.getOwnPropertyDescriptor(o2, "b")!.get);
class Base {}
class Sub extends Base { configurable = false; }
(Base.prototype as any).writable = true;
const o3: any = {};
Object.defineProperty(o3, "c", new Sub() as any);
const d3 = Object.getOwnPropertyDescriptor(o3, "c") as any;
console.log(d3.value, d3.writable, d3.enumerable, d3.configurable);
console.log("writable" in (new Sub() as any), "nope" in (new Sub() as any));
// plain class descriptor inherits nothing
class D4 { value = 5; writable = true; }
const o4: any = {};
Object.defineProperties(o4, { d: new D4() as any });
const d4 = Object.getOwnPropertyDescriptor(o4, "d") as any;
console.log(d4.value, d4.writable, d4.enumerable, d4.configurable);
