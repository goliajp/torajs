// node:test's namespace holds Node's names and no name of vitest's:
// `bench` comes from tr:bench, not from here
import * as t from "node:test";

const names = ["after", "afterEach", "before", "beforeEach", "default", "describe", "it", "mock", "suite", "test"];
for (const n of names) console.log(n, n in t);
for (const n of ["bench", "expect", "vi"]) console.log(n, n in t);
