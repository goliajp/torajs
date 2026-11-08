// the util module object reached through object literals whose fields
// are not all plain data: a spread, a computed key, a getter and a
// method reading through this (a __proto__ field is text-codec-010)
import util from "node:util";

const KE = ["Text", "Encoder"].join("");
const KD = ["Text", "Decoder"].join("");

const ns = { u: util };
const spread = { ...ns };
const d1 = spread.u;
console.log("spread", typeof d1[KE], typeof d1[KD]);

const key = ["u"].join("");
const computed = { [key]: util };
const d2 = computed.u;
console.log("computed", typeof d2[KE]);


const getter = {
  u0: util,
  get u() {
    return this.u0;
  },
};
const d4 = getter.u;
console.log("getter", typeof d4[KE]);

const method = {
  u0: util,
  m() {
    return this.u0;
  },
};
const d5 = method.m();
console.log("method", typeof d5[KE]);
console.log(new d1[KE]().encode("a"));
