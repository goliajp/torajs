// A top-level `const z = Number(...)` read from a named or async
// function body holds a Number primitive whatever the argument is
// (§21.1.1.1), so the reader sees a number and passes it on as one.
const z = Number(process.argv.length > 5 ? 1 : 0);
const s = Number("2.5");
const b = Number(true);
const u = Number(undefined);
const h: any = "7";
const fromAny = Number(h);
const big = Number(10n);

function take(n: number): number {
  return n * 2;
}

function named(): string {
  return [typeof z, z + 1, s * 2, b, u, fromAny + 1, big].join(" ");
}

async function main(): Promise<void> {
  const k = z + 4;
  console.log(take(k), typeof z, take(s), Number.isNaN(u));
  await null;
  console.log(named(), take(fromAny), typeof fromAny);
}
main();

let w = Number("3");
function bump(): number {
  w = w + 0.5;
  return w;
}
console.log(bump(), bump(), typeof w);
