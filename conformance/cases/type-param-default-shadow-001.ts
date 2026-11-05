// a class or type declared in a body shadows an outer generic one of
// its name: references inside read the inner declaration, references
// outside still take the outer one's default
class Box<T = number> {
  v!: T;
}
function f(): string {
  class Box {
    s = "in";
  }
  const b = new Box();
  return b.s;
}
console.log(f());
const o: Box = new Box();
o.v = 3;
console.log(o.v + 1);

type Pair<T = number> = { k: T };
function g(): string {
  type Pair = { k: string };
  const p: Pair = { k: "g" };
  return p.k + "!";
}
const q: Pair = { k: 4 };
console.log(g(), q.k + 1);

// the same name declared generic in two bodies, each with its default
function a(): number {
  class P<T = number> {
    v!: T;
  }
  const x = new P();
  x.v = 1;
  return x.v + 1;
}
function b(): number {
  class P<T = string> {
    v!: T;
  }
  const y = new P();
  y.v = "abc";
  return y.v.length;
}
console.log(a(), b());
