// typed and any receivers with an any separator, limit 0, in a program
// whose computed-key object literal sends any separators through the
// symbol lane: split's step 5 ToStrings the separator before step 6
// answers [], so its toString is observed and its throw propagates.
const k = "kk" + String(process.argv.length);
const o: any = { [k]: 1 };
const sep: any = { toString() { console.log("ts"); return ","; } };
console.log(JSON.stringify("a,b,c".split(sep, 0)), o[k]);
function g(p: any, n: any): string[] {
  return "a,b,c".split(p, n);
}
function h(r: any, p: any, n: any): any {
  return r.split(p, n);
}
console.log(JSON.stringify(g(sep, 0)), JSON.stringify(h("a,b,c", sep, 0)));
try {
  g({ toString() { throw new Error("boom"); } }, 0);
  console.log("no throw");
} catch (e) {
  console.log("threw", (e as Error).message);
}
try {
  h("a,b", { toString() { throw new Error("boom2"); } }, 0);
  console.log("no throw");
} catch (e) {
  console.log("threw", (e as Error).message);
}
console.log(JSON.stringify(g(undefined, 0)), JSON.stringify(g(/,/, 0)), JSON.stringify(g(sep, 2)));
