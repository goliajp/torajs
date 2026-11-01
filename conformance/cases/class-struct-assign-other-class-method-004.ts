// A call through a class type finds the member on the instance's own
// class when that class holds it in no method body: a field holding a
// function, or a method every object inherits from Object.prototype.
// The method has one declaring class, or is overridden below it, or is
// also declared by a class outside the hierarchy.
class N {
  x = 1;
  sum(k: number): number {
    return this.x + k + 100;
  }
}
class P {
  x = 2;
  sum = (k: number): number => this.x + k + 5;
}
const n: N = new P();
console.log(n.sum(1), new N().sum(1));

class H {
  x = 1;
  hasOwnProperty(k: string): boolean {
    return k === "never";
  }
}
class G {
  x = 1;
}
const hs: H[] = [new H(), new G()];
for (const h of hs) console.log(h.hasOwnProperty("x"));

class C {
  x = 1;
  m(): number {
    return 1;
  }
  toString(): string {
    return "C";
  }
}
class C2 extends C {
  m(): number {
    return 2;
  }
  toString(): string {
    return "C2";
  }
}
class F {
  x = 3;
  m = (): number => this.x * 10;
}
const cs: C[] = [new C(), new C2(), new F()];
for (const c of cs) console.log(c.m(), c.toString());

class S {
  x = 1;
  k(): number {
    return 1;
  }
}
class S2 extends S {
  k(): number {
    return 2;
  }
}
class O {
  x = 1;
  k(): number {
    return 9;
  }
}
class Fk {
  x = 4;
  k = (): number => this.x + 40;
}
const ss: S[] = [new S(), new S2(), new Fk()];
let total = 0;
for (const s of ss) total += s.k();
console.log(total, new O().k());
