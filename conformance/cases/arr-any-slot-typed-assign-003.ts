// an any[] a call hands out while something else still holds it is that
// same array once assigned into, bound to, or returned as number[]: no
// copy may part the two holders
let store: any[] = [1];
function g(): any[] {
  return store;
}
let nums: number[] = [0];
nums = g();
nums.push(2);
console.log(store.length, nums.length, nums === store);
function run() {
  const local: number[] = g();
  local.push(3);
  console.log(store.length, local === store);
}
run();
function h(): number[] {
  return g();
}
const r = h();
r.push(4);
console.log(store.length, r === store);
// the same for string and boolean elements
let sstore: any[] = ["a"];
function gs(): any[] {
  return sstore;
}
const strs: string[] = gs();
strs.push("b");
console.log(sstore.join(), strs === sstore, strs[0] + strs[1]);
let bstore: any[] = [true];
function gb(): any[] {
  return bstore;
}
let bools: boolean[] = [false];
bools = gb();
bools.push(false);
console.log(bstore.join(), bools === bstore, bools[0] && !bools[1]);
