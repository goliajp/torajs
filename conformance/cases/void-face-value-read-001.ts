// A `() => void` face accepts a function that returns a value, and a
// call through the face answers that value (TS checks the face, the
// run-time call is ordinary). Each read below observes it.
function each(f: (x: number) => void) {
  console.log(f(2));
}
each((x) => [x, x]);

const h: () => void = () => 7;
console.log(h());
const r = h();
console.log(r);
console.log(h() as any);

function f0() {}
function g0() {
  return 1;
}
let k = f0;
k = g0;
console.log(k());

function ret(cb: () => void): any {
  return cb();
}
console.log(ret(() => "s"));

function ty(cb: () => void) {
  console.log(typeof cb());
}
ty(() => 3);

function tpl(cb: () => void) {
  console.log(`v=${cb()}`);
}
tpl(() => 4);

function js(cb: () => void) {
  console.log(JSON.stringify([cb()]));
}
js(() => 5);

// one slot, one void body and one valued body
function mix(cb: () => void) {
  console.log(cb());
}
mix(() => {});
mix(() => 8);

// a slot that only ever holds void bodies still reads undefined
function pure(cb: (s: string) => void) {
  console.log("pure", cb("p"));
}
pure((s) => {
  console.log(s);
});
pure(function (s) {
  console.log("fn", s);
});
console.log("done");
