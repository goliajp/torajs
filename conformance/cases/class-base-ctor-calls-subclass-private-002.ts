// one subclass: the base constructor's `this.f()` reaches a private
// method that super() has not installed yet

class C {
  constructor() {
    this.f();
  }
}

class D extends C {
  f() { this.#m(); }
  #m() { return 42; }
}

console.log(D.prototype.hasOwnProperty("f"));
try {
  new D();
  console.log("no throw");
} catch (e) {
  console.log(e instanceof TypeError);
}
