// a typed non-literal default runs when the method is reached on the
// prototype, through call, or detached
class S {
  m(v: number[] = []) {
    return v.length;
  }
}
console.log(S.prototype.m());
console.log(S.prototype.m.call({}));
const f = S.prototype.m;
console.log(f(), new S().m([1, 2]));
