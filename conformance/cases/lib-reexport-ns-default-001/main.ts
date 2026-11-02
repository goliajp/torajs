// a namespace request beside a default binding still lands the default
// when the module's default export is an imported binding
import z, * as ns from "./l1";
import * as ns2 from "./l2";
import w from "./l2";
import * as ns3 from "./l3";
import k from "./l3";
import * as star from "./s";
console.log(z, ns.default, Object.keys(ns).join());
console.log(w, ns2.default, ns2.x, Object.keys(ns2).join());
console.log(k, ns3.default);
console.log(star.x, "default" in star, Object.keys(star).join());
