let xs: number[] = [101, 102, 103, 104, 105, 106, 107, 108];
function shrink(): void {
  xs.pop(); xs.pop(); xs.pop(); xs.pop(); xs.pop(); xs.pop();
}
let junk: number[] = [];
for (let i = 0; i < xs.length; i++) {
  if (i === 4) {
    shrink();
    junk = [901, 902, 903, 904, 905, 906, 907, 908];
  }
  const v = xs[i];
  console.log(i, v);
}
console.log("len", xs.length, junk.length);
