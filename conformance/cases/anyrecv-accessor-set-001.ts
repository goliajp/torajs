class P {
  w: number = 1;
  get v(): number { return this.w; }
  set v(x: number) { this.w = x; }
}
class Q extends P {
  get v(): number { return this.w * 2; }
  set v(x: number) { this.w = x + 1; }
}
const ps: P[] = [new Q()];
const u: any = ps;
u.push(42);
u.push(null);
ps[0].v = 4;
console.log(ps[0].v);
for (const i of [1, 2]) {
  try {
    ps[i].v = 5;
    console.log("wrote", i);
  } catch (e) {
    console.log("threw", e instanceof TypeError);
  }
}
