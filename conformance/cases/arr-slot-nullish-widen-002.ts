// a store of null elements widens only the array binding it reaches:
// a same-named binding in another function, block or scope keeps its
// element type, and with it the aliasing a typed binding relies on
function sum(a: number[]) {
  let s = 0;
  for (const x of a) s += x;
  return s;
}

function f1() {
  let xs = [1, 2];
  const ys: number[] = xs;
  xs[0] = 7;
  return ys[0];
}
function g1() {
  let xs = [5];
  xs = [null, 4];
  return xs.length;
}
console.log(f1(), g1());

function f2() {
  let xs = [1, 2];
  return sum(xs);
}
function g2() {
  let xs = [1, 2];
  xs = [null, 4];
  return xs.length;
}
console.log(f2(), g2());

let xs = [1, 2];
function h() {
  let xs = [3, 4];
  const ys: number[] = xs;
  xs[0] = 9;
  return ys[0];
}
const k = () => {
  xs = [null, 5];
};
k();
console.log(h(), xs[0], xs[1], xs.length);
{
  let xs = ["p"];
  xs = ["q", "r"];
  console.log(xs.join("-"));
}

function m() {
  let zs = [1, 2];
  const w = () => {
    zs = [undefined, 2, null];
  };
  w();
  return zs;
}
console.log(m().length, m()[0], m()[2]);

var v = [1, 2];
var v = [null, 3];
console.log(v[0], v[1], v.length);

function outer() {
  let ws = [1, 2];
  function inner() {
    ws = [null, 8];
  }
  inner();
  return ws;
}
console.log(outer()[0], outer()[1]);

class C {
  run() {
    let cs = ["a"];
    cs = ["b", undefined];
    return cs.length;
  }
}
console.log(new C().run());

let ps = [1, 2];
const take = (ps: (number | null)[]) => {
  ps = [null, 1];
  return ps.length;
};
console.log(take([3, null]), sum(ps));

let qs = [4, 5];
function shadow() {
  let qs = ["x"];
  if (qs.length) {
    qs = [null, "y"];
  }
  return qs;
}
console.log(shadow()[1], sum(qs));
