// Function values spread into, or passed as, a rest parameter of a
// `=> void` element type. A value-returning function fits a `=> void`
// slot, and a call through the slot still answers what the function
// returns.
type F = () => void;

function reads(...gs: F[]) {
  for (const g of gs) g();
  console.log(gs.length);
}
const cb = () => {
  console.log("cb");
};
reads(...([cb] as F[]));

function each(...fs: (() => void)[]) {
  for (const f of fs) console.log(f());
  console.log(fs.length);
}
each(...[() => [2]]);
each(...[() => [2], () => [3, 4]]);
each(() => [7]);
const fa = [() => "s"];
each(...fa);

function eachArr(fs: (() => void)[]) {
  for (const f of fs) console.log(f());
}
eachArr(fa);
eachArr([() => 5]);

// a function behind `any`, spread as a tuple or passed one by one
function t(...gs: F[]) {
  for (const g of gs) g();
  console.log(gs.length);
}
const held: any = [
  () => {
    console.log("hit");
  },
];
t(...(held as [F]));
const v: any = () => {
  console.log("v");
};
t(v);
t(v, v);
t(...held, v);

// a `=> void` array parameter may push a function returning nothing,
// and a reader typed by the caller's element sees what it returns
function pushes(fs: (() => void)[]) {
  fs.push(() => {});
}
const fs2: (() => string)[] = [() => "x"];
pushes(fs2);
console.log(fs2.length, fs2[0]().length);
try {
  console.log(fs2[1]().length);
} catch (e) {
  console.log("caught", e instanceof TypeError);
}
