// A bytes module's default export (import-bytes) sits on an immutable
// ArrayBuffer (immutable-arraybuffer): every way of storing into its
// bytes is refused, through the view, through any other view or a
// DataView over the same buffer, through the generic Array methods, or
// by moving the buffer; the bytes read the same afterwards. Copies and
// slices read the bytes and are writable or immutable as their own
// operation says. A buffer that holds itself and another object in its
// own properties survives a collection while the module still holds
// it. bun does not implement import-bytes; main.expected follows the
// proposal text.
import u from "./w.bin" with { type: "bytes" };
import empty from "./empty.bin" with { type: "bytes" };
import timer from "./timer.bin" with { type: "bytes" };
const before = Array.from(u).join(",");
function t(name: string, f: () => unknown): void {
  let r: string;
  try {
    const v = f();
    r = "ok:" + String(v);
  } catch (e) {
    r = (e as Error).name;
  }
  console.log(name, r, Array.from(u).join(",") === before);
}
const a: any = u;
t("index", () => {
  u[0] = 1;
});
t("set", () => u.set([1]));
t("fill", () => u.fill(1).length);
t("copyWithin", () => u.copyWithin(0, 1).length);
t("reverse", () => u.reverse().length);
t("sort", () => u.sort().length);
t("dv.setUint8", () => new DataView(u.buffer).setUint8(0, 1));
t("getRandomValues", () => crypto.getRandomValues(u).length);
t("encodeInto", () => JSON.stringify(new TextEncoder().encodeInto("zz", u)));
t("defineProperty", () => Object.defineProperty(u, "0", { value: 1 }).length);
t("setFromBase64", () => JSON.stringify(a.setFromBase64("AQ==")));
t("setFromHex", () => JSON.stringify(a.setFromHex("01")));
t("Array.fill.call", () => Array.prototype.fill.call(a, 0).length);
t("Reflect.set", () => Reflect.set(a, 0, 1));
t("Object.assign", () => Object.assign(a, [1]).length);
class S extends Uint8Array {}
t("subclass", () => {
  const s = new S(u.buffer);
  s[0] = 1;
});
t("view2", () => {
  new Uint8Array(u.buffer)[0] = 1;
});
t("view16", () => {
  new Uint16Array(u.buffer, 0, 1)[0] = 1;
});
t("subarray", () => {
  u.subarray(1)[0] = 1;
});
t("clone-transfer", () => structuredClone(u.buffer, { transfer: [u.buffer] }).byteLength);
const ch = new MessageChannel();
t("postMessage-transfer", () => ch.port1.postMessage(0, [u.buffer]));
ch.port1.close();
ch.port2.close();
t("resize", () => u.buffer.resize(1));
t("transfer", () => u.buffer.transfer().byteLength);
t("transferToFixedLength", () => u.buffer.transferToFixedLength().byteLength);
t("transferToImmutable", () => (u.buffer as any).transferToImmutable().byteLength);
t("slice", () => {
  const c = u.slice(0, 2);
  c[0] = 9;
  return c[0];
});
t("buffer.slice", () => {
  const c: any = u.buffer.slice(0, 2);
  return String(c.immutable) + "," + c.byteLength;
});
t("sliceToImmutable", () => {
  const c: any = (u.buffer as any).sliceToImmutable(0, 2);
  return String(c.immutable) + "," + c.byteLength;
});
t("clone", () => {
  const c: any = structuredClone(u);
  c[0] = 7;
  return c[0] + "," + c.length;
});
t("extensible", () => Object.isExtensible(u.buffer));
// a ring through the buffer's own properties, then a collection
t("rings", () => {
  const b: any = u.buffer;
  b.self = b;
  let o: any = { b };
  b.o = o;
  o = null;
  Bun.gc(true);
  return b.self === b && b.o.b === b;
});
console.log(u.length, u.buffer.byteLength, u.buffer.immutable, before);
console.log(empty.length, empty.buffer.byteLength, empty.buffer.immutable, empty.byteOffset);
console.log(timer.length, new TextDecoder().decode(timer), timer.buffer.immutable);
