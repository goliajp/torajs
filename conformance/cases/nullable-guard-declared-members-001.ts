// A guard taken after an earlier one ruled a member out still knows the
// declared type: `q = undefined` after the second `if` is a legal write.
type Nd = { n: number; next: Nd | null };
function mk(): Nd { return { n: 5, next: null }; }
function h(q: Nd | null | undefined): number {
  if (q === undefined) return 0;
  if (q === null) q = mk();
  const r = q.n;
  q = undefined;
  return r;
}
function sum(q: Nd | null | undefined): number {
  if (q === undefined) return -1;
  let s = 0;
  while (q !== null) { s += q.n; q = q.next; }
  return s;
}
const a: Nd = { n: 1, next: { n: 2, next: null } };
console.log(h(undefined), h(null), h(a), sum(a), sum(undefined), sum(null));
