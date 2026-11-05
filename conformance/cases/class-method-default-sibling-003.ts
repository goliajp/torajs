class Base {
  t(x = 6): number {
    return x;
  }
}
class Derived extends Base {
  t(x = 13): number {
    return x + 100;
  }
}
class Other {
  t(x = 21): number {
    return x + 1000;
  }
}
function viaB(b: Base): number {
  return b.t();
}
console.log(viaB(new Base()), viaB(new Derived()), viaB(new Other()));
const b: Base = new Derived();
console.log(b.t(), b.t(1));
class R {
  m(b: number, c?: number): string {
    return "R" + arguments.length + ":" + b + ":" + c;
  }
}
class T {
  m(b: number, c = 4): string {
    return "T" + arguments.length + ":" + b + ":" + c;
  }
}
function viaR(r: R): string {
  return r.m(1);
}
console.log(viaR(new R()), viaR(new T()));
