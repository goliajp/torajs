// The only split in the program is the source of a `for…of` loop; every
// part is pushed into a `string[]` that then grows with an owned string.
const s: string = ["hel", "lo"].join("");
const a: string[] = [s, s + "!"];
const out: string[] = [];
for (const x of s.split("l")) {
  out.push(x);
}
out.push("z" + s);
console.log(out.join("+"), out.length);
