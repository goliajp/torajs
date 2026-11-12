console.log("lib.ts body");
const c = require("./c.cjs");
export function get(): string {
  return c.k;
}
const known: any = { c: "./c.cjs", d: "./d.cjs" };
export function pick(name: string): any {
  return require(known[name]);
}
export function tryMissing(): string {
  try {
    require("./absent.cjs");
    return "loaded";
  } catch (e: any) {
    return e.code;
  }
}
