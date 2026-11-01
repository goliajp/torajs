// An instance of another class read from a nullable source (a map's
// value, a `T | null` return, an element of an array of `T |
// undefined`) and cast to a class type reads its own fields and runs
// its own method, inline and through a binding.
class N {
  x = 1;
  sum(): number {
    return this.x + 100;
  }
}
class P {
  y = 7;
  x = 2;
  sum(): number {
    return this.x + 5;
  }
}
class Q {
  y = 8;
  x = 3;
  sum = (): number => 9;
}
interface I {
  y: number;
  x: number;
  sum(): number;
}
const m = new Map<string, P>();
m.set("a", new P());
console.log("map", (m.get("a") as N).x, (m.get("a") as N).sum());
const mi = new Map<string, I>();
mi.set("b", new P());
console.log("iface", (mi.get("b") as N).x, (mi.get("b") as N).sum());
const mq = new Map<string, Q>();
mq.set("c", new Q());
console.log("field", (mq.get("c") as N).x, (mq.get("c") as N).sum());
function maybe(k: number): P | null {
  return k > 0 ? new P() : null;
}
console.log("nullable", (maybe(1) as N).x, (maybe(1) as N).sum());
const n = maybe(2) as N;
console.log("bound", n.x, n.sum());
const qs: (Q | undefined)[] = [new Q()];
console.log("elem", (qs[0] as N).x, (qs[0] as N).sum());
console.log("own", new N().sum(), (new Map([["d", new N()]]).get("d") as N).sum());
