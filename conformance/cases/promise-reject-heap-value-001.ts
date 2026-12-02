// Promise.reject with a refcounted value that is neither a string nor an
// object literal: the rejected cell owns the value, so `.catch` and the
// await rejection exit both read it back as itself, and a borrowed
// binding stays usable after the promise is gone.

async function viaAwait(label: string, p: Promise<any>): Promise<any> {
  try {
    await p;
    console.log(label, "not thrown");
    return undefined;
  } catch (e) {
    console.log(label, typeof e);
    return e;
  }
}

const big = 10n ** 30n;
const m = new Map([[1, 2]]);
const s = new Set([1]);
const wm = new WeakMap();
const ws = new WeakSet();
const target = {};
const wr = new WeakRef(target);
const k = {};

Promise.reject(10n).catch((e) => console.log("catch big", typeof e, e));
Promise.reject(new Map([[1, 2]])).catch((e) => console.log("catch map", typeof e, e.size));
Promise.reject(new Set([1, 2])).catch((e) => console.log("catch set", typeof e, e.size));
Promise.reject(new WeakMap()).catch((e) => console.log("catch wm", typeof e, e instanceof WeakMap));
Promise.reject(new WeakSet()).catch((e) => console.log("catch ws", typeof e, e instanceof WeakSet));
Promise.reject(new WeakRef(target)).catch((e) => console.log("catch wr", typeof e, e.deref() === target));
await null;
await null;

const eb = await viaAwait("await big", Promise.reject(10n));
console.log("await big value", eb);
const em = await viaAwait("await map", Promise.reject(new Map([[1, 2], [3, 4]])));
console.log("await map size", em.size, em.get(3));
const es = await viaAwait("await set", Promise.reject(new Set([1, 2, 3])));
console.log("await set size", es.size, es.has(2));
const ew = await viaAwait("await wm", Promise.reject(new WeakMap()));
console.log("await wm", ew instanceof WeakMap);
const ews = await viaAwait("await ws", Promise.reject(new WeakSet()));
console.log("await ws", ews instanceof WeakSet);
const ewr = await viaAwait("await wr", Promise.reject(new WeakRef(target)));
console.log("await wr", ewr instanceof WeakRef, ewr.deref() === target);
await viaAwait("await map iter", Promise.reject(new Map([[1, 2]]).entries()));
await viaAwait("await arr iter", Promise.reject([1].values()));

Promise.reject(big).catch((e) => console.log("borrow big", e === big, e + 1n));
Promise.reject(m).catch((e) => console.log("borrow map", e === m, e.size));
Promise.reject(s).catch((e) => console.log("borrow set", e === s, e.size));
Promise.reject(wm).catch((e) => console.log("borrow wm", e === wm));
Promise.reject(ws).catch((e) => console.log("borrow ws", e === ws));
Promise.reject(wr).catch((e) => console.log("borrow wr", e === wr));
m.set(3, 4);
s.add(2);
wm.set(k, 1);
ws.add(k);
console.log("sync", big + 1n, m.size, s.size, wm.has(k), ws.has(k), wr.deref() === target);
await null;
await null;
m.set(5, 6);
s.add(3);
console.log("after", big + 2n, m.size, m.get(5), s.size, wm.get(k), ws.has(k), wr.deref() === target);
