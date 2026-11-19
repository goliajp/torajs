// Eval texts that do not parse, holding generator function expressions
// before the error: each call throws a SyntaxError (§19.2.1.1 step 2).

var x;
try {
  x = eval("[function*(){ yield 1 }] +");
} catch (e) {
  console.log(e.name);
}
try {
  eval("[function*(){ yield 1 }] +");
} catch (e) {
  console.log(e.name);
}
