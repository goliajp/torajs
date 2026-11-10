// `(o.s as any)++` on a `string` field of an object literal a binding
// holds, after the binding was given another literal, and in a function
// that returns the field: the field holds the number the update stored
// (§13.4.2.1). A literal assigned after the update keeps its string,
// and an assignment through an assertion leaves the field a string.
let o = { s: "5" };
o = { s: "7" };
(o.s as any)++;
console.log(o.s, typeof o.s);
function g() {
  const o = { s: "5" };
  (o.s as any)++;
  return o.s;
}
console.log(typeof g(), g());
let o3 = { s: "1" };
(o3.s as any)++;
o3 = { s: "2" };
console.log(o3.s, typeof o3.s);
const tt = { s: "5" };
(tt.s as string) = "q";
console.log(tt.s);
