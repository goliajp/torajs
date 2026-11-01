// import defer: the module loads with the importer but its body (and the
// bodies of the modules it imports eagerly) runs at the first string-keyed
// read of the deferred namespace, once; its own deferred import waits
import { log } from "./log.ts";
import defer * as a from "./a.ts";

log.push("main");
console.log(log.join(","));
console.log(a.value);
console.log(log.join(","));
console.log(a.value + a.twice());
console.log(log.join(","));
console.log(a.readInner());
console.log(log.join(","));
