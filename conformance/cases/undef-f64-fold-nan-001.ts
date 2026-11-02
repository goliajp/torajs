// arithmetic on undefined is NaN (§13.15.3), also when the
// compiler folds it: the result must not read back as undefined
const m = new Map<string, number>();
// @ts-ignore
const u: number = m.get();
const sums: number[] = [u + 1, 1 + u, u - 2, u * 3, u / 4, u % 5, -(-u)];
console.log(sums);
for (const s of sums) {
  m.set("k", s);
  console.log(m.get("k"), typeof m.get("k"), String(s));
}
const a = u + 1;
const xs: number[] = [a];
console.log(xs[0], xs);
