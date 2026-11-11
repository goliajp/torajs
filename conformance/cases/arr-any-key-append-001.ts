// an any-typed index at or past a typed array's length creates the
// element (§10.4.2.1), the gap reading as holes
const xs: number[] = [];
const k: any = 0;
xs[k] = 7;
console.log(xs[0], xs.length);
const out: string[] = [];
for (const seg of "a/b/c".split("/")) {
  const L: any = out.length;
  out[L] = seg;
}
console.log(out.join(","), out.length);
const d: number[] = [1];
const j: any = 3;
d[j] = 4;
console.log(d.length, d[2], d[3], 2 in d);
const bs: boolean[] = [true];
const bi: any = 1;
bs[bi] = false;
console.log(bs.join(","));
const a: any = [];
a[0] = 1;
a[a.length] = "two";
console.log(a.length, a[1]);
