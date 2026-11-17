// transformer is an optional object: null and primitives throw before the strategies are read
const log: string[] = [];
const ws: any = { get highWaterMark() { log.push("w.hwm"); return 1; } };
for (const t of [null, 1, "s", true]) {
  try { new TransformStream(t as any, ws); console.log("ok"); } catch (e: any) { console.log(String(t), e.name); }
}
console.log("strategy reads", log.length);
const f: any = function () {};
f.transform = (x: any, c: any) => c.enqueue(x + 1);
const ts = new TransformStream(f);
const w = ts.writable.getWriter();
ts.readable.getReader().read().then((v: any) => console.log("function transformer", v.value));
w.write(1);
