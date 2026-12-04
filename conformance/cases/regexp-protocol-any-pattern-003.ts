// An `exec` written on another object leaves every RegExp of the
// program plain: an `any` pattern holding one runs each String method
// exactly as the native kernels compute it.
const o: any = {};
o.exec = () => "own";
const re: any = /b/g;
console.log("abcb".replace(re, "Y"));
console.log("abcb".replaceAll(re, "Y"));
console.log("abcb".match(re));
console.log("abcb".search(re));
console.log("abcb".split(re));
console.log([..."abcb".matchAll(re)].map((m) => m.index));
function f(p: any) {
  return "xbx".replace(p, "Q") + " " + "xbx".search(p) + " " + "xbx".split(p).length;
}
console.log(f(/b/));
console.log(f("x"));
const s: any = "a-b-c";
const dash: any = /-/g;
console.log(s.replace(dash, "+"), s.replaceAll(dash, "+"), s.split(dash), s.search(dash));
console.log(o.exec());
