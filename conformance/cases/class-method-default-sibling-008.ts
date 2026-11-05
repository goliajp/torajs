class P {
  k(x = 1): string {
    return "Pk:" + x;
  }
  s(x = "a long default string"): string {
    return "Ps:" + x;
  }
}
class Q {
  k(x = "q"): string {
    return "Qk:" + x;
  }
  s(x = "another long default"): string {
    return "Qs:" + x;
  }
}
function viaP(p: P): string {
  return p.k() + " " + p.s();
}
console.log(viaP(new P()), viaP(new Q() as any));
const held = new Map<string, any>();
held.set("q", new Q());
console.log((held.get("q") as P).k(), (held.get("q") as P).s());
