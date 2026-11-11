// `constructor` read off each kind of declared function through its
// own name (§20.2.3.1 / §27.7.3.1 / §27.3.3.1 / §27.4.3.1): the
// constructor of the function's kind, and an own `constructor` entry
// shadows it.

function f() {
  return 1;
}
function* g() {
  yield 1;
}
async function af() {
  return 1;
}
async function* ag() {
  yield 1;
}
function h() {
  return 2;
}

console.log("plain:", f.constructor === Function, f.constructor.name);
console.log("generator:", g.constructor === Object.getPrototypeOf(g).constructor, g.constructor.name);
console.log("async:", af.constructor === Object.getPrototypeOf(af).constructor, af.constructor.name);
console.log("async generator:", ag.constructor === Object.getPrototypeOf(ag).constructor, ag.constructor.name);
console.log("distinct:", g.constructor !== f.constructor, ag.constructor !== af.constructor);
const hx: any = h;
hx.constructor = 7;
console.log("own entry:", h.constructor, hx.constructor);
