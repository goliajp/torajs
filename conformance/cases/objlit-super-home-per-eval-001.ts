// object-literal homes: one per evaluation in loop bodies, a ternary
// and a short circuit; the parent's method sees the call's receiver
const proto: any = { x: 1, who() { return "who:" + this.tag; } };
function take(o: any) { return o.m(); }
let c = 0;
const out: string[] = [];
while (c < 2) {
  out.push(take(Object.setPrototypeOf({ tag: "w" + c, m() { return super.who(); } }, proto)));
  c++;
}
for (let i = 0; i < 2; i++) {
  const o: any = Object.setPrototypeOf({ tag: "f" + i, m() { return super.who() + super.x; } }, proto);
  out.push(o.m());
}
let j = 0;
while (j < 2) out.push(take(Object.setPrototypeOf({ tag: "nb" + j++, m() { return super.who(); } }, proto)));
const flag = out.length > 3;
const t: any = flag
  ? Object.setPrototypeOf({ tag: "yes", m() { return super.who(); } }, proto)
  : Object.setPrototypeOf({ tag: "no", m() { return super.who(); } }, proto);
out.push(t.m());
const s: any = (flag && Object.setPrototypeOf({ tag: "and", m() { return super.who(); } }, proto)) || null;
out.push(s.m());
const ms: any[] = [];
for (let k = 0; k < 3; k++) ms.push({ k, m() { return super.toString === Object.prototype.toString; } });
out.push(String(ms.every((x) => x.m())));
console.log(out.join(","));
function f() { return { a: 1, m() { return super.toString === Object.prototype.toString; } }; }
const n = f().a * 2;
console.log(n, f().m());
