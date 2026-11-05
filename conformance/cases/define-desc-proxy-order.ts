// ToPropertyDescriptor over a Proxy: has then get, per field, clause order
const log: string[] = [];
const target: any = { value: 1, writable: true };
const p: any = new Proxy(target, {
  has(t: any, k: any) { log.push("has:" + String(k)); return k in t; },
  get(t: any, k: any, r: any) { log.push("get:" + String(k)); return t[k]; },
});
const o: any = {};
Object.defineProperty(o, "x", p);
console.log(log.join(","));
const d = Object.getOwnPropertyDescriptor(o, "x") as any;
console.log(d.value, d.writable, d.enumerable, d.configurable);
// a throwing has trap stops the read
const q: any = new Proxy({}, { has(_t: any, k: any) { if (k === "value") throw new RangeError("h"); return false; } });
try { Object.defineProperty({}, "y", q); } catch (e: any) { console.log(e.constructor.name, e.message); }
// revoked proxy
const r = Proxy.revocable({}, {});
r.revoke();
try { Object.defineProperty({}, "z", r.proxy as any); } catch (e: any) { console.log(e instanceof TypeError); }
