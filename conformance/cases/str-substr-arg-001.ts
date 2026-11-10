// A substring view (an index, charAt, a split part, a for-of char, a
// view's slice) passed as the needle of a String search method.
const s = "x-y";
const h = "x-yab-cab";
console.log("idx", h.indexOf(s[1]), h.lastIndexOf(s[1]), h.includes(s[1]), h.startsWith(s[0]), h.endsWith(s[1]));
console.log("charAt", h.indexOf(s.charAt(1)), h.indexOf(s.charAt(1), 2), h.lastIndexOf(s.charAt(1), 4), h.includes(s.charAt(2), 3));
for (const ch of s) {
  console.log("forof", ch, h.indexOf(ch), h.lastIndexOf(ch), h.includes(ch), h.startsWith(ch), h.endsWith(ch), h.search(ch));
}
let total = 0;
for (const p of "ab,cd,e".split(",")) {
  if ("abcde".includes(p)) total += 100;
  if ("abcde".startsWith(p)) total += 10;
  if ("abcde".endsWith(p)) total += 1;
  total += "abcde".indexOf(p);
}
console.log("part", total);
const ps = "k,ab-ca-b,z".split(",");
console.log("elem", h.indexOf(ps[1].slice(2, 3)), h.includes(ps[0]), "zk".endsWith(ps[0]), h.indexOf(ps[1].substring(0, 1)));
// the receiver is a view too, with and without a position argument
const v = ps[1];
console.log("recv", v.indexOf("-", 3), v.indexOf(s[1], 3), v.lastIndexOf("a"), v.lastIndexOf(s[1], 4), v.includes(s[1], 6), v.startsWith("ca", 3), v.endsWith("ca", 5), v.search(s[1]));
let uniq = 0;
for (const ch of h) {
  if (h.indexOf(ch) === h.lastIndexOf(ch)) uniq++;
}
console.log("uniq", uniq);
