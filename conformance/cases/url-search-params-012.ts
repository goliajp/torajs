// a class expression extending URLSearchParams
const Q = class extends URLSearchParams {};
console.log(new Q({ a: "1", b: "2" }).toString());
console.log(new Q([["p", "q"]]).toString());
console.log(new Q("s=1&t").toString());
const q = new Q("z=26");
console.log(q.get("z"), q instanceof URLSearchParams);
console.log(new URLSearchParams(q).toString());
