// A declared function reached through an immutable `const h = p`
// alias and handed to `.then` over a promise held in a `Promise<any>`
// binding. The alias holds the declaration itself (§9.4.2), and the
// handler is called with the settled value as it is (§27.2.5.4).

function p(x: number) {
  console.log(x, typeof x);
}
const h = p;
const k = h;

function mk(): any {
  return Promise.resolve(0).then(() => new Map([[1, 2]]));
}
function mkStr(): any {
  return Promise.resolve(0).then(() => "7");
}
function mkBig(): any {
  return Promise.resolve(0).then(() => 10n);
}

const q1: Promise<any> = mk();
await q1.then(h);
const q2: Promise<any> = mkStr();
await q2.then(h);
const q3: Promise<any> = mkBig();
await q3.then(k);
const q4: Promise<any> = Promise.resolve(0).then(() => 5);
await q4.then(k);
console.log("end");
