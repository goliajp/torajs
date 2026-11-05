// An any[] minted with holes by new Array(n) and filled by index keeps
// its header words in registers across the loops that read it: a slot
// left empty must still read as undefined, every filled slot as its
// value, and a write past the end inside a later loop must be seen by
// the reads after it.
const m = parseInt("7", 10);
const h: any[] = new Array(m);
for (let j = 0; j < m - 1; j++) h[j] = j % 3 === 0 ? "s" + j : j + 0.25;
let acc = "";
let num: any = 0;
for (let i = 0; i < 3 * m; i++) {
  const v = h[i % m];
  if (v === undefined) acc += "u";
  else if (typeof v === "string") acc += v;
  else num = num + v;
}
console.log("holey loop", acc, num, h.length);

let grown = "";
for (let i = 0; i < 12; i++) {
  if (i === 5) h[m + 2] = "far";
  const v = h[i % h.length];
  grown += (v === undefined ? "u" : String(v)) + ",";
}
console.log("grown in the loop", grown, h.length);

const d: any[] = new Array(m);
for (let j = 0; j < m; j++) d[j] = j * 2;
let sum: any = 0;
for (let i = 0; i < 100; i++) sum = sum + d[i % m];
console.log("filled prealloc", sum);
