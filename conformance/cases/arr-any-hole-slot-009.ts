// toReversed over an `any[]` with holes reads every index through [[Get]],
// from the last index down, so prototype getters run in that order.
const r: any[] = [];
r.length = 3;
r[1] = "m";
let order = "";
Object.defineProperty(Array.prototype, "0", {
  get() {
    order += "0";
    return "a";
  },
  configurable: true,
});
Object.defineProperty(Array.prototype, "2", {
  get() {
    order += "2";
    return "c";
  },
  configurable: true,
});
console.log(r.toReversed().join(), order);
const r2: any[] = new Array(3);
r2[1] = "n";
order = "";
console.log(r2.toReversed().join(), order);
