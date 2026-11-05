// Element reads of an any array in a loop while the same array is changed
// through another name, through its length, or by splice / pop: every read sees
// the change made before it.
const argc = process.argv.length;
const n = 6 + (argc > 99 ? 1 : 0);

const a: any[] = new Array(n);
for (let j = 0; j < n; j++) a[j] = j + 1;
const b = a;
let s1 = "";
for (let i = 0; i < n; i++) {
  s1 += String(a[i]) + ",";
  if (i === 1) b[3] = "x";
  if (i === 2) b.length = 5;
}
console.log("alias", s1, a.length);

const c: any[] = new Array(n);
for (let j = 0; j < n; j++) c[j] = j * 10;
let s2 = "";
for (let i = 0; i < n; i++) {
  s2 += String(c[i]) + ",";
  if (i === 0) c.length = 4;
  if (i === 1) c.splice(1, 1);
  if (i === 2) c.pop();
}
console.log("length splice pop", s2, c.length, c.join("|"));

function make(len: number): string {
  let out = "";
  try {
    const e: any[] = new Array(len);
    for (let i = 0; i < 3; i++) out += String(e[i]) + ",";
  } catch (err) {
    out += (err as Error).name;
  }
  return out;
}
console.log("try", make(3), make(-1), make(argc > 99 ? 2 : 1.5));
