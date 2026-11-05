// "process" without the node: scheme names the same built-in module; a
// parameter of the same name keeps its own meaning, and an imported
// function is a value
import process from "process";
import { cwd } from "process";

function shadow(process: number): number {
  return process + 1;
}
console.log(shadow(1));
const getCwd = cwd;
console.log(getCwd() === process.cwd());
console.log(process.argv.length >= 1);
