import * as a from "./a.ts";
const ks = ["nums", "words", "fracs", "more"];
console.log(ks.map((k) => JSON.stringify(a[k])).join(" "));
console.log(JSON.stringify(Object.values(a)));
