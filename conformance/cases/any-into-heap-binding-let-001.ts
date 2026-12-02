// a binding of a heap type initialized with an any value holds the
// value as it is: whatever its kind, typeof and member reads follow it
const vals: any[] = [5, "ab", null, undefined, { x: 1 }, 10n];
function tag(v: any): string {
  return v === null ? "null" : typeof v;
}
function run(name: string, own: any, read: (a: any) => string): void {
  for (const a of [own, ...vals]) {
    try {
      console.log(name, tag(a), read(a));
    } catch (e: any) {
      console.log(name, tag(a), "throws", e instanceof TypeError);
    }
  }
}
run("map", new Map<string, number>([["k", 1]]), (a: any): string => {
  const v: Map<string, number> = a;
  return typeof v + " " + v.size + " " + v.get("k");
});
run("set", new Set<number>([1]), (a: any): string => {
  const v: Set<number> = a;
  return typeof v + " " + v.size + " " + v.has(1);
});
run("wmap", new WeakMap<object, number>(), (a: any): string => {
  const v: WeakMap<object, number> = a;
  return typeof v + " " + v.has({});
});
run("wset", new WeakSet<object>(), (a: any): string => {
  const v: WeakSet<object> = a;
  return typeof v + " " + v.has({});
});
run("wref", new WeakRef({ y: 1 }), (a: any): string => {
  const v: WeakRef<{ y: number }> = a;
  return typeof v + " " + typeof v.deref();
});
run("date", new Date(0), (a: any): string => {
  const v: Date = a;
  return typeof v + " " + v.getTime();
});
run("re", /a/, (a: any): string => {
  const v: RegExp = a;
  return typeof v + " " + v.source;
});
run("bigint", 7n, (a: any): string => {
  const v: bigint = a;
  return typeof v + " " + (v + 1n);
});
run("symbol", Symbol("s"), (a: any): string => {
  const v: symbol = a;
  return typeof v + " " + v.description;
});
run("promise", Promise.resolve(3), (a: any): string => {
  const v: Promise<number> = a;
  return typeof v + " " + (v instanceof Promise);
});
