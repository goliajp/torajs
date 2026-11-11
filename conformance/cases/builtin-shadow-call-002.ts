// A function declaration named like a builtin is the binding every
// call and `new` in the module reaches (§9.1.1.1 HasBinding answers
// before the global object), and keeps the name it was written with
// (§10.2.9 SetFunctionName).

function parseInt(v: any): any {
  return "pi:" + v;
}
function isNaN(v: any): any {
  return "nan:" + v;
}
function encodeURIComponent(v: any): any {
  return "enc:" + v;
}
function Date(this: any, v: any) {
  this.v = "d:" + v;
}
function Error(this: any, m: any) {
  this.m = "e:" + m;
}

console.log(parseInt("12"), isNaN(1), encodeURIComponent("a b"));
console.log(parseInt.name, typeof parseInt, isNaN.name);
const d: any = new (Date as any)(5);
const e: any = new (Error as any)("boom");
console.log(d.v, e.m, d instanceof (Date as any), e instanceof (Error as any));
console.log(Date.name, Error.name);
