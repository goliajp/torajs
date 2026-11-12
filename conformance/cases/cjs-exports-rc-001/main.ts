// writing module.exports over and over from a function of the module's
// body: each write lets go of the object the slot held before, while an
// object some binding still holds stays alive (the first exports object
// here, which the last one carries as `first`)
const m = require("./m.cjs");
console.log(m.i, m.tag, m.first.keep, Object.keys(m).join(","));
console.log(require("./m.cjs") === m);
