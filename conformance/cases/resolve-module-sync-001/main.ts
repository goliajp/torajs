// package.json "exports" with the `module-sync` condition, which tr
// matches as Node 26 and Deno 2.9 do (Node's packages documentation,
// "Conditional exports": `module-sync` matches whether the package is
// loaded through `import`, `import()` or `require()`; the keys of a
// conditions object are tried in written order): before `default`,
// before and after `import`, nested under `node`, and in a `*` pattern
// subpath. main.expected holds the output by that algorithm.
// intentional deviation from bun: bun 1.4.4 does not match
// `module-sync` and prints
// first:def before-import:imp after-import:imp nested:def nested:d/x
import { w as a } from "first";
import { w as b } from "before-import";
import { w as c } from "after-import";
import { w as d } from "nested";
import { w as e } from "nested/f/x";
console.log(a, b, c, d, e);
