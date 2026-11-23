function sum(vals: number[]): number {
  let s = 0;
  for (let i = 0; i < vals.length; i++) {
    s += vals[i];
  }
  return s;
}
function scaled(): number {
  const xs: number[] = [];
  for (let k = 0; k < 64; k++) xs.push(k * 3);
  let s = 0;
  for (let i = 0; i < xs.length; i++) {
    s += Math.floor(xs[i] / 2);
    if (i === 63) console.log("last");
    s += xs[i];
  }
  return s;
}
const word = "bounds";
let c = 0;
for (let i = 0; i < word.length; i++) {
  c += word.charCodeAt(i);
  if (i === 5) console.log(i);
}
console.log(sum([1, 2, 3]), scaled(), c);
