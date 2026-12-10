// `Array.from` with a mapping function that uses its index argument to
// read a character of another string; no `split` anywhere.
const s: string = ["hel", "lo"].join("");
const a: string[] = [s, s + "!"];
let r = Array.from(a, (c, i) => s[i]);
r.push("z" + s);
console.log(r.join("+"), r.length);
