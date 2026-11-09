// structuredClone: DataCloneError, arity, transfer
function err(f: () => any): string {
  try {
    f();
    return "no throw";
  } catch (e: any) {
    const code = e instanceof DOMException ? e.code : "-";
    return `${e.name} ${code} ${e instanceof DOMException} ${e instanceof Error}`;
  }
}
console.log(err(() => structuredClone(() => 1)));
console.log(err(() => structuredClone(Symbol("s"))));
console.log(err(() => structuredClone(new WeakMap())));
console.log(err(() => structuredClone({ a: 1, f() {} })));
console.log(err(() => structuredClone({ get x() { throw new Error("getter"); } })));
console.log(err(() => structuredClone(new Promise(() => {}))));
console.log(err(() => (structuredClone as any)()));
console.log(err(() => structuredClone(Object.freeze({ a: 1 }))), Object.isFrozen(structuredClone(Object.freeze({ a: 1 }))));
const buf = new ArrayBuffer(4); new Uint8Array(buf)[1] = 5;
const t = structuredClone(buf, { transfer: [buf] });
console.log(buf.byteLength, buf.detached, t.byteLength, new Uint8Array(t)[1]);
const u = new Uint8Array([1, 2, 3]);
const uc = structuredClone({ u }, { transfer: [u.buffer] });
console.log(u.length, u.buffer.byteLength, uc.u.length, uc.u[2]);
console.log(err(() => structuredClone({}, { transfer: [{}] as any })));
console.log(err(() => structuredClone({}, { transfer: [buf] })));
const b2 = new ArrayBuffer(2);
console.log(err(() => structuredClone({}, { transfer: [b2, b2] })));
console.log(err(() => structuredClone(1, { transfer: "x" as any })));
console.log(err(() => structuredClone(1, { transfer: [1] as any })));
const loose = new ArrayBuffer(3);
structuredClone(7, { transfer: [loose] });
console.log(loose.detached, loose.byteLength);
console.log(structuredClone.name, structuredClone.length, typeof globalThis.structuredClone);
