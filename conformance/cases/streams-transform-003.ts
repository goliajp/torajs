// a transform that throws, controller.terminate (and enqueue after it)
// and controller.error from start, as seen on both sides
const a = new TransformStream({ transform(chunk: any, c: any) { if (chunk === 2) { throw new Error("bad " + chunk); } c.enqueue(chunk); } });
const aw = a.writable.getWriter();
const ar = a.readable.getReader();
aw.write(1).then(() => console.log("a w1 ok"), (e: any) => console.log("a w1", e.message));
aw.write(2).then(() => console.log("a w2 ok"), (e: any) => console.log("a w2", e.message));
ar.read().then((v: any) => console.log("a r1", v.value), (e: any) => console.log("a r1 err", e.message));
ar.read().then((v: any) => console.log("a r2", v.value), (e: any) => console.log("a r2 err", e.message));
aw.closed.then(() => console.log("a closed"), (e: any) => console.log("a closed err", e.message));
let bc: any = null;
const b = new TransformStream({ start(c: any) { bc = c; } });
const br = b.readable.getReader();
const bw = b.writable.getWriter();
setTimeout(() => {
  bc.enqueue("t");
  bc.terminate();
  try { bc.enqueue("late"); } catch (e: any) { console.log("b enqueue after terminate", e.name); }
  br.read().then((v: any) => console.log("b r1", v.value, v.done));
  br.read().then((v: any) => console.log("b r2", v.value, v.done));
  bw.closed.then(() => console.log("b closed"), (e: any) => console.log("b w closed err", e.name));
  const c = new TransformStream({ start(k: any) { k.error(new Error("boom")); } });
  c.readable.getReader().closed.then(() => {}, (e: any) => console.log("c r", e.message));
  c.writable.getWriter().closed.then(() => {}, (e: any) => console.log("c w", e.message));
}, 0);
