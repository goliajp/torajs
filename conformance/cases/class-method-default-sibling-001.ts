class P {
  m(b: number, c = 5) {
    return "P" + arguments.length + ":" + b + ":" + c;
  }
}
class Q {
  m(b: number, c = 9) {
    return "Q" + arguments.length + ":" + arguments[0] + ":" + c;
  }
}
function viaP(p: P) {
  return p.m(1);
}
console.log(viaP(new Q()));
console.log(viaP(new P()));
const mp = new Map<string, any>();
mp.set("q", new Q());
mp.set("p", new P());
console.log((mp.get("q") as P).m(2));
console.log((mp.get("p") as P).m(2));
class R {
  m(b: number, c?: number) {
    return "R" + arguments.length + ":" + b;
  }
}
class T {
  m(b: number, c?: number) {
    return "T" + arguments.length + ":" + arguments[1];
  }
}
const mr = new Map<string, any>();
mr.set("t", new T());
console.log((mr.get("t") as R).m(3));
console.log((mr.get("t") as R).m(3, 4));
