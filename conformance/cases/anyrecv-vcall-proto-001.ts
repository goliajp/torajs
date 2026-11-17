class P { v: number = 1; toString(): string { return "42"; } }
class Q extends P { toString(): string { return "42"; } }
const ps: P[] = [new Q()];
const u: any = ps;
u.push(42);
console.log(ps[0].toString());
try { console.log(ps[1].toString()); } catch (e) { console.log("threw", e instanceof TypeError); }
