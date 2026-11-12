// A one-unit string read off another (`s[i]`, `s.charAt(i)`) or a
// split part is a view in tr, and a String method's string parameter
// has to read it as the string it is: `"x-y".indexOf(s[1])` is 1
// (§22.1.3.9), not -1, while `s[1] === "-"` was true all along.
const s: string = process.argv.length > 99 ? "" : "a-b";
const ch = s[1];
const ch2 = s.charAt(1);
console.log(ch === "-", ch2 === "-");
console.log("x-y".indexOf(s[1]), "x-y".indexOf(s.charAt(1)), "x-y".indexOf(ch));
console.log("x-y".includes(ch), "x-y".includes(ch2), "x-y".includes(s[1]));
console.log("x-y".lastIndexOf(ch), "x-y".startsWith(ch, 1), "x-y".endsWith(ch, 2));
console.log("x-y-".indexOf(ch, 2), "x-y-".lastIndexOf(ch, 2), "x-y".includes(ch, 2));
console.log("x-y".split(ch).length, "x-y".replace(ch, "+"), "7".padStart(3, ch));
function f(t: string): number {
  return "x-y".indexOf(t[1]);
}
console.log(f(s));
for (let i = 0; i < s.length; i++) {
  console.log(i, "+-*".indexOf(s[i]), "+-*".includes(s.charAt(i)));
}
// a split part, and a view searched for inside a view
for (const part of "q,-,z".split(",")) {
  console.log(part, "x-y".indexOf(part), part.indexOf(ch), part.includes(s[1]));
}
// an out-of-range index reads undefined, whose ToString is "undefined"
console.log("is undefined".indexOf(s[9]), "x-y".includes(s[9]));
// a view of a UTF-16 string holding only Latin-1 units
const w: string = process.argv.length > 99 ? "" : "é-世";
console.log("x-y".indexOf(w[1]), "x-y".startsWith(w.charAt(1), 1), "x-y".indexOf(w[2]));
console.log("a-é".indexOf(w[1]), "a-é".lastIndexOf(w[0]));
