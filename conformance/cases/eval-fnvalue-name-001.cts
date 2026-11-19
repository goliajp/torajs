// A function an eval call evaluates to keeps the name its own
// definition gives it: an eval call is not an anonymous function
// definition, so the binding it lands in names nothing (§8.4.5,
// §19.2.1). A binding inside the eval text still names its function.

var g = eval("(function(){})");
var a = eval("(() => 1)");
var af = eval("(async function(){})");
var C = eval("(class {})");
var gen = eval("(function*(){})");
var named = eval("(function* nm(){})");
console.log(JSON.stringify([g.name, a.name, af.name, C.name, gen.name, named.name]));

var o = { m: eval("(function(){})") };
var h;
h = eval("(function(){})");
console.log(JSON.stringify([o.m.name, h.name]));

eval("var inner = function(){}");
console.log(JSON.stringify(inner.name));
