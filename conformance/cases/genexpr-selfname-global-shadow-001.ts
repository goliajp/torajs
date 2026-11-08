// §15.5.5 / §15.6.5 / §15.8.5 / §15.2.5: a named function expression binds
// its own name in an environment between the enclosing scope and its body,
// so the body reads the function even where a top-level binding of the
// same name exists (written or not), in a parameter default or anywhere.
let g: any = 1;
g = 2;
let k: any = "k";
var v: any = 3;
v = 4;
function d() {
  return "decl";
}

function a(f = function* g() { yield typeof g; }) {
  return f().next().value;
}
console.log("default", a(), typeof g);

const h = function* g() { yield typeof g; };
console.log("plain", h().next().value);

const hk = function* k() { yield typeof k; };
console.log("unwritten", hk().next().value, k);

const hv = function* v() { yield typeof v; };
console.log("var", hv().next().value, v);

const hd = function* d() { yield typeof d; };
console.log("over-decl", hd().next().value, d());

const same = function* g() { yield g; };
console.log("identity", same().next().value === same);

const ag = async function* g() { yield typeof g; };
ag().next().then((r) => console.log("async-gen", r.value));

function b(f = async function* g() { yield typeof g; }) {
  return f().next();
}
b().then((r) => console.log("async-gen-default", r.value));

const af = async function g() { return typeof g; };
af().then((r) => console.log("async-fn", r));

const nf = function g() { return typeof g; };
console.log("fn", nf());

function c(f = function g() { return typeof g; }) {
  return f();
}
console.log("fn-default", c());

const strictWrite = function* g() {
  try {
    g = 5;
  } catch (e) {
    yield (e as any).constructor.name;
  }
  yield typeof g;
};
const it = strictWrite();
console.log("strict-write", it.next().value, it.next().value, g);
