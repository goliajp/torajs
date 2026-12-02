// A resolution value that is not an Object fulfills the promise as it is
// (§27.2.1.3.2 step 8): a BigInt or a string is never probed for `then`,
// even with a callable `then` on its prototype.

(BigInt.prototype as any).then = (r: any) => r(99);
(String.prototype as any).then = (r: any) => r(98);

async function big() {
  return 10n;
}
function bigThen() {
  return Promise.resolve(0).then(() => 10n);
}
async function str() {
  return "a";
}
function strThen() {
  return Promise.resolve(0).then(() => "b");
}

const a: any = big();
const x = await a;
console.log("async", x, typeof x);
const t: any = bigThen();
const y = await t;
console.log("then", y, typeof y);

const xt = await big();
console.log("async typed", xt, typeof xt);
const yt = await bigThen();
console.log("then typed", yt, typeof yt);

const s: any = str();
const u = await s;
console.log("async", u, typeof u);
const st: any = strThen();
const w = await st;
console.log("then", w, typeof w);
