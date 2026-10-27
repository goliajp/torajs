// A method value handed on — to a parameter, through an array, off an
// override — still binds its own default when the call omits it.
class C { static s(x = 2) { return x + 1; } }
function call0(f: (x?: number) => number) { return f(); }
console.log(call0(C.s));
const arr = [new C()].map((c) => C.s);
console.log(arr[0](), arr[0](7));
class A { t(x = 1) { return x + 10; } }
class B extends A { t(x = 2) { return x + 20; } }
const ma = new A().t;
const mb = new B().t;
console.log(ma(), mb(), mb(5));
