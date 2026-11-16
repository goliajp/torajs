// a body class that shares its name with the outer binding a default
// reads stays out of the parameter scope
var x = "o";
class C {
  m(f = () => x) {
    class x {}
    return f() + ":" + typeof x;
  }
}
console.log(C.prototype.m());
console.log(C.prototype.m.call({}), new C().m());
