// Duplicate function declarations in a Script whose parameter names a
// class, called with `any` arguments. The last declaration of a name is
// the one instantiated (§16.1.7 GlobalDeclarationInstantiation, §10.2.11
// FunctionDeclarationInstantiation), from the first statement on: its
// parameter's class decides which instances take the typed body, and the
// first declaration's body never runs.
class P {
  v = 1;
  get(): number {
    return this.v;
  }
}
class R {
  v = 2;
  get(): number {
    return this.v * 10;
  }
}

const early: any = new R();
console.log(h(early));

function h(x: P): number {
  return x.get() + 1000;
}

const p: any = new P();
const r: any = new R();
const own: any = { get: () => 7 };
console.log(h(p), h(r), h(own));

function h(x: R): number {
  return x.get();
}

function outer(o: any): number {
  function k(x: P): number {
    return x.get() + 1000;
  }
  function k(x: R): number {
    return x.get() + 500;
  }
  return k(o);
}
console.log(outer(p), outer(r), outer(own));

const half: any = { v: 3 };
try {
  console.log(h(half));
} catch (e) {
  console.log(e instanceof TypeError);
}
