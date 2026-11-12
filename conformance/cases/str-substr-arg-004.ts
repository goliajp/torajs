// A string built from a substring view of a UTF-16 string that holds
// only Latin-1 units is searched like any other string of those units.
const src = "é—ab";
const a = src[2];
const p = "7".padStart(3, a);
console.log(p, "aa7".indexOf(p), "xaa7".includes(p), "aa7x".startsWith(p));
const q = "7".padEnd(3, src.charAt(2));
console.log(q, "7aa".indexOf(q), "77aa".endsWith(q), "x7aax".split(q).length);
const r = "xbx".replace("b", a);
console.log(r, "xax".indexOf(r), "xax".lastIndexOf(r), r === "xax");
const ra = "xbxb".replaceAll("b", a);
console.log(ra, "-xaxa-".indexOf(ra), "-xaxa-".replace(ra, "!"));
const tail = src.slice(2);
const t = tail[1].padStart(3, "z");
console.log(t, "zzb".indexOf(t), "zzb".includes(t));
const parts = src.split("—");
const s = "q".padEnd(3, parts[1]);
console.log(s, "qab".indexOf(s), "qab".split(s).length);
for (const ch of src) {
  const w = ch.padStart(2, "_");
  console.log(w, "__é_a".indexOf(w));
}
const fn: any = (m: string) => "<" + m + ">";
const str: any = "+";
console.log("xay".replace(a, fn), "xaya".replaceAll(a, fn));
console.log("xay".replace(a, str), "xaya".replaceAll(a, str), "x—y".replace(src[1], str));
const cb = "xaya".replace(a, (m: string) => m.toUpperCase());
console.log(cb, "xAya".indexOf(cb));
