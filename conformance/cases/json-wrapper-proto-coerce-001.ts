// a write to Number.prototype / String.prototype / Object.prototype
// reaches every wrapper's ToPrimitive, JSON.stringify's included

const n: any = new Number(4);
const s: any = new String("abc");
console.log(JSON.stringify([n, s]), +n, String(s));

const numValueOf = Number.prototype.valueOf;
Number.prototype.valueOf = function () {
  return 9;
};
console.log(JSON.stringify([n, new Number(1)]), +n, n * 2, String(n));
Number.prototype.valueOf = numValueOf;
console.log(JSON.stringify(n), +n);

const strToString = String.prototype.toString;
String.prototype.toString = function () {
  return "patched";
};
console.log(JSON.stringify({ s }), String(s), `${s}`);
console.log(JSON.stringify({ x: [1] }, null, new String("**")));
String.prototype.toString = strToString;
console.log(JSON.stringify(s), String(s));

(Object.prototype as any)[Symbol.toPrimitive] = function (hint: string) {
  return hint === "number" ? 11 : "eleven";
};
console.log(JSON.stringify([n, s]), +n, String(s));
delete (Object.prototype as any)[Symbol.toPrimitive];
console.log(JSON.stringify([n, s]), +n, String(s));
