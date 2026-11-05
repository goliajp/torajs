// a logical assignment to an identifier names the anonymous function,
// arrow, class or generator on its right, like plain `=` does
var a: any = 1;
a &&= function () {};
console.log(a.name);
var b: any = 0;
b ||= () => 1;
console.log(b.name);
var c: any = null;
c ??= class {};
console.log(c.name);
var d: any = undefined;
d ??= function* () {};
console.log(d.name);
var e: any = 1;
e && (e = () => 2);
console.log(e.name);

function inner() {
  let f: any = false;
  f ||= function () {};
  let g: any = 1;
  g &&= class {};
  console.log(f.name, g.name);
}
inner();

// the guard skips the assignment, so the old value keeps its own name
function keep() {}
var h: any = keep;
h ||= function () {};
console.log(h.name);

// a named definition keeps its own name
var k: any = 0;
k ||= function own() {};
console.log(k.name);
var o: any = { p: 0 };
o.p ||= function () {};
console.log(JSON.stringify(o.p.name));
