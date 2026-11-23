function main(): void {
  const xs: number[] = [301, 302, 303, 304, 305, 306, 307, 308];
  const shrink = (): void => {
    xs.pop(); xs.pop(); xs.pop(); xs.pop(); xs.pop(); xs.pop(); xs.pop();
  };
  let junk: number[] = [];
  for (let i = 0; i < xs.length; i++) {
    if (i === 5) {
      shrink();
      junk = [921, 922, 923, 924, 925, 926, 927, 928];
    }
    const v = xs[i];
    console.log(i, v);
  }
  console.log("len", xs.length, junk.length);
}
main();
