function main(): void {
  const xs: number[] = [711, 712, 713, 714, 715, 716, 717, 718];
  for (let i = 0; i < xs.length; i++) {
    console.log(i, i === 4 ? (xs.pop(), xs.pop(), xs.pop(), xs.pop(), xs.pop(), xs.pop(), xs[i]) : xs[i]);
  }
  console.log("len", xs.length);
}
main();
