// §26.2.3.2 — an object literal held in a field of a class instance,
// and the literals in an array field, are legal targets: when the
// instance is released its fields go with it, and their cleanups run
// like any other target's. The same holds for a literal hanging off
// each node of a linked list. Cleanups may run in any order; tr runs
// them at the program's exit checkpoint, after microtasks, bun after
// the forced collection below.
const seen: string[] = [];
const fr = new FinalizationRegistry((held: string) => {
  seen.push(held);
  if (seen.length === 5) console.log("cleanup", seen.sort().join(", "));
});
class Holder {
  inner: { n: number };
  items: { k: number }[];
  constructor(n: number) {
    this.inner = { n: n };
    this.items = [{ k: n }, { k: n + 1 }];
  }
}
class Node {
  tag: { s: string };
  next: Node | null;
  constructor(s: string, next: Node | null) {
    this.tag = { s: s };
    this.next = next;
  }
}
function fields(): number {
  const h = new Holder(1);
  fr.register(h.inner, "field");
  fr.register(h.items[0], "array field element 0");
  fr.register(h.items[1], "array field element 1");
  return h.inner.n + h.items.length;
}
function list(): number {
  const head = new Node("a", new Node("b", null));
  fr.register(head.tag, "list node a");
  fr.register(head.next!.tag, "list node b");
  return head.tag.s.length + head.next!.tag.s.length;
}
console.log(fields(), list());
Bun.gc(true);
Promise.resolve().then(() => console.log("microtask"));
console.log("sync end");
