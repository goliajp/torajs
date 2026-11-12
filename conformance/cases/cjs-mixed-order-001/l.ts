console.log("l.ts body");
const b = require("./b.cjs");
console.log("l.ts after require b.cjs", b.b);
export const l = "L";
