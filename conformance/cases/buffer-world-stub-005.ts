// structuredClone of a view and of a buffer.
const u = new Uint8Array([1, 2, 3]);
const c: any = structuredClone(u);
console.log(c.length, c[2], c === u, c.buffer === u.buffer);
const b: any = structuredClone(new ArrayBuffer(5));
console.log(b.byteLength);
