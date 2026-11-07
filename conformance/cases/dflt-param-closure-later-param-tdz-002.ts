// §10.2.11: a later parameter is uninitialized until its own turn, so a
// default closure that reads it and is called earlier throws a
// ReferenceError (an async one rejects). Called after the parameter is
// bound, the same closure reads its value. An outer `var b` is never
// what such a closure reads.

var b = 100;

function probe(label: string, run: () => any) {
  try {
    console.log(label, run());
  } catch (e) {
    console.log(label, e instanceof ReferenceError);
  }
}

probe("own-default", () => ((f = () => b, b = f()) => b)());
probe("middle", () => ((f = () => b, a = f(), b = 1) => a)());
probe("passed", () => ((f = () => b, a = f(), b) => a)(undefined, undefined, 4));
function decl(f = () => b, a = f(), b = 1) {
  return a;
}
probe("decl", () => decl());
function declOwn(f = () => b, b = f()) {
  return b;
}
probe("decl-own", () => declOwn());
probe("after", () => ((f = () => b, a = [f][0], b = 2) => a())());
probe("inert", () => ((f = () => b, a = f, b = 3) => a())());
probe("passed-f", () => ((f = () => b, b = f()) => b)(() => 5));

const p1 = ((a = (async () => b)(), b = 9) => a)();
async function asyncDecl(a = (async () => b)(), b = 9) {
  return a;
}
const p2 = (function (a = (async () => b)(), b = 9) {
  return a;
})();
for (const [label, p] of [
  ["async-arrow", p1],
  ["async-fn", p2],
  ["async-decl", asyncDecl()],
] as [string, Promise<any>][]) {
  p.then(
    (v) => console.log(label, "resolved", v),
    (e) => console.log(label, "rejected", e instanceof ReferenceError),
  );
}
