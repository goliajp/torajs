// A class instance's integer-keyed expandos merge with its
// integer-named fields by value on every surface (§10.1.11.1): an
// expando above every integer field comes after them, one between two
// fields sits between them. console.log merges them the same way.
class D {
  b = 1;
  10 = "ten";
}
const d: any = new D();
d[30] = "x";
d.z = 0;
console.log(Object.keys(d).join("|"));
console.log(Object.values(d).join("|"));
console.log(Object.entries(d).map(([k, v]) => k + "=" + v).join("|"));
console.log(JSON.stringify(d));

const e: any = new D();
e[3] = "three";
e[30] = "thirty";
e.y = 9;
console.log(Object.keys(e).join("|"));
console.log(Object.values(e).join("|"));
console.log(Object.entries(e).map(([k, v]) => k + "=" + v).join("|"));
console.log(JSON.stringify(e));
const seen: string[] = [];
for (const k in e) seen.push(k);
console.log(seen.join("|"));
console.log(e);

class F {
  2 = "two";
  a = "A";
  7 = "seven";
}
const f: any = new F();
f[5] = "five";
f[1] = "one";
f[9] = "nine";
f.q = "Q";
console.log(Object.keys(f).join("|"));
console.log(Object.values(f).join("|"));
console.log(JSON.stringify(f));
console.log(f);

// every field integer-named: the expandos above them go past the loop
class G {
  4 = "four";
}
const g: any = new G();
g[8] = "eight";
g[0] = "zero";
g.s = "S";
console.log(Object.values(g).join("|"));
console.log(JSON.stringify(g));
console.log(g);

// a private element is no row of the walk
class H {
  #p = 1;
  6 = "six";
  m = "M";
  peek(): number {
    return this.#p;
  }
}
const h: any = new H();
h[2] = "two";
h[60] = "sixty";
console.log(Object.values(h).join("|"));
console.log(JSON.stringify(h));
console.log(Object.entries(h).map(([k, v]) => k + "=" + v).join("|"));
