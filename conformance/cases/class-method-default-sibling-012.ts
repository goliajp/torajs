// an omitted argument stays absent from `arguments`, whatever default the body binds
class P {
  m(a: number, b = 5) {
    return "P" + arguments.length + ":" + arguments[1] + ":" + b;
  }
}
class Q {
  m(a: number, b = 6) {
    return "Q" + arguments.length + ":" + arguments[1] + ":" + b;
  }
}
function viaP(p: P) {
  return p.m(1);
}
console.log(viaP(new P()), viaP(new Q()));
const mp = new Map<string, any>();
mp.set("q", new Q());
console.log((mp.get("q") as P).m(2));
console.log((mp.get("q") as P).m(2, undefined));
