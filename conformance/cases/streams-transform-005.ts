// the constructor reads both strategies before the transformer's
// members in dictionary order; RangeError and TypeError cases, the
// controller cannot be constructed, and a TransformStream is not
// cloneable
const log: string[] = [];
const t: any = {};
for (const k of ["start", "transform", "flush", "cancel", "readableType", "writableType"]) {
  Object.defineProperty(t, k, { get() { log.push("t." + k); return undefined; } });
}
const ws: any = {};
const rs: any = {};
for (const [o, p] of [[ws, "w"], [rs, "r"]] as any[]) {
  Object.defineProperty(o, "highWaterMark", { get() { log.push(p + ".hwm"); return 1; } });
  Object.defineProperty(o, "size", { get() { log.push(p + ".size"); return undefined; } });
}
new TransformStream(t, ws, rs);
console.log(log.join(" "));
const tries: any[] = [
  () => new TransformStream({ readableType: "bytes" } as any),
  () => new TransformStream({ writableType: "bytes" } as any),
  () => new TransformStream({ transform: 5 } as any),
  () => new TransformStream(5 as any),
  () => new TransformStream({}, { highWaterMark: -1 }, { highWaterMark: -2 }),
  () => new TransformStream({}, { highWaterMark: 1 }, { highWaterMark: NaN }),
  () => new TransformStream({}, { highWaterMark: 1 }, { highWaterMark: -1 }),
  () => new TransformStream({}, { highWaterMark: -1 }, { highWaterMark: 1 }),
  () => new (TransformStreamDefaultController as any)(),
];
for (const f of tries) {
  try { f(); console.log("ok"); } catch (e: any) { console.log(e.name); }
}
try { structuredClone(new TransformStream()); } catch (e: any) { console.log(e.name); }
