// §26.2.3.2 / §9.13 — typed objects that reference each other form a
// cycle; once nothing outside the cycle reaches it, the cycle
// collector reclaims every member and each member's cleanup runs:
// object literals linked through a field of their own type, through
// an `any` field, and class instances linked to each other. Cleanups
// may run in any order; tr runs them at the program's exit
// checkpoint, after microtasks, bun after the forced collection.
type Link = { name: string; next: Link | null };
class Peer {
  other: Peer | null = null;
}
const seen: string[] = [];
const fr = new FinalizationRegistry((held: string) => {
  seen.push(held);
  if (seen.length === 6) console.log("cleanup", seen.sort().join(", "));
});
function typedRing(): string {
  const a: Link = { name: "a", next: null };
  const b: Link = { name: "b", next: a };
  a.next = b;
  fr.register(a, "link a");
  fr.register(b, "link b");
  return a.next.name + b.next!.name;
}
function anyRing(): number {
  const x = { n: 1, back: null as any };
  const y = { n: 2, back: x as any };
  x.back = y;
  fr.register(x, "any x");
  fr.register(y, "any y");
  return x.n + y.n;
}
function classRing(): boolean {
  const p = new Peer();
  const q = new Peer();
  p.other = q;
  q.other = p;
  fr.register(p, "peer p");
  fr.register(q, "peer q");
  return p.other.other === p;
}
console.log(typedRing(), anyRing(), classRing());
Bun.gc(true);
Promise.resolve().then(() => console.log("microtask"));
console.log("sync end");
