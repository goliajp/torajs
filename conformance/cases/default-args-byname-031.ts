// a default reading arguments reads the callee's own arguments object
class C {
  m(a = arguments.length) {
    return a;
  }
}
console.log(C.prototype.m.call({}), new C().m(), (new C() as any).m(undefined));
