// A call through a class type reaches the body of the class the instance
// was made from: a void method, an override below that class, an instance
// that crossed two class types, a throwing body, and bodies whose
// signatures differ from the static class's.
class P {
  x = 1;
  show(): void {
    console.log("P.show", this.x);
  }
  local(): number {
    return 0;
  }
}
class N {
  x = 1;
  show(): void {
    console.log("N.show", this.x);
  }
}
const items: N[] = [new N(), new P()];
for (const it of items) it.show();

class Q extends P {
  show(): void {
    console.log("Q.show", this.x);
  }
}
const p: P = new Q();
const n: N = p;
n.show();

class Thrower {
  x = 1;
  show(): void {
    throw new Error("from Thrower");
  }
}
try {
  const t: N = new Thrower();
  t.show();
  console.log("not reached");
} catch (e) {
  console.log("caught", (e as Error).message);
}

class A {
  x = 1;
  pick(k: number): number | string {
    return k > 0 ? "pos" : k;
  }
}
class B {
  x = 1;
  pick(k: number): number | string {
    return k * 2;
  }
}
class W {
  x = 1;
  pick(k: any): any {
    return "w" + k;
  }
}
const a: B = new A();
const w: B = new W();
const b: B = new B();
console.log(a.pick(3), a.pick(-1), w.pick(2), b.pick(4));
