// set from views of the same buffer, the ranges overlapping
const gz = new Uint8Array(10);
for (let i = 0; i < 10; i++) gz[i] = i + 1;
const parts: Uint8Array[] = [gz.subarray(0, 4), gz.subarray(3, 7)];
let off = 2;
for (const p of parts) { gz.set(p, off); off = off + p.length; }
gz.set(gz.subarray(0, 6), 1);
console.log(Array.from(gz).join(","));
