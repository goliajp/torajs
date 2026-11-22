// A class setter whose parameter is `any[]` receives a typed block as
// it is; the call marks the block's element kind, as a plain call to
// an `any[]` parameter does, so the setter's reads see the strings.
const so: { a: number; bb: number } = { a: 1, bb: 2 };

class C {
  v: any = null;
  set p(n: any[]) {
    this.v = n;
    console.log(JSON.stringify(n), n[0], n[1], n.length);
  }
}

function main() {
  const c = new C();
  c.p = Object.keys(so);
  c.p = "a1b2".match(/\d/g)!;
  console.log(c.v[1], typeof c.v[0]);
}
main();
