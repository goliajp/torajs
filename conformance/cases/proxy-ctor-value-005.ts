// members of the Proxy constructor called and read through an alias
const t: any = { a: 1 };
const h: any = {};
const P = Proxy;
const r1 = P.revocable(t, h);
console.log(typeof r1.proxy, typeof r1.revoke, r1.proxy.a);
const rv = P.revocable;
const r2 = rv(t, h);
console.log(typeof r2.proxy, r2.proxy.a);
console.log(P.length, P.name);
function f() { return Proxy; }
const r3 = f().revocable(t, h);
r3.revoke();
let threw = false;
try { r3.proxy.a; } catch (e) { threw = e instanceof TypeError; }
console.log(threw);
let n = 0;
for (let i = 0; i < 1000; i++) { const q = Proxy; if (q === P) n++; }
console.log(n);
