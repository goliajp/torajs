// logical assignments, conditional literals and a default-value closure
// store into the binding like a plain assignment
function logical() {
  let xs = [1, 2];
  xs &&= [null, 2];
  let ss = ["a"];
  ss ||= [null];
  let bs = [true];
  bs &&= [null, false];
  return String(xs[0] === null) + xs.length + ss[0] + String(bs[0]);
}
console.log(logical());

function cond(c: boolean) {
  let xs = [1, 2];
  xs = c ? [3] : [undefined, null];
  return String(xs[0]) + String(xs[1]);
}
console.log(cond(false), cond(true));

let gs = [1, 2];
function setter(f = () => {
  gs = [null, 9];
}) {
  f();
}
setter();
console.log(gs[0], gs[1]);

let ns = ["a", "b"];
ns ??= ["c"];
console.log(ns.join());
