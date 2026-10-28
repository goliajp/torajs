// An arrow bound inside a loop, branch or try body that hands back a
// read past the end answers `undefined` when called by its binding,
// as the same arrow bound at the top level does.
const xs: number[] = [1, 2];
for (const x of xs) {
  const y = xs[x + 3];
  const g = () => y;
  console.log(g());
  function h() {
    return y;
  }
  console.log(h());
}
for (let i = 0; i < 1; i++) {
  const y = xs[i + 3];
  const g = () => y;
  console.log(g());
}
let n = 0;
while (n < 1) {
  const g = () => xs[n + 5];
  console.log(g());
  n++;
}
if (xs.length > 0) {
  const g = (i: number) => xs[i];
  console.log(g(0), g(9));
}
try {
  const g = () => xs[4];
  const k = g;
  console.log(k());
} catch (e) {
  console.log("caught");
}
