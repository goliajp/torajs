// `flatMap` to a one-element array of the first character of each
// element, then grown with an owned string; no `split` anywhere.
const s: string = ["hel", "lo"].join("");
const a: string[] = [s, s + "!"];
let r = a.flatMap((x) => [x[0]]);
r.push("z" + s);
console.log(r.join("+"), r.length);
