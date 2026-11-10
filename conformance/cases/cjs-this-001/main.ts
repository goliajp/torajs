// top-level this in a CommonJS module is the object module.exports
// starts as (Node calls the module wrapper with it as the receiver)
const m = require("./m.cjs");
console.log(m.x, m.y, m.z);
