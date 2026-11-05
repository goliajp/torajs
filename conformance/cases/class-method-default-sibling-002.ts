class P {
  m(b: number, c = 5): string {
    return "P:" + b + ":" + c;
  }
  s(x = "p"): string {
    return "Ps:" + x;
  }
  f(on = true): string {
    return "Pf:" + on;
  }
  r(a: number, k = 2): number {
    return a * k;
  }
}
class Q {
  m(b: number, c = 9): string {
    return "Q:" + b + ":" + c;
  }
  s(x = "q"): string {
    return "Qs:" + x;
  }
  f(on = false): string {
    return "Qf:" + on;
  }
  r(a: number, k = 3): number {
    return a * k;
  }
}
class Z {
  m(): string {
    return "Z";
  }
}
function viaP(p: P): string {
  return p.m(1) + " " + p.m(1, undefined) + " " + p.m(1, 7) + " " + p.s() + " " + p.f() + " " + p.r(4);
}
console.log(viaP(new Q()));
console.log(viaP(new P()));
const direct = new P();
console.log(direct.m(2), direct.s(), direct.f(), direct.r(5));
let sum = 0;
for (let i = 0; i < 1000; i++) sum += direct.r(i);
console.log(sum);
const held = new Map<string, any>();
held.set("q", new Q());
console.log((held.get("q") as P).m(3), (held.get("q") as P).s(), (held.get("q") as P).r(2));
console.log(new Z().m());
