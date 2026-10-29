// `#` specifiers through the "imports" of the nearest package.json: a
// path whose `.js` is found as `.ts`, a `*` pattern, conditions in key
// order (tr does not match `bun`, so `#cond` falls to `default`; bun
// itself prints `bun` there), and a bare package target, whose own `#`
// imports read that package's package.json.
import { w as a } from "#util";
import { w as b } from "#lib/one";
import { w as c } from "#cond";
import { w as d } from "#dep";
console.log(a, b, c, d);
