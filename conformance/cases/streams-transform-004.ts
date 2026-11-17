// readable.cancel and writable.abort call transformer.cancel once, a
// rejected flush errors the readable side, and a cancel while flush is
// pending answers the flush's outcome without calling cancel
let n = 0;
const a = new TransformStream({ cancel(reason: any) { n++; console.log("a cancel", reason, n); } });
const aw = a.writable.getWriter();
a.readable.cancel("stop").then(() => console.log("a cancel done"));
aw.closed.then(() => {}, (e: any) => console.log("a w closed", e));
const b = new TransformStream({ cancel(reason: any) { console.log("b cancel", reason); } });
const br = b.readable.getReader();
b.writable.abort("gone").then(() => console.log("b abort done"));
br.closed.then(() => {}, (e: any) => console.log("b r closed", e));
const c = new TransformStream({ flush() { return Promise.reject(new Error("flush failed")); } });
const cr = c.readable.getReader();
c.writable.close().then(() => console.log("c closed"), (e: any) => console.log("c close", e.message));
cr.closed.then(() => {}, (e: any) => console.log("c r", e.message));
let gate: any = null;
let m = 0;
const d = new TransformStream({
  flush() { return new Promise((res: any) => { gate = res; }); },
  cancel(reason: any) { m++; console.log("d cancel", reason); },
});
const dr = d.readable;
d.writable.close().then(() => console.log("d close ok"), (e: any) => console.log("d close", e));
setTimeout(() => {
  dr.cancel("late").then(() => console.log("d cancel ok", m), (e: any) => console.log("d cancel rej", e, m));
  gate();
}, 0);
