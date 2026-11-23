function main(): void {
  const xs: number[] = [501, 502, 503, 504, 505, 506, 507, 508];
  const ys = xs;
  let junk: number[] = [];
  for (let i = 0; i < xs.length; i++) {
    if (i === 3) {
      ys.length = 0;
      junk = [941, 942, 943, 944, 945, 946, 947, 948];
    }
    const v = xs[i];
    console.log(i, v);
  }
  console.log("len", xs.length, junk.length);
}
main();
