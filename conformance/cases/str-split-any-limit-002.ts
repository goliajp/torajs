// any receiver, limit 0: split's step 5 ToStrings the separator before
// step 6 answers [], so a separator's toString is observed and its
// throw propagates; undefined and a RegExp separator observe nothing.
const s: any = "a,b,c";
const sep: any = { toString() { console.log("ts"); return ","; } };
console.log(JSON.stringify(s.split(sep, 0)));
try {
  s.split({ toString() { throw new Error("boom"); } }, 0);
  console.log("no throw");
} catch (e) {
  console.log("threw", (e as Error).message);
}
console.log(JSON.stringify(s.split(undefined, 0)), JSON.stringify(s.split(/,/, 0)));
console.log(JSON.stringify(s.split(sep, 1)), JSON.stringify(s.split(sep, -0)));
