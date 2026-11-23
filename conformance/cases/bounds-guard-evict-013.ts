const xs: number[] = [11, 12, 13, 14, 15];
let i = 0;
const seen: string[] = [];
async function worker(name: string): Promise<void> {
  while (i < xs.length) {
    await null;
    const v = xs[i];
    seen.push(name + ":" + v);
    i++;
  }
}
async function main(): Promise<void> {
  await Promise.all([worker("a"), worker("b")]);
  console.log(seen.join(","));
  const ys: number[] = [1, 2, 3, 4, 5, 6];
  let out = 0;
  let j = 0;
  for (j = 0; j < ys.length; j++) {
    if (j === 2) {
      await Promise.resolve().then(() => {
        ys.length = 3;
      });
    }
    out += ys[j] === undefined ? 100 : ys[j];
  }
  console.log(out, j);
}
main();
