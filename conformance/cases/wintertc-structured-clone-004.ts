// structuredClone: DOMException, "__proto__" keys, resizable buffers and length-tracking views,
// views out of bounds, Float16Array, BigInt64Array, DataView, Map with object keys, Error message / stack
function err(f: () => any): string {
  try {
    f();
    return "no throw";
  } catch (e: any) {
    return `${e.name} ${e instanceof DOMException}`;
  }
}
const de: any = structuredClone(new DOMException("m", "AbortError"));
console.log(de instanceof DOMException, de instanceof Error, de.name, de.message, de.code);
const dd: any = structuredClone(new DOMException());
console.log(dd instanceof DOMException, dd.name, JSON.stringify(dd.message), dd.code);
const j = JSON.parse('{"__proto__": {"a": 1}, "b": 2}');
const jc = structuredClone(j);
console.log(Object.hasOwn(jc, "__proto__"), Object.getPrototypeOf(jc) === Object.prototype, jc.a, JSON.stringify(Object.keys(jc)));
const ja: any = [1];
Object.defineProperty(ja, "__proto__", { value: { z: 1 }, enumerable: true, writable: true, configurable: true });
const jac = structuredClone(ja);
console.log(Array.isArray(jac), Object.getPrototypeOf(jac) === Array.prototype, jac.z, Object.hasOwn(jac, "__proto__"));
const rb = new ArrayBuffer(4, { maxByteLength: 16 });
new Uint8Array(rb)[1] = 9;
const rbc = structuredClone(rb);
console.log(rbc.resizable, rbc.maxByteLength, rbc.byteLength, new Uint8Array(rbc)[1]);
const plain = structuredClone(new ArrayBuffer(4));
console.log(plain.resizable, plain.maxByteLength);
const lt = new Uint8Array(rb);
const fx = new Uint8Array(rb, 0, 2);
const views = structuredClone({ lt, fx });
views.lt.buffer.resize(8);
console.log(views.lt.length, views.fx.length, views.lt.buffer === views.fx.buffer, views.lt.buffer.maxByteLength);
const u16 = structuredClone(new Uint16Array(rb, 2));
u16.buffer.resize(10);
console.log(u16.length, u16.byteOffset);
const dv = structuredClone(new DataView(rb, 1));
dv.buffer.resize(10);
console.log(dv instanceof DataView, dv.byteLength, dv.byteOffset);
const fdv = structuredClone(new DataView(new ArrayBuffer(8), 2, 4));
fdv.setInt16(0, -2);
console.log(fdv instanceof DataView, fdv.byteLength, fdv.byteOffset, fdv.buffer.byteLength, fdv.getInt16(0));
const moving = new ArrayBuffer(4, { maxByteLength: 16 });
const moved = structuredClone(moving, { transfer: [moving] });
console.log(moved.resizable, moved.maxByteLength, moved.byteLength, moving.detached);
const shrinking = new ArrayBuffer(8, { maxByteLength: 8 });
const outside = new Uint8Array(shrinking, 4, 4);
shrinking.resize(2);
console.log(err(() => structuredClone(outside)));
console.log(err(() => structuredClone(new DataView(shrinking, 1, 1))));
const f16 = structuredClone(new Float16Array([1.5, -2]));
console.log(f16 instanceof Float16Array, f16.length, f16[0], f16[1]);
const b64 = structuredClone(new BigInt64Array([1n, -2n]));
console.log(b64 instanceof BigInt64Array, b64.length, b64[1]);
const k1 = { id: 1 };
const mk = new Map<any, any>([[k1, "one"], [[1], { k: k1 }]]);
const mkc = structuredClone(mk);
const keys = [...mkc.keys()];
console.log(mkc.size, keys[0] !== k1, keys[0].id, mkc.get(keys[0]), mkc.get(keys[1]).k === keys[0], Array.isArray(keys[1]));
const withStack = new Error("s");
withStack.stack = "custom";
console.log(structuredClone(withStack).stack);
const getter = new Error("x");
Object.defineProperty(getter, "message", { get() { return "G"; } });
console.log(JSON.stringify(structuredClone(getter).message), Object.hasOwn(structuredClone(getter), "message"));
const date: any = new Date(5);
date.getTime = () => 99;
console.log(structuredClone(date).valueOf());
const num: any = new Number(3);
num.valueOf = () => 42;
console.log(Number.prototype.valueOf.call(structuredClone(num)));
console.log(err(() => structuredClone()));
