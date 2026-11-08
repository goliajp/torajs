// §10.2.11: a closure in a parameter's default closes over that
// parameter in the parameter environment. Called after the default
// has run it reads the function the default produced (or whatever was
// passed); called inside the default itself the parameter is still
// uninitialized, which is a ReferenceError.

function probe(label: string, run: () => any) {
  try {
    console.log(label, run());
  } catch (e) {
    console.log(label, e instanceof ReferenceError);
  }
}

function plain(f = () => typeof f) {
  return f();
}
probe("decl", () => plain());
probe("decl-undefined", () => plain(undefined));
probe("decl-passed", () => plain(() => "passed"));

function typed(f: () => any = () => typeof f) {
  return f();
}
probe("decl-typed", () => typed());

function prior(a = 1, f = () => a + typeof f) {
  return f();
}
probe("prior-and-self", () => prior());
probe("prior-and-self-passed", () => prior(2));

function fnExpr(f = function () { return typeof f; }) {
  return f();
}
probe("fn-expr", () => fnExpr());

function writes(f: any = () => { f = 5; }) {
  f();
  return f;
}
probe("closure-writes-self", () => writes());

function rec(n: number, f: (k: number) => number = (k) => (k <= 0 ? 0 : k + f(k - 1))) {
  return f(n);
}
probe("recursive-typed", () => rec(4));

function iife(f = (() => f)()) {
  return f;
}
probe("iife-arrow", () => iife());
probe("iife-arrow-passed", () => iife(3 as any));

function iifeFn(f = (function () { return f; })()) {
  return f;
}
probe("iife-fn-expr", () => iifeFn());

function iifeTyped(f: number = (() => f)()) {
  return f;
}
probe("iife-typed", () => iifeTyped());

const arrow = (f = () => typeof f) => f();
probe("arrow", () => arrow());
const arrowTyped = (f: () => string = () => typeof f) => f();
probe("arrow-typed", () => arrowTyped());
const fexpr = function (f = () => typeof f) { return f(); };
probe("fn-expr-value", () => fexpr());

class K {
  m(f = () => typeof f) {
    return f();
  }
  typed(f: () => string = () => typeof f) {
    return f();
  }
  static s(f = () => typeof f) {
    return f();
  }
  *gen(f = () => typeof f) {
    yield f();
  }
  v: string;
  constructor(f = () => typeof f) {
    this.v = f();
  }
}
probe("method", () => new K().m());
probe("method-typed", () => new K().typed());
probe("method-static", () => K.s());
probe("method-generator", () => new K().gen().next().value);
probe("constructor", () => new K().v);

const lit = {
  m(f = () => typeof f) {
    return f();
  },
};
probe("objlit-method", () => lit.m());

function outer(k: number) {
  function inner(f: () => any = () => typeof f + k) {
    return f();
  }
  const r = inner;
  return r() + "|" + inner();
}
probe("nested", () => outer(1));

async function asyncDecl(f = () => typeof f) {
  return f();
}
function asyncClosure(f = async () => typeof f) {
  return f();
}
asyncDecl().then((v) => console.log("async-decl", v));
asyncClosure().then((v) => console.log("async-closure", v));
