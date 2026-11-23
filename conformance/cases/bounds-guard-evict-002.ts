let xs: number[] = [201, 202, 203, 204, 205, 206, 207, 208];
function shrink(): void {
  xs.length = 0;
}
let junk: number[] = [];
for (let i = 0; i < xs.length; i++) {
  if (i === 3) {
    shrink();
    junk = [911, 912, 913, 914, 915, 916, 917, 918];
  }
  const v = xs[i];
  console.log(i, v);
}
console.log("len", xs.length, junk.length);
