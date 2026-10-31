// tsconfig.json `paths`: a `*` pattern, the longest prefix winning over
// a shorter one, an exact key winning over a pattern, the next target
// tried when the first is missing, `paths` before `node_modules`, a
// miss falling back to `node_modules`, a suffix pattern (`s/other.js`
// maps to `./src/other.ts`), the longer suffix winning between two keys
// of equal prefix, and an absolute specifier mapped. Modules in other
// directories are mapped by the config nearest to them, not by this
// one: `sub/` reaches its `paths` through `extends`, `j/` has only a
// `jsconfig.json`, `bom/` a `tsconfig.json` starting with a byte order
// mark, `bu/` sets `baseUrl` to its own directory, and the package
// `own` in `node_modules` has a `tsconfig.json` of its own.
import { name as wildcard } from "@/util/name";
import { name as longest } from "lib/sub/deep";
import { name as shorter } from "lib/top";
import { name as exact } from "lib/sub/exact";
import { name as fallback } from "fb/item";
import { name as local } from "dup";
import { name as miss } from "pkgmiss";
import { name as suffix } from "s/other.js";
import { name as longerSuffix } from "q/deep.lib";
import { name as absolute } from "/virtual/other";
import { name as nested } from "./sub/user.ts";
import { jName as jsconfig } from "./j/user.ts";
import { bomName as bom } from "./bom/user.ts";
import { buName as baseUrl } from "./bu/user.ts";
import { pkgName as pkg } from "own";
console.log(wildcard, longest, shorter, exact, fallback);
console.log(local, miss, suffix, longerSuffix, absolute);
console.log(nested, jsconfig, bom, baseUrl, pkg);
