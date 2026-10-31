// An own property written through the any lane shadows the class's
// method of the same name (§10.1.8.1 [[Get]] answers the own one).
function call(f: () => unknown): void {
  try {
    console.log(f());
  } catch (e) {
    console.log((e as Error).constructor.name);
  }
}

class R {
  x = 1;
  sum() {
    return this.x + 1;
  }
  viaThis() {
    return this.sum();
  }
}
const r = new R();
const other = new R();
(r as any).sum = 5;
call(() => r.sum());
call(() => r.viaThis());
call(() => other.sum());

class S {
  x = 2;
  label() {
    return "proto";
  }
}
const s = new S();
(s as any).label = "own";
call(() => s.label());

class F {
  v = 3;
  get() {
    return this.v;
  }
}
const f = new F();
(f as any).get = () => 42;
call(() => f.get());

class A {
  x = 1;
  sum() {
    return this.x + 1;
  }
}
const a = new A();
Object.assign(a as any, { sum: 7 });
call(() => a.sum());

// a class whose methods nothing shadows
class Plain {
  n = 4;
  twice() {
    return this.n * 2;
  }
}
call(() => new Plain().twice());
