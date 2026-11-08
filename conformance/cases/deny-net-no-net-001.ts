// --deny-net leaves out only the network: a program that never
// reaches it prints what it prints without the flag. The expected
// output is bun's for this program run as written.
//
// build-flags: --deny-net

class Point {
  constructor(
    public x: number,
    public y: number,
  ) {}
}

async function later(n: number): Promise<number> {
  return n * 2;
}

async function main(): Promise<void> {
  const ps = [new Point(1, 2), new Point(3, 4)];
  console.log(ps.map((p) => p.x + p.y).join(","));
  console.log(JSON.stringify({ a: [1, "b"], c: null }));
  try {
    JSON.parse("{");
  } catch (e) {
    console.log(e instanceof SyntaxError);
  }
  console.log(await later(21));
}

main();
