// a module whose body threw is loaded again by the module it had
// loaded, and a require that names no file in that second run lists
// each run of each module once: the new x, then q, then the failed x
// that loaded q, then the entry. The expected output is Node's: bun's
// requireStack lists the requiring module only.
function base(p: string): string {
  return p.slice(p.lastIndexOf("/") + 1);
}
function show(e: any): void {
  const stack: string[] = e.requireStack;
  const head: string = e.message.split("\n")[0];
  const whole = head + "\nRequire stack:\n- " + stack.join("\n- ");
  console.log(head, e.code);
  console.log("  stack", stack.map(base).join(" < "), e.message === whole);
}
try {
  require("./lib/x.cjs");
} catch (e) {
  console.log("caught", (e as Error).message);
}
const q = require("./lib/q.cjs");
try {
  q.again();
} catch (e) {
  show(e);
}
try {
  q.again();
} catch (e) {
  show(e);
}
console.log("done");
