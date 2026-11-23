function main(): void {
  const xs: number[] = [401, 402, 403, 404, 405, 406, 407, 408];
  const ys = xs;
  let junk: number[] = [];
  for (let i = 0; i < xs.length; i++) {
    if (i === 4) {
      ys.pop(); ys.pop(); ys.pop(); ys.pop(); ys.pop(); ys.pop();
      junk = [931, 932, 933, 934, 935, 936, 937, 938];
    }
    const v = xs[i];
    console.log(i, v);
  }
  console.log("len", xs.length, junk.length);
}
main();
