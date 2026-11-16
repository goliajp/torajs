// apply and bind reach the method without a call site that knows it:
// the method evaluates its own default
const tag = "t";
class C { m(f = () => tag) { return f(); } }
console.log(C.prototype.m.apply({}, []));
console.log(C.prototype.m.bind(null)());
