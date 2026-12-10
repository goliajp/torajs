// `Array.of` with one character of the input, grown in a loop, stored
// into a `string[][]` container and then overwritten in place.
const s: string = process.argv[2] ?? ["hel", "lo"].join("");
let a = Array.of(s[1]);
for (let i = 0; i < 2000; i++) {
  a.push("own-" + i + s);
}
let total = 0;
for (let i = 0; i < a.length; i++) total += a[i].length;
const rows: string[][] = [];
rows.push(a);
a[0] = s + s;
console.log(a.length, total, rows[0][0], rows[0][1999], rows[0][0].length);
