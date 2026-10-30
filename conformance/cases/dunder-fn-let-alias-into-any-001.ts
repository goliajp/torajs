// a function the source itself names with a leading `__` relays to its
// fn object when a `let` alias of it escapes into an untyped parameter
function __zz(a) {
  return a + 1;
}
function __yy(a: number): number {
  return a * 2;
}
let f = __zz;
let g = __yy;
const show = function (fn: any) {
  console.log(typeof fn, fn(3));
};
show(f);
show(g);
show(__zz);
