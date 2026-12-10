class Z { "0": string = "init"; "1": string = "one"; n: string = "n" }
function len(f: () => number): string {
  try { return String(f()); } catch (e) { return "TE " + String(e instanceof TypeError); }
}
const i: number = JSON.parse("0");
const z = new Z();
(z as any)[i] = null;
console.log(len(() => z[0].length), z[0] === null, typeof z[0]);
console.log(z[1].length, z.n.length);
const j: number = JSON.parse("1");
const w = new Z();
(w as any)[j] = undefined;
console.log(len(() => w[1].length), typeof w[1], w[0].length);
