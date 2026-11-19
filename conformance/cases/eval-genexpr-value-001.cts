// The value of an eval call whose text is a single generator function
// expression (§19.2.1.1).

var g = eval("(function*(){ yield 1; yield 2; })");
var it = g();
console.log(it.next().value, it.next().value, it.next().done);

var a = 9;
var c = eval("(function*(){ yield a; })");
console.log(c().next().value);

var h = eval("(function*(){ yield 1; })");
var k = eval("x => x");
console.log(h().next().value, k(2));

var r = eval("(async function*(){ yield 3; })");
r().next().then((v) => console.log(v.value));
