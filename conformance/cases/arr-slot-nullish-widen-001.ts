// an array binding without an annotation keeps every value a later
// array literal stores into it: `null` / `undefined` elements beside
// the declared kind, holes, and elements of another kind
var x = new Array(0, 1, 2, 3);
console.log(x.toString(), x.join());
x = Array(undefined, 1, null, 3);
console.log(x.toString(), x.join(), x[0] === undefined, x[2] === null, x.length);
x = [];
x[0] = 0;
x[3] = 3;
console.log(x.toString(), x.length);

let f = [1.5, 2];
f = [null, 2.5];
console.log(f.toString(), f[0] === null, f[1] + 1);

let u = [0, 1];
u = [undefined, 1];
console.log(u.toString(), u[0] === undefined, u[1] + 1);

let h = [0, 1];
h = [1, , 3];
console.log(h.toString(), h.length, 1 in h);

var s = ["a", "b"];
s = ["x", undefined, null];
console.log(s.toString(), s.length, s[1] === undefined, s[2] === null, s[0].length);

let b = [true];
b = [null, false, undefined];
console.log(b.toString(), b.length, b[1] === false);

var o = [{ a: 1 }];
o = [{ a: 2 }, null, undefined];
console.log(o.length, o[0].a, o[1] === null, o[2] === undefined);

let m = [1, 2];
m = [1, "two", null, undefined, true];
console.log(m.toString(), m.length, typeof m[1]);

function local() {
  var y = new Array(0, 1, 2, 3);
  y = Array(undefined, 1, null, 3);
  let z = ["p"];
  z = [null, "q"];
  return y.toString() + "|" + z.join("-");
}
console.log(local());
