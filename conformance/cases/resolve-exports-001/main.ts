// package.json "exports": a conditions object matched in key order
// against bun's set (`types`, `require`, `module-sync`, `module` and
// `browser` are skipped), a plain string, an explicit subpath whose
// `.js` target is found as `.ts`, `*` patterns where the longer prefix
// wins, and `import` before `default`.
import { w as a } from "cond";
import { w as b } from "exp";
import { w as c } from "exp/feature";
import { w as d } from "exp/sub/deep/x";
import { w as e } from "exp/sub/special/x";
import { w as f } from "str-exports";
console.log(a, b, c, d, e, f);
