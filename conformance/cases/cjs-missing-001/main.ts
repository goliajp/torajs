// a literal require that names no file throws where it is called, as
// Node's does: an Error with code MODULE_NOT_FOUND whose requireStack
// lists the requiring module, then each module that first loaded the
// one before; a require never reached throws nothing. The expected
// output is Node's: bun's requireStack lists the requiring module only.
function base(p: string): string {
  return p.slice(p.lastIndexOf("/") + 1);
}
function show(e: any): void {
  const stack: string[] = e.requireStack;
  const head: string = e.message.split("\n")[0];
  const whole = head + "\nRequire stack:\n- " + stack.join("\n- ");
  console.log(head, e.code, e instanceof Error, Object.keys(e).join(","));
  console.log("  stack", stack.map(base).join(" < "), e.message === whole);
}
if (false) {
  require("./never-there");
}
const wide = process.argv.length > 100;
const pick = wide ? require("./not-here.cjs") : "arm not taken";
console.log(pick);
let opt: any = "fallback";
try {
  opt = require("optional-dep-not-installed");
} catch (e) {
  show(e);
}
console.log(opt);
try {
  require("./missing.cjs");
} catch (e) {
  show(e);
}
const a = require("./lib/a.cjs");
try {
  a.later();
} catch (e) {
  show(e);
}
try {
  require("./lib/c.cjs").deep();
} catch (e) {
  show(e);
}
try {
  require("./lib/b.cjs");
} catch (e) {
  show(e);
}
try {
  require("./lib/b.cjs");
} catch (e) {
  show(e);
}
console.log("done");
