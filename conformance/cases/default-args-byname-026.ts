// a typed default reading an outer name reads it where the method was
// written, not at a call site with a local of the same name
const tag = "top";
class C { m(a: string = tag) { return a; } }
function h() { const tag = "inner"; return new C().m(); }
console.log(h());
