class P {
  v: number = 1;
  k(): number { return 7; }
}
class Q extends P { k(): number { return 8; } }
const ps: P[] = [new P(), new Q()];
const u: any = ps;
u.push(42);
console.log(ps[0].k(), ps[1].k());
try { console.log(ps[2].k()); } catch (e) { console.log("threw", e instanceof TypeError); }
