// A program with a computed-key object literal sends every `any`
// pattern of the String methods through step 2's GetMethod. A plain
// RegExp answers %RegExp.prototype%'s own @@replace / @@match /
// @@search / @@split there, which run as for a typed RegExp: the
// pattern is matched, never searched for as its source text.
const k = "x";
const o = { [k]: 1 };
console.log(o.x);
const re: any = /b/;
const reg: any = /b/g;
console.log("replace", "abc".replace(re, "Y"));
console.log("replaceAll", "abcb".replaceAll(reg, "Y"));
const m = "abc".match(re);
console.log("match", m === null ? "null" : m[0], m === null ? -1 : m.length);
console.log("search", "abc".search(re));
console.log("split", "abcbd".split(re).join("|"));
function rep(p: any) {
  return "abc".replace(p, "Y");
}
function repAll(p: any) {
  return "abcb".replaceAll(p, "Y");
}
function mat(p: any) {
  const r = "abc".match(p);
  return r === null ? "null" : r[0];
}
function sea(p: any) {
  return "abc".search(p);
}
function spl(p: any) {
  return "abcbd".split(p).join("|");
}
console.log("param", rep(/b/), repAll(/b/g), mat(/b/), sea(/b/), spl(/b/));
console.log("global", "abcb".replace(reg, "Z"), "abcb".match(reg));
console.log("string", rep("b"), sea("c"), mat("a"));
