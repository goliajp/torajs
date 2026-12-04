// `Symbol.replace` defined away on a RegExp a typed binding holds,
// then handed on as `any`: step 2's GetMethod answers undefined, so
// replace and replaceAll search for the pattern's source text (step 4).
const re0 = /./g;
Object.defineProperty(re0, Symbol.replace, { value: undefined });
const re: any = re0;
console.log("replace", "a/./gb".replace(re, "Y"));
console.log("replaceAll", "a/./gb".replaceAll(re, "Y"));
function f(p: any) {
  return "a/./gb".replace(p, "Y");
}
function g(p: any) {
  return "a/./gb".replaceAll(p, "Y");
}
console.log("param", f(re0), g(re0));
const plain: any = /b/g;
console.log("plain", "abcb".replace(plain, "Y"), "abcb".search(plain));
