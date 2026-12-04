// A declared function handed bare to `.then` / `.catch` over a promise
// held in a `Promise<any>` binding initialised from an unannotated
// call. §27.2.5.4 calls each handler with the settled value or the
// reason as it is, and §10.2.1.3 binds it unconverted, so a
// `(x: number)` / `(x: boolean)` / `(x: string)` handler sees a Map, a
// BigInt or a string with its own type.

function mkMap() {
  return Promise.resolve(0).then(() => new Map([[1, 2]]));
}
function mkBig() {
  return Promise.resolve(0).then(() => 10n);
}
function mkStr() {
  return Promise.resolve(0).then(() => "7");
}
function rejMap() {
  return Promise.reject(new Map([[1, 2]]));
}
function rejStr() {
  return Promise.reject("7");
}

function f(x: number): number {
  console.log("f", x, typeof x);
  return 7;
}
function b(x: boolean): number {
  console.log("b", x, typeof x);
  return 8;
}
function s(x: string): number {
  console.log("s", x, typeof x);
  return 9;
}
function h(x: number): number {
  console.log("h", x, typeof x);
  return 10;
}

const q1: Promise<any> = mkMap();
const q2: Promise<any> = mkBig();
const q3: Promise<any> = mkStr();
console.log(await q1.then(f));
console.log(await q2.then(f));
console.log(await q3.then(f));
console.log(await q3.then(b));
console.log(await q1.then(s));

const r1: Promise<any> = rejMap();
const r2: Promise<any> = rejStr();
console.log(await r1.catch(f));
console.log(await r2.catch(f));

// both legs of the two-handler form
const q4: Promise<any> = mkStr();
const r3: Promise<any> = rejStr();
console.log(await q4.then(f, h));
console.log(await r3.then(f, h));

// a value that fits still takes the typed body
const q5: Promise<any> = Promise.resolve(0).then(() => 41);
console.log(await q5.then(f));
