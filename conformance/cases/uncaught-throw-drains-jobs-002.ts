// the jobs a throw out of the top level still runs (§9.5) read and
// write the top-level bindings, which stay alive until they have run;
// the throw leaves a for-of, which closes first (§7.4.9)
//
// exit-code: 1
class Box {
  v: string;
  constructor(v: string) {
    this.v = v;
  }
}
const xs: number[] = [1, 2, 3];
const b = new Box("boxed");
const m = new Map<string, number>();
m.set("k", 7);
let s: string = "s" + xs.length;
Promise.resolve()
  .then(() => {
    console.log(xs.length, b.v, m.get("k"), s);
    xs.push(4);
    s = s + "!";
  })
  .then(() => console.log(xs.join(","), s));
for (const x of xs) {
  if (x === 2) {
    throw new Error("in loop " + x);
  }
}
