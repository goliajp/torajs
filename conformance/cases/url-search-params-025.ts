// a proxy as the init: @@iterator is read with one get, then the
// record conversion asks ownKeys once and, for each key,
// getOwnPropertyDescriptor and, when it is enumerable, get
const log: string[] = [];
const name = (k: any): string => (typeof k === "symbol" ? "@@" : String(k));
const target: any = { a: "1", b: "2" };
Object.defineProperty(target, "h", { value: "3", enumerable: false });
const p = new Proxy(target, {
  get(t: any, k: any, r: any) {
    log.push("get " + name(k));
    return Reflect.get(t, k, r);
  },
  has(t: any, k: any) {
    log.push("has " + name(k));
    return Reflect.has(t, k);
  },
  ownKeys(t: any) {
    log.push("ownKeys");
    return Reflect.ownKeys(t);
  },
  getOwnPropertyDescriptor(t: any, k: any) {
    log.push("gopd " + name(k));
    return Reflect.getOwnPropertyDescriptor(t, k);
  },
});
const q = new URLSearchParams(p);
console.log(q.toString());
console.log(log.join(", "));
