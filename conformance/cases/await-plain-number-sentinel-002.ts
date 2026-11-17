// An `undefined` that an await of a plain number handed back keeps
// answering `undefined` once it leaves the function it was read in:
// as a typed parameter of a function or a method, as the return of a
// function that hands its parameter back, through a closure that
// captured it, and through a class field.
const xs: number[] = [];
for (let i = 0; i < 3; i++) xs.push(i + 0.5);

function g(p: number): void {
  console.log("param", p, typeof p);
}

function h(p: number): number {
  return p;
}

class O {
  m(p: number) {
    console.log("method", p, typeof p);
  }
}

class C {
  v: number = 0;
  async run() {
    this.v = await xs[10];
    console.log("this", this.v, typeof this.v);
  }
}

async function main(): Promise<void> {
  g(await xs[10]);
  g(1.5);
  console.log("passthrough", h(await xs[10]), h(2.5));
  let y = await xs[10];
  const f = () => y;
  console.log("closure", f(), typeof f());
  const o = new O();
  o.m(await xs[10]);
  await new C().run();
}
main();
