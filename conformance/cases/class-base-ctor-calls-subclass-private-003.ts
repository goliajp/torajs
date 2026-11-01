// several subclasses: the base constructor's `this.f()` reaches each
// one's private method before super() has installed it, and the
// TypeError reaches the caller's catch through a plain function

class C {
  constructor() {
    this.f();
  }
}

class D extends C {
  f() { this.#m(); }
  #m() { return 42; }
}

class E extends C {
  f() { this.#n(); }
  #n() { return 7; }
}

function make(k: number): void {
  if (k === 0) new D();
  else new E();
  console.log("made", k);
}

for (const k of [0, 1]) {
  try {
    make(k);
    console.log("no throw");
  } catch (e) {
    console.log(k, e instanceof TypeError);
  }
}

class A {
  #m() { return 1; }
  static read(o: A) { return o.#m(); }
}

function readTwice(o: A): number {
  A.read(o);
  return 5;
}

try {
  readTwice(Object.create(A.prototype));
  console.log("no throw");
} catch (e) {
  console.log(e instanceof TypeError);
}
