// an immutable ArrayBuffer in the transfer list is refused before any
// buffer of the list is detached
const a = new ArrayBuffer(4);
const im = new ArrayBuffer(8).transferToImmutable();
try {
  structuredClone(1, { transfer: [a, im] });
  console.log("cloned");
} catch (e: any) {
  console.log(e.name, e instanceof DOMException);
}
console.log(a.detached, a.byteLength, im.detached, im.immutable);
