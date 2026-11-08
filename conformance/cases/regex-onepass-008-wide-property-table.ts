// A property class of hundreds of ranges over a UTF-16 subject: letters
// from many 256-unit pages, units on both sides of a page edge, lone
// surrogates, pairs past the BMP, and code points past the property's
// last letter. Every probe prints the literal's answer and the
// `new RegExp` answer.

function probe(a: RegExp, s: string): boolean {
  const m = a.exec(s);
  if (m === null) {
    console.log("null", a.lastIndex);
    return false;
  }
  console.log(m.join("|"), m.index, m[0].length, a.lastIndex);
  return true;
}

function pair(a: RegExp, b: RegExp, s: string): void {
  probe(a, s);
  probe(b, s);
}

function walk(a: RegExp, s: string): void {
  while (probe(a, s)) {}
}

const mixed = "  Grüße日本語42 слово ٣٤ Ωμέγα 한국어 ሰላም ꙮ 𝐀𝐁 😀 \u{E0041}\u{10FFFD} ab";
pair(/\p{L}+/u, new RegExp("\\p{L}+", "u"), mixed);
walk(/\p{L}+/gu, mixed);
walk(new RegExp("\\p{L}+", "gu"), mixed);
walk(/\P{L}+/gu, mixed);
walk(/[^\p{L}]+/gu, mixed);
// the units around the edges of a page: U+00FF / U+0100, U+02FF / U+0300
pair(/\p{L}+/u, new RegExp("\\p{L}+", "u"), "ÿĀˁ˂x");
pair(/\p{L}+/u, new RegExp("\\p{L}+", "u"), "˿̀Ͱ");
// a lone high and a lone low surrogate are not letters
pair(/\p{L}+/u, new RegExp("\\p{L}+", "u"), "\ud835 \udc00 a\ud835");
pair(/\P{L}+/u, new RegExp("\\P{L}+", "u"), "a𝐀\udc00b");
// past the property's last letter (U+33479) and at the top of the code space
pair(/\p{L}+/u, new RegExp("\\p{L}+", "u"), "\u{33479}\u{3347a}\u{e0041}\u{10ffff}");
pair(/\P{L}+/u, new RegExp("\\P{L}+", "u"), "\u{33479}\u{3347a}\u{e0041}\u{10ffff}z");
pair(/(\p{Lu})(\p{Ll}+)/u, new RegExp("(\\p{Lu})(\\p{Ll}+)", "u"), "x ΩΜέγα Ꙭꙭꙭ");
pair(/\p{Script=Greek}+/u, new RegExp("\\p{Script=Greek}+", "u"), "abc Ωμέγα ἀρχή x");
console.log("日本 語 слово".replace(/\p{L}+/gu, (m) => "<" + m.length + ">"));
console.log(/^\p{L}+$/u.test("한국어"), /^\p{L}+$/u.test("한국 어"));
// a class of many ranges without `u`, over 16-bit units
walk(/[aceĀ̀-́一가＀-０]+/g, "xaĀc一-％̂e가");
