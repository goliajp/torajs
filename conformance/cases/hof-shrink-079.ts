// for-of over a view whose buffer is transferred during the walk
const buf = new ArrayBuffer(6);
const u = new Uint8Array(buf);
for (let i = 0; i < 6; i++) u[i] = i + 1;
let seen = "";
try {
  for (const v of u) { seen += v + ","; if (v === 2) buf.transfer(); }
} catch (e) {
  seen += (e as Error).name;
}
console.log(seen, u.length);
