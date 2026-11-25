// An awaited array of object-typed elements carries the widths of
// whatever built them, so its element type does not type the arrows
// handed to its methods.

type P = { right: number };
function load(): Promise<P[]> {
  return Promise.resolve(0).then((): P[] => [{ right: 0.25 }, { right: 1.5 }]);
}
async function main(): Promise<void> {
  const xs = await load();
  console.log(xs.map((v) => v.right * 2).join(","));
  const ys = await load();
  ys.forEach((v) => console.log(typeof v.right, v.right));
}
main();
