// Proxy.revocable reached through the constructor value
const P: any = Proxy;
const r: any = P.revocable;
console.log(typeof r, r.length, r.name);
console.log(r === P.revocable);
console.log(Object.prototype.hasOwnProperty.call(r, "prototype"));
console.log(Object.isExtensible(r), Object.prototype.toString.call(r));
const pr: any = r({ c: 3 }, {});
console.log(pr.proxy.c, typeof pr.revoke);
pr.revoke();
try {
  pr.proxy.c;
  console.log("no throw");
} catch (e) {
  console.log(e instanceof TypeError);
}
try {
  new r({}, {});
  console.log("no throw");
} catch (e) {
  console.log(e instanceof TypeError);
}
const pq: any = P.revocable({ d: 4 }, {});
console.log(pq.proxy.d);
