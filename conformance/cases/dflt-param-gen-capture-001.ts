// §10.2.11: a function literal in a parameter's default closes over the
// parameter environment, and §15.2.5 / §15.5.5 bind a named function
// expression's own name inside its own environment. A generator
// expression whose captured parameter is written somewhere in the
// program (here, by unrelated functions with a parameter or local of
// the same name) still reads that parameter, live.

function s(f: any = 1) {
  f = 7;
  return f;
}
function t(f: number = 2) {
  f += 1;
  return f;
}
function u() {
  let f: any = 1;
  f = 9;
  return f;
}
function w(a: any = 1) {
  a++;
  return a;
}
console.log("writers", s(), t(), u(), w());

function gen(f = function* () { yield typeof f; }) {
  return f().next().value;
}
console.log("gen", gen(), gen(undefined));

function genTyped(f: any = function* () { yield typeof f; }) {
  return f().next().value;
}
console.log("gen-any", genTyped());

function agen(f = async function* () { yield typeof f; }) {
  return f().next();
}
agen().then((r) => console.log("async-gen", r.value));

class C {
  m(f = function* () { yield typeof f; }) {
    return f().next().value;
  }
}
console.log("method", new C().m());

const o = {
  m(f = function* () { yield typeof f; }) {
    return f().next().value;
  },
};
console.log("object-method", o.m());

const arrow = (f = function* () { yield typeof f; }) => f().next().value;
console.log("arrow", arrow());

function prior(a = 1, f = function* () { yield a; }) {
  return f().next().value;
}
console.log("prior", prior(), prior(4));

function later(f = function* () { yield a; }, a = 3) {
  return f().next().value;
}
console.log("later", later());

function priorWritten(a = 1, f = function* () { yield a; }) {
  a = 9;
  return f().next().value;
}
console.log("prior-written", priorWritten());

function selfWritten(f = function* () { yield typeof f; }) {
  const g = f;
  f = 5;
  return g().next().value;
}
console.log("self-written", selfWritten());

function live(f: any = function* () { yield typeof f; yield typeof f; }) {
  const it = f();
  const first = it.next().value;
  f = 3;
  return [first, it.next().value];
}
console.log("live", live());

function two(f = function* () { yield typeof f; }, h = function* () { yield typeof f; }) {
  return [f().next().value, h().next().value];
}
console.log("two", two());

function named(f = function g() { return typeof g + typeof f; }) {
  return f();
}
console.log("named", named());

const namedArrow = (f = function g() { return typeof g + typeof f; }) => f();
console.log("named-arrow", namedArrow());

function namedPrior(x = 5, f = function g() { return x + typeof g; }) {
  return f();
}
console.log("named-prior", namedPrior());

function namedGen(f = function* g() { yield typeof g + typeof f; }) {
  return f().next().value;
}
console.log("named-gen", namedGen());
