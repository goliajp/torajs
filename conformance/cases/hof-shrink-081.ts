// for-of over typed views whose body writes elements and reads lengths
const outs: Uint8Array[] = [new Uint8Array(3), new Uint8Array(2)];
let total = 0;
for (const o of outs) {
  for (let i = 0; i < o.length; i = i + 1) o[i] = i + 7;
  total = total + o.length;
}
const u = new Uint8Array(4);
let s = 0;
for (const v of u) { s = s + v + u.length; u[3] = 5; }
console.log(total, Array.from(outs[0]).join(","), Array.from(outs[1]).join(","), s);
