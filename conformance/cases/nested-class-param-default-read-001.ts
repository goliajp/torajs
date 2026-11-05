// a parameter default is evaluated in the function's own parameter
// scope, which sees the scope the function is written in (ECMA-262
// §10.2.11), so a default reads a class, let or const declared around
// the function. The class cases are written so the class name is
// renamed when it moves out of its function: two functions declare a
// class of one name, or the class carries a static field
function arrowA() {
  class K {}
  const f = (a: any = K) => typeof a;
  return f();
}
function arrowB() {
  class K {}
  const f = (a: any = K) => typeof a;
  return f();
}
console.log(arrowA(), arrowB());

function plain() {
  class K {
    static v = 7;
  }
  function g(a: any = K.v) {
    return a;
  }
  return g();
}
console.log(plain());

function method() {
  class K {
    static v = 8;
  }
  const o = {
    m(a: any = K.v) {
      return a;
    },
  };
  class M {
    n(a: any = K.v + 1) {
      return a;
    }
    static s(a: any = K.v + 2) {
      return a;
    }
  }
  return [o.m(), new M().n(), M.s()].join(",");
}
console.log(method());

function ctor() {
  class K {
    static v = 3;
  }
  class C {
    x: any;
    constructor(a: any = K.v) {
      this.x = a;
    }
  }
  return new C().x;
}
console.log(ctor());

function deeper() {
  class K {
    static v = 5;
  }
  const f = (a: any = K.v) => (b: any = K.v * 2) => (c: any = () => K.v) => a + b + c();
  return f()()();
}
console.log(deeper());

function passed() {
  class K {
    static v = 6;
  }
  const f = (a: any = K.v) => a;
  return [f(), f(undefined), f(1)].join(",");
}
console.log(passed());

function bindings() {
  let l = 1;
  const c = 2;
  const f = (a: any = l, b: any = c) => a + b;
  function g(a: any = l * 10, b: any = c * 10) {
    return a + b;
  }
  l = 4;
  return [f(), g()].join(",");
}
console.log(bindings());

// a parameter named like the class binds that name for its function's
// defaults and body
function shadow() {
  class K {
    static v = 9;
  }
  const f = (K: any, a: any = K) => [K, a].join(",");
  return f("p");
}
console.log(shadow());
function shadowA() {
  class S {}
  const f = (S: any) => typeof S;
  return f("p") + typeof S;
}
function shadowB() {
  class S {}
  function g(S: any, b: any = S) {
    return typeof S + typeof b;
  }
  return g(1) + typeof S;
}
console.log(shadowA(), shadowB());

// the instance field initializers spliced into a constructor run in the
// class scope, where a constructor parameter named like the class does
// not reach. The object rest binding named like the class keeps that
// parameter's spelling (a rest target is never given a fresh name), so
// the parameter is still spelled like the class when the class moves
function restK() {
  const { ...K } = { p: 1 };
  return Object.keys(K).join();
}
function fieldInit() {
  class K {
    static v = 1;
  }
  class C {
    x = K.v;
    y: any;
    z = typeof K;
    constructor(K: any, b: any = K) {
      this.y = [K, b].join("/");
    }
  }
  const c = new C(2);
  return [c.x, c.y, c.z].join(",");
}
function fieldInitDerived() {
  class K {
    static v = 3;
  }
  class B {
    b = K.v;
  }
  class D extends B {
    d = K.v + 1;
    e: any;
    constructor(K: any) {
      super();
      this.e = K;
    }
  }
  const d = new D("q");
  return [d.b, d.d, d.e].join(",");
}
console.log(restK(), fieldInit(), fieldInitDerived());
