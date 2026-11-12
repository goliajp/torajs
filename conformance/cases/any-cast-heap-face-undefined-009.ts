// an assertion out of `any` over a value a call hands back keeps that
// value: a write through the asserted binding is seen through every
// other holder, at the top level and from a function body
interface Foo {
  v: number;
}
const store: Map<string, any> = new Map([["a", { v: 1 }]]);
const g = store.get("a") as Foo;
g.v = 9;
console.log(store.get("a").v, g.v);

store.set("d", JSON.parse('{"v":1}'));
store.set("pfs", JSON.parse('[{"v":1}]'));
store.set("n", JSON.parse("[1,2]"));
const shared: any = JSON.parse('{"v":3}');
function getShared(): any {
  return shared;
}
const anyArr: any[] = JSON.parse('[{"v":5}]');
const g2 = store.get("d") as Foo;
const g5 = store.get("pfs") as Foo[];
const g6 = store.get("n") as number[];
const s2 = getShared() as Foo;
const f3 = anyArr.find((e: any) => e.v === 5) as Foo;
const fresh = JSON.parse('{"v":40}') as Foo;
function touch(): void {
  g2.v = 9;
  g5.push({ v: 2 });
  g5[0].v = 8;
  g6.push(3);
  s2.v = 4;
  f3.v = 6;
  fresh.v = 41;
}
touch();
console.log(store.get("d").v, store.get("pfs").length, store.get("pfs")[0].v);
console.log(store.get("n").length, shared.v, anyArr[0].v, fresh.v);
function local(): number {
  const h = getShared() as Foo;
  h.v = 21;
  return shared.v;
}
console.log(local());
