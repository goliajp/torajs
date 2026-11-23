function main(): void {
  const xs: number[] = [601, 602, 603, 604, 605, 606, 607, 608];
  let junk: number[] = [];
  for (let i = 0; i < xs.length; i++) {
    if (i === 3) {
      xs.length = 1;
      junk = [951, 952, 953, 954, 955, 956, 957, 958];
    }
    const v = xs[i];
    console.log(i, v);
  }
  console.log("len", xs.length, junk.length);
}
main();
