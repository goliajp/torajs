// §10.2.11: a closure in a parameter default reads a later parameter
// in the same parameter environment, whatever that parameter's type.
// Called before the parameter is bound it throws a ReferenceError (an
// async one rejects); called after, it reads the parameter's value and
// sees later writes to it. Class methods, object literal methods and a
// nested declaration used as a value follow the same rule. An outer
// binding of the same name is never what such a closure reads.

var b = 100;
var c = 200;
var s = "outer";
var q = { x: 300 };

function probe(label: string, run: () => any) {
  try {
    console.log(label, run());
  } catch (e) {
    console.log(label, e instanceof ReferenceError);
  }
}

function d(f: () => number = () => b, a: number = f(), b: number = 1) {
  return a;
}
probe("typed-middle", () => d());
probe("typed-middle-passed", () => d(undefined, undefined, 5));
probe("typed-own-closure", () => d(() => 2));

function after(f = () => b, b: number = 3) {
  b = 4;
  return f();
}
probe("typed-after-write", () => after());

function writes(f = (v: number) => { b = v; }, b: number = 1) {
  f(9);
  return b;
}
probe("typed-closure-write", () => writes());

function obj(f = () => q.x, q: { x: number } = { x: 1 }) {
  return f();
}
probe("typed-object", () => obj());

const str = (f = () => s, s: string = "x") => f();
probe("arrow-string", () => str());
probe("arrow-string-passed", () => str(undefined, "y"));

const arrow = (f: () => number = () => b, b: number = 8) => f();
probe("arrow-typed", () => arrow());
const arrowMid = (f: () => number = () => b, a: number = f(), b: number = 8) => a;
probe("arrow-typed-middle", () => arrowMid());

class K {
  v: number;
  constructor(f = () => c, c = 5) {
    this.v = f();
  }
  m(f = () => c, c = 11) {
    return f();
  }
  typed(f = () => c, c: number = 11) {
    return f();
  }
  mid(f = () => c, a = f(), c = 11) {
    return a;
  }
  *gen(f = () => c, c = 21) {
    yield f();
  }
  static s(f = () => c, c = 13) {
    return f();
  }
}
probe("method", () => new K().m());
probe("method-passed", () => new K().m(undefined, 3));
probe("method-typed", () => new K().typed());
probe("method-middle", () => new K().mid());
probe("method-generator", () => new K().gen().next().value);
probe("method-static", () => K.s());
probe("constructor", () => new K().v);

const lit = {
  m(f = () => b, b = 12) {
    return f();
  },
  mid(f = () => b, a = f(), b = 12) {
    return a;
  },
};
probe("objlit-method", () => lit.m());
probe("objlit-method-middle", () => lit.mid());

function outer(k: number) {
  function inner(f: () => number = () => b + k, b: number = 5) {
    return f();
  }
  const r = inner;
  return r() + inner(undefined, 1);
}
probe("nested-value", () => outer(1));

function outerMid(k: number) {
  function inner(f: () => number = () => b + k, a: number = f(), b: number = 5) {
    return a;
  }
  const r = inner;
  return r();
}
probe("nested-middle", () => outerMid(1));

function rest(f = () => r.length, ...r: number[]) {
  return f();
}
probe("rest", () => rest(undefined, 1, 2, 3));

function optional(f = () => b, b?: number) {
  return f();
}
probe("optional", () => optional(undefined, 4));
probe("optional-missing", () => optional() === undefined);

function arr(f = () => b[0], b: number[] = [7]) {
  return f();
}
probe("typed-array", () => arr());

function fnParam(f = () => g(), g: () => number = () => 6) {
  return f();
}
probe("typed-fn", () => fnParam());

const later = (a = (async () => b)(), b: number = 9) => a;
later().then(
  (v: any) => console.log("async-resolved", v),
  (e: any) => console.log("async-rejected", e instanceof ReferenceError),
);
