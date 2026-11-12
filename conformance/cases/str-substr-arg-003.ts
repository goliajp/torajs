// A view into a UTF-16 string reads in its parent's encoding even
// when the window itself holds only Latin-1 code units; searching a
// Latin-1 string for it must still find it.
const w = "é—ü—a";
const wa = w[4];
const wd = w[1];
const wp = "é—a,b".split("—")[1];
console.log("narrow", "xa".indexOf(wa), "xa".lastIndexOf(wa), "xa".includes(wa), "ax".startsWith(wa), "xa".endsWith(wa), "xé".indexOf(w[0]));
console.log("narrow2", "bab".split(wa).length, "b,a".split(wp[1]), "aa".replace(wa, "z"), "aa".replaceAll(wa, "z"), "aa".replace(wa, (m: string) => m + "!"), "a,b".indexOf(wp));
let c = 0;
for (const x of "bab".split(wa)) c += x.length;
console.log("narrow3", c, "bab".split(wa, 1), "7".padStart(3, wa) === "aa7");
// a unit past 0xFF stays a miss in a Latin-1 string, a hit in a UTF-16 one
console.log("wide", "xa".indexOf(wd), "xa".includes(wd), w.indexOf(wd), w.lastIndexOf(wd), w.split(wd).length, w.replace(wd, "+"), w.replaceAll(wd, "+"), "a".padEnd(4, wd));
