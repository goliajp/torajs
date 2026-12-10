// `Array.of` with one character of the input, grown with an owned
// string and read back.
const s: string = process.argv[2] ?? ["hel", "lo"].join("");
let a = Array.of(s[0]);
a.push("z" + s);
console.log(a.join(","));
console.log(a[0], a[1], a[1].length);
