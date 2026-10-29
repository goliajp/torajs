// Packages found in node_modules that declare no "exports": "main" is
// probed with extensions (`./lib/entry.js` finds entry.ts) and wins over
// "module"; a "main" naming a directory finds its index; without "main"
// the package index is probed JavaScript first inside node_modules; a
// subpath is probed the same way; scoped names; and the node_modules
// nearest the importing file wins over one further up.
import { w as a } from "pkg-main";
import { w as b } from "pkg-main-dir";
import { w as c } from "pkg-index";
import { w as d } from "pkg-index/lib/util";
import { w as e } from "@scope/pkg";
import { w as f } from "./sub/m.ts";
console.log(a, b, c, d, e, f);
