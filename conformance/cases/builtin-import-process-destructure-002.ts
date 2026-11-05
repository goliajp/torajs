// destructuring declarations of every shape bind names that a namespace
// import of node:process also brings
import * as ns from "node:process";
const { a: { platform } } = { a: { platform: "own" } };
let { env = "dflt" } = {} as { env?: string };
var { argv, ...rest } = { argv: 1, cwd: 2, exit: 3 };
const [stdout = "o", ...stderr] = [] as string[];
console.log(platform, env, argv, JSON.stringify(rest), stdout, stderr.length);
console.log(typeof ns.platform, typeof ns.env, Array.isArray(ns.argv), typeof ns.cwd);
console.log(typeof ns.stdout, typeof ns.stderr);
