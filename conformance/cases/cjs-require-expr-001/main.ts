// a require whose argument is not a string literal finds, when it runs,
// the module a literal require of the same request loads (the same
// exports, the body run once), whether the request is spelled as a
// literal elsewhere in the program, built from parts, or an absolute
// path; one that names no file throws the literal miss's
// MODULE_NOT_FOUND error, and one that is not a non-empty string throws
// Node's argument errors. The expected output is Node's: bun's
// requireStack lists the requiring module only.
function base(p: string): string {
  return p.slice(p.lastIndexOf("/") + 1);
}
function show(e: any): void {
  const stack: string[] = e.requireStack;
  const head: string = e.message.split("\n")[0];
  const whole = head + "\nRequire stack:\n- " + stack.join("\n- ");
  console.log(head, e.code, e instanceof Error);
  console.log("  stack", stack.map(base).join(" < "), e.message === whole);
}
const dir = "./lib/";
const which = process.argv.length > 100 ? "nothing" : "a.cjs";
const a = require(dir + which);
console.log(a.name, a === require("./lib/a.cjs"), a === require("./lib/x/../a.cjs"));
console.log(a.kids.map((k: any) => k.name).join(","), a.again() === a.kids[0]);
console.log(a.data.list.length, a.data === require("./lib/d.json"));
console.log(require(["./lib", "b.cjs"].join("/")).name, a.kids[1] === require("./lib/b.cjs"));
for (const bad of ["./lib/" + "none.cjs", "no-such-package-x" + "/y"]) {
  try {
    require(bad);
  } catch (e) {
    show(e);
  }
}
try {
  a.miss("./gone");
} catch (e) {
  show(e);
}
for (const v of [5, undefined, null, "", true, {}]) {
  try {
    require(v as any);
  } catch (e: any) {
    console.log(e.name, e.code, e.message);
  }
}
