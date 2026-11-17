// a program that never spells the re-initialising method can still
// reach it through a key built at run time. a replace callback named
// by a top-level const must then see the groups the new pattern has;
// a const nothing reaches keeps its literal
const s = process.argv[2] ?? "zbz";
const key = ["comp", "ile"].join("");

const reF = /(a)F?/;
(reF as any)[key]("b");
console.log("F", s.replace(reF, (m: string, p1: string) => m + p1));

const reI = /(a)I?/;
const aliasI = reI;
console.log("I", String(aliasI), "zaz".replace(reI, (m: string, p1: string) => m + p1));

const reL = /(a)(z)?/g;
console.log("L", reL.lastIndex, reL.source, reL.test("a"), "zaza".replace(reL, (m: string, p1: string, p2: string) => p1 + String(p2)));
