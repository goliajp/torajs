// The value of an eval call whose text is a single generator function
// expression, in strict code (§19.2.1.1).

var g = eval("(function*(){ yield 1; })");
console.log(g().next().value);
var h = eval("(function*(){ yield 6; })");
console.log(h().next().value);
