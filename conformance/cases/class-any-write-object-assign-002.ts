// `Object.assign` onto a fresh instance spelled `as any`: the call
// answers the instance, which holds what the sources wrote.
class Q {
  x = 1;
  y = "a";
  get() {
    return this.x;
  }
}
const o: any = Object.assign(new Q() as any, { x: "s" });
console.log(o.x, typeof o.x, o.y);
const o2 = Object.assign(new Q() as any, { z: 7, y: "b" });
console.log(o2.z, o2.y, o2.x);
for (let i = 0; i < 3; i++) {
  const t = Object.assign(new Q() as any, { x: "k" + i });
  console.log(t.x, t.get());
}
console.log(Object.assign(new Q() as any, { x: "q" }).x);
console.log(Object.assign(new Q() as any, { x: 9 }).get());
