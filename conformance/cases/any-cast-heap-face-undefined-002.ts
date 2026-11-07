// an undefined asserted out of any into a Map / Set / Date keeps
// reading as undefined wherever it flows
const u: any = process.argv.length > 100 ? new Map() : undefined;
const m = u as Map<string, number>;

function takes(x: Map<string, number> | undefined): string {
  return x === undefined ? "param undefined" : "param map";
}
console.log(takes(m));

class Holder {
  constructor(public slot: Map<string, number> | undefined) {}
}
const h = new Holder(m);
console.log(h.slot === undefined, typeof h.slot);
if (m) {
  console.log("truthy");
} else {
  console.log("falsy");
}
console.log((m as any) === undefined, m == null);
console.log(JSON.stringify({ m }));
console.log(m);

const d = (process.argv.length > 100 ? new Date(0) : undefined) as any as Date;
console.log(d === undefined, typeof d);
const s = u as Set<number>;
console.log(s ?? "fallback");
