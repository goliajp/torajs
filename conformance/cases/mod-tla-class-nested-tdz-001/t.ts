// t awaits, so its statements wait in a run function while K is
// defined ahead of them; a class declared in a function, a block or a
// class expression reads K from its methods, its constructor and its
// heritage, and each such read before the declaration raises the
// ReferenceError (§8.1.1.1 step 4, §15.7.14 step 8 evaluates the
// heritage). bun reads K early without raising
const seen: string[] = [];
function f(): number {
  class X {
    m(): number {
      return new K().v;
    }
  }
  return new X().m();
}
function g(): string {
  const Z = class {
    n(): string {
      return K.name;
    }
  };
  return new Z().n();
}
function h(): number {
  class C {
    k: number;
    constructor() {
      this.k = new K().v;
    }
  }
  return new C().k;
}
try {
  seen.push("method " + f());
} catch (e) {
  seen.push("method " + (e instanceof ReferenceError));
}
try {
  seen.push("expression " + g());
} catch (e) {
  seen.push("expression " + (e instanceof ReferenceError));
}
try {
  seen.push("constructor " + h());
} catch (e) {
  seen.push("constructor " + (e instanceof ReferenceError));
}
try {
  {
    class Y extends K {}
    seen.push("heritage " + typeof Y);
  }
} catch (e) {
  seen.push("heritage " + (e instanceof ReferenceError));
}
try {
  class V {
    m(): string {
      return K.name;
    }
  }
  seen.push("block method " + new V().m());
} catch (e) {
  seen.push("block method " + (e instanceof ReferenceError));
}
class K {
  v: number = 1;
}
await 0;
seen.push("after " + f() + " " + g() + " " + h());
{
  class Y extends K {}
  seen.push("after heritage " + new Y().v);
}
export function report(): string {
  return seen.join(", ");
}
