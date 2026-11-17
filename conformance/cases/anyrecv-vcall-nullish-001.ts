class P { v: number = 1; get(): number { return this.v; } }
class Q extends P { get(): number { return 2; } }
const ps: (P | null)[] = [new Q()];
const u: any = ps;
u.push(null);
u.push(undefined);
console.log(ps[0]!.get());
for (const i of [1, 2]) { try { console.log(ps[i]!.get()); } catch (e) { console.log("threw", e instanceof TypeError); } }
