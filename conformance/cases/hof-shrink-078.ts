// for-of over a length-tracking view whose buffer shrinks during the walk
const rab = new ArrayBuffer(8, { maxByteLength: 16 });
const u = new Uint8Array(rab);
for (let i = 0; i < 8; i++) u[i] = i + 1;
let seen = "";
for (const v of u) { seen += v + ","; if (v === 3) rab.resize(4); }
console.log(seen, u.length);
