// the timer functions are properties of the global object: a computed
// read finds them, as writable, enumerable, configurable functions
const g: any = globalThis;
const set = "set" + "Timeout";
console.log(typeof g[set], g[set] === setTimeout);
for (const n of ["setTimeout", "setInterval", "clearTimeout", "clearInterval"]) {
  const d = Object.getOwnPropertyDescriptor(g, n)!;
  console.log(n, typeof d.value, d.writable, d.enumerable, d.configurable, g[n].name, g[n].length);
}
console.log("setInterval" in g, Object.keys(g).includes("clearTimeout"));
const t = g[set](() => console.log("ran through a computed read"), 1);
g["clear" + "Timeout"](g[set](() => console.log("never"), 1));
console.log(typeof t);
