// An array built by `Array.from` with an arrow that reads one character
// of each element, then grown with an owned string; the program spells
// no `split`, so its elements never reach a split-view array.
const s: string = ["hel", "lo"].join("");
const a: string[] = [s, s + "!"];
let r = Array.from(a, (x) => x[0]);
r.push("z" + s);
console.log(r.join("+"), r.length);
