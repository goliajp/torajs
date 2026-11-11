// Blob's readers (File API §3.3.3 to §3.3.5): text() is UTF-8 decode
// (a leading BOM dropped, an ill-formed sequence as U+FFFD), arrayBuffer()
// and bytes() a fresh copy each time, so writing it leaves the blob as
// it was; each answers a promise, and one called on a value that is not
// a Blob rejects with a TypeError instead of throwing (WebIDL §3.7.7).
const raw = new Blob([new Uint8Array([0xef, 0xbb, 0xbf, 0x61, 0xff, 0x62, 0xe2, 0x82])]);
console.log(JSON.stringify(await raw.text()));
console.log(JSON.stringify(await new Blob(["﻿a"]).text()));
console.log(JSON.stringify(await new Blob([]).text()));
const b = new Blob(["xyz"]);
const u1 = await b.bytes();
u1[0] = 0;
const u2 = await b.bytes();
console.log(u1 instanceof Uint8Array, u1 === u2, u2[0], u2.length, u2.buffer.byteLength);
const a = await b.arrayBuffer();
new Uint8Array(a)[1] = 0;
console.log(a instanceof ArrayBuffer, a.byteLength, await b.text());
const p = b.text();
console.log(p instanceof Promise);
for (const m of ["text", "arrayBuffer", "bytes"]) {
  try {
    await (Blob.prototype as any)[m].call({});
    console.log(m, "resolved");
  } catch (e: any) {
    console.log(m, "rejected", e instanceof TypeError);
  }
}
function err(f: () => any): string {
  try {
    f();
    return "no error";
  } catch (e: any) {
    return e instanceof TypeError ? "TypeError" : "other";
  }
}
const size = Object.getOwnPropertyDescriptor(Blob.prototype, "size")!;
console.log(err(() => size.get!.call({})), err(() => Blob.prototype.slice.call({})));
