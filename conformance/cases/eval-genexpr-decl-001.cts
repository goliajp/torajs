// An eval statement that declares a binding holding a generator
// function, used after the eval (§19.2.1.3).

eval("var a = [function*(){ yield 1; }];");
console.log(a[0]().next().value);
eval("var g = function*(){ yield 7; };");
console.log(g().next().value);
eval("var gg = function*(){ yield 8 }");
console.log(gg().next().value);
