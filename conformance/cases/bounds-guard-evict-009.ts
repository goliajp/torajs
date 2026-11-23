function main(): void {
  const xs: number[] = [701, 702, 703, 704, 705, 706, 707, 708];
  for (let i = 0; i < xs.length; i++)
    console.log(i, i === 4 ? (xs.pop(), xs.pop(), xs.pop(), xs.pop(), xs.pop(), xs.pop(), xs[i]) : xs[i]);
  console.log("len", xs.length);
}
main();
