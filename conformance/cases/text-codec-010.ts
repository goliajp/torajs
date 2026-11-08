import util from "node:util";
const KE = ["Text", "Encoder"].join("");
const ns = { u: util };
const proto = { __proto__: ns };
const d3 = proto.u;
console.log("proto", typeof d3[KE]);
