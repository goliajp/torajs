// compile() re-initialises a regexp in place (annex b): its source,
// flags and capture count change, and a replace callback named by a
// top-level const must then see the groups the new pattern has
const s = process.argv[2] ?? "zbz";

// A: the capture count grows from one to none matched, inline walk
const reA = /(a)/;
reA.compile("b");
console.log("A", s.replace(reA, (m: string, p1: string) => m + p1));

// B: two groups become one
const reB = /(a)(b)/;
reB.compile("(x)");
console.log("B", "zxz".replace(reB, (m: string, p1: string, p2: string) => m.length + "|" + p1 + "|" + p2));

// C: a callback that keeps the capture
const reC = /(a)C?/;
reC.compile("b");
const outC: string[] = [];
console.log("C", s.replace(reC, (m: string, p1: string) => { outC.push(p1); return m; }));
console.log("C", outC.length, typeof outC[0], String(outC[0]));

// D: one group becomes two, with the offset and input trailing
const reD = /(a)D?/;
reD.compile("(b)(c)");
console.log("D", "xbcx".replace(reD, (m: string, p1: string, p2: string) => m + "|" + p1 + "|" + p2));
console.log("D", "xbcx".replace(reD, (m: string, p1: string, off: number, inp: string) => m + "|" + p1 + "|" + off + "|" + inp));

// E: replaceAll reads the flags compile left
const reE = /a/g;
reE.compile("a");
try {
  console.log("E", "aa".replaceAll(reE, (m: string) => "X"));
} catch (e) {
  console.log("E TypeError", e instanceof TypeError);
}
const reE2 = /a/;
reE2.compile("a", "g");
console.log("E", "aa".replaceAll(reE2, (m: string) => "X"));

// F: the method reached through a key built at run time
const reF = /(a)F?/;
const kF = ["comp", "ile"].join("");
(reF as any)[kF]("b");
console.log("F", s.replace(reF, (m: string, p1: string) => m + p1));

// H: compiled through a parameter
const reH = /(a)H?/;
function recompile(r: RegExp) { r.compile("b"); }
recompile(reH);
console.log("H", s.match(reH) !== null, reH.source, s.replace(reH, (m: string, p1: string) => m + p1));

// I: read where nothing recompiles it
const reI = /(a)I?/;
const aliasI = reI;
console.log("I", String(aliasI), "zaz".replace(reI, (m: string, p1: string) => m + p1));

// J: compiled by a literal eval
const reJ = /(a)J?/;
eval("reJ.compile('b')");
console.log("J", s.replace(reJ, (m: string, p1: string) => m + p1));
