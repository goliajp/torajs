// `Array.from` with a named mapping function returning one character of
// each element, then grown with an owned string; no `split` anywhere.
function f(x: string) {
  return x[0];
}
const s: string = ["hel", "lo"].join("");
const a: string[] = [s, s + "!"];
let r = Array.from(a, f);
r.push("z" + s);
console.log(r.join("+"), r.length);
