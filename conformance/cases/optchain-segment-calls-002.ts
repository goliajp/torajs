// calls past the first in an optional chain's segment, on arrays and maps
const Z = process.argv.length > 99 ? 1 : 0;
function show(tag: string, v: unknown): void {
  console.log(tag, String(v), typeof v, v === undefined, v === null);
}
function fn(k: number): number[] | undefined { return k === 0 ? undefined : [3, 1, 2]; }
function mp(k: number): Map<string, number> | undefined { return k === 0 ? undefined : new Map([["a", 1]]); }
function me(k: number): Map<string, number> | undefined { return k === 0 ? undefined : new Map<string, number>(); }
let s = 0;
show("arr-foreach", fn(Z + 1)?.forEach((x) => { s += x; }));
show("map-foreach", mp(Z + 1)?.forEach((v) => { s += v; }));
console.log("s", s);
show("map-clear", mp(Z + 1)?.clear());
show("arr-sort", fn(Z + 1)?.sort().join(","));
show("arr-reverse", fn(Z + 1)?.reverse().join(","));
show("map-set-size", mp(Z + 1)?.set("k", 1).size);
show("values-done", fn(Z + 1)?.values().next().done);
show("values-value", fn(Z + 1)?.values().next().value);
show("keys-empty-value", me(Z + 1)?.keys().next().value);
show("keys-empty-done", me(Z + 1)?.keys().next().done);
show("entries-value", mp(Z + 1)?.entries().next().value?.[1]);
show("base-foreach", fn(Z)?.forEach((x) => { s += x; }));
show("push-len", fn(Z + 1)?.push(9));
show("splice-pop", fn(Z + 1)?.splice(0, 1).pop());
show("fill", fn(Z + 1)?.fill(0).join(","));
