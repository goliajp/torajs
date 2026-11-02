// a binding annotated with a base class takes a subclass instance on reassignment
class N {
  x = 1;
  f() { return "N" + this.x; }
}
class S extends N {
  y = 2;
  f() { return "S" + this.x + this.y; }
}
class T extends S {
  z = 3;
  constructor() {
    super();
    this.x = 7;
  }
  f() { return "T" + this.x + this.y + this.z; }
}

let j: N = new N();
console.log(j.f(), j.x);
j = new S();
console.log(j.f(), j.x);
j = new T();
console.log(j.f(), j.x);

function g(k: N): string {
  const before = k.f();
  k = new S();
  return before + " " + k.f() + " " + k.x;
}
console.log(g(new N()));
console.log(g(new T()));

function loop(n: number): string {
  let m: N = new N();
  let out = "";
  for (let i = 0; i < n; i++) {
    m = i % 3 === 0 ? new N() : i % 3 === 1 ? new S() : new T();
    out += m.f() + ",";
  }
  return out;
}
console.log(loop(7));

var gv: S = new S();
gv = new T();
console.log(gv.f(), gv.y, gv instanceof T);
