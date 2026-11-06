// `await` of a call whose callee is itself a call or an element: the
// awaited value is the returned async function's result, fractional
// numbers included.
function outer(d: number) {
  const g = (v: number): number => v - d;
  return async (): Promise<number> => {
    return await Promise.resolve(7).then(g);
  };
}

const fs = [
  async (v: number): Promise<number> => v / 4,
  async (v: number): Promise<number> => v * 2,
];

async function main(): Promise<void> {
  const a = await outer(100.5)();
  const b = await outer(3)();
  const c = await fs[0](9);
  const d = await fs[1](5);
  console.log(a, b, c, d, a + b + c + d);
}

main();
