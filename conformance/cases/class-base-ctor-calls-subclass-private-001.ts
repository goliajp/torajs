// a base constructor calls a method only the subclass declares; the
// subclass's private getter, method and setter are installed after
// super() returns, so reading them there throws a TypeError

class C {
  constructor() {
    this.f();
  }
}

class G extends C {
  f() { this.#m; }
  get #m() { return 42; }
}

class M extends C {
  f() { this.#m(); }
  #m() { return 42; }
}

class S extends C {
  f() { this.#m = 1; }
  set #m(v: number) {}
}

for (const K of [G, M, S]) {
  try {
    new K();
    console.log("no throw");
  } catch (e) {
    console.log(e instanceof TypeError);
  }
}
console.log(G.prototype.hasOwnProperty("f"));
