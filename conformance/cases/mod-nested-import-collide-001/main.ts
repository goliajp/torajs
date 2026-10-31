// A library's own import binding lands under the library's spelling
// only: the entry declaring the same top-level name keeps its own
// binding, whichever import form the library used and however the
// library refers to it (shorthand, typeof, closures, `.name`, export
// default, a re-export clause, a class heritage, beside a type
// parameter of the same spelling).
import { g } from "./lib_alias.ts";
import { h, hn } from "./lib_plain.ts";
import { k } from "./lib_forms.ts";
import { r } from "./lib_rebind.ts";
import hd, { refs } from "./lib_refs.ts";
import { X, q } from "./lib_heritage.ts";
import { t2 } from "./lib_tparam.ts";
import { use } from "./lib_reexp.ts";
const helper = "mine";
let d = 1;
const ns = 2;
console.log(g(), h(), helper);
console.log(k(), d, ns);
console.log(r(5), helper);
d = 3;
console.log(d);
console.log(hn(), refs(), hd(), hd.name);
const x = new X();
console.log(x.more(), x.tag(), x instanceof X, q(4));
console.log(t2(), use(), helper);
