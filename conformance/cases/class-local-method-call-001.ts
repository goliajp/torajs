// a method with a typed parameter calls a method on a class-typed local;
// the method body compiles whether or not it is called
class R {
  m(): number {
    return 1;
  }
  k(s: string): number {
    const r = new R();
    return r.m() + s.length;
  }
  j(s: string): number {
    const r = new R();
    return r.m();
  }
}
console.log(new R().m());
console.log(new R().k("ab"));
