// the namespace object of node:process read as a value: its default is
// the process object, its fields the process members, and a write to
// one of its fields throws (§10.4.6.9: [[Set]] answers false, and
// module code is strict)
import * as p from "node:process";

console.log(typeof p);
console.log(Object.keys(p).includes("argv"), Object.keys(p).includes("default"));
console.log(p.default === process);
console.log(p.env === process.env);
function threw(f: () => void): string {
  try {
    f();
    return "no throw";
  } catch (e) {
    return e instanceof TypeError ? "TypeError" : "other";
  }
}
console.log(threw(() => {
  p.platform = "x";
}));
console.log(p.platform === process.platform);
