// Which function a handler written as a name reaches is decided by
// scope (§9.4.2): a `const h = f` alias holds the declaration `f`, and a
// parameter that shares the name of a top-level function holds a
// function of its own. Each is called with the settled value as it is.

async function n42() {
  await 0;
  return 42;
}
async function n5() {
  await 0;
  return 5;
}

function f(x: string): string {
  console.log("outer f", x, typeof x);
  return "o";
}

function p(q: string): number {
  console.log("alias", q, typeof q);
  return 1;
}
const h = p;
const q1: Promise<any> = n42();
console.log(await q1.then(h));

const qn: Promise<any> = n5();
async function byParam(f: (x: number) => string): Promise<any> {
  return await qn.then(f);
}
console.log(
  await byParam((x: number) => {
    console.log("param f", x, typeof x, x * 2);
    return "p";
  }),
);
