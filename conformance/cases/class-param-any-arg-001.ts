// An `any` argument into a class-typed parameter of a plain function:
// the call reads the value's own members by name, whatever object it
// holds, and a missing method throws a TypeError.
class P {
  v = 3;
  get(): number {
    return this.v;
  }
  get twice(): number {
    return this.v * 2;
  }
}
class B {
  n = 1;
  peek(): number {
    return this.n + 100;
  }
}
class C extends B {
  m = 2;
}
class R {
  k = 5;
  name(): string {
    return "r" + this.k;
  }
}
class S {
  name(): string {
    return "s";
  }
}

function call(x: P): number {
  return x.get();
}
function getter(x: P): number {
  return x.twice;
}
function field(x: P): number {
  return x.v;
}
function peek(x: B): number {
  return x.peek();
}
function show(x: R): string {
  return x.name();
}

const own: any = { get: () => 9 };
console.log(call(own));
console.log(call(new P()));
const p: any = new P();
console.log(call(p));

const acc: any = { twice: 11 };
console.log(getter(acc));
console.log(getter(p));
console.log(getter(new P()));

const fv: any = { v: 21 };
console.log(field(fv));
console.log(field(p));

const c: any = new C();
console.log(peek(c));
console.log(peek(new C()));
const pk: any = { peek: () => 7, n: 50 };
console.log(peek(pk));

const r: any = new R();
const s: any = new S();
console.log(show(r), show(s), show(new R()));
const rs: any = { name: () => "own", k: 0 };
console.log(show(rs));

const missing: any = { v: 5 };
try {
  console.log(call(missing));
} catch (e) {
  console.log(e instanceof TypeError);
}
try {
  console.log(peek({ n: 3 } as any));
} catch (e) {
  console.log(e instanceof TypeError);
}
try {
  console.log(show(missing));
} catch (e) {
  console.log(e instanceof TypeError);
}
