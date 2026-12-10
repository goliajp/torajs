// `Object.values` of an object whose fields hold single characters of a
// computed string, then grown with an owned string; no `split` anywhere.
const s: string = ["hel", "lo"].join("");
const a: string[] = [s, s + "!"];
const o = { a: s[0], b: s[1] };
let r = Object.values(o);
r.push("z" + s);
console.log(r.join("+"), r.length);
