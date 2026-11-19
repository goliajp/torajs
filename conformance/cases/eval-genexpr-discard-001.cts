// Eval texts holding generator function expressions on the paths that
// parse a text and then parse it again: a multi-statement value, a
// non-arrow and an arrow parameter default (§19.2.1.1, §19.2.1.3).

var q = 1;
var r = eval("var zz = [function*(){ yield 1; }]; q");
console.log(r, zz[0]().next().value);

function f(a = eval("[function*(){ yield 2; }]")) {
  return a[0]().next().value;
}
console.log(f());

var fa = (a = eval("[function*(){ yield 3; }]")) => a[0]().next().value;
console.log(fa());

var s = eval("[function*(){ yield 4; }]; q");
console.log(s);
