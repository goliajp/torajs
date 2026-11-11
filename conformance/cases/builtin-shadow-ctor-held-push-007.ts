// a patch installed through Object.getPrototypeOf reaches every lane
const ap: any = Object.getPrototypeOf([]);
const orig = ap.push;
let calls = 0;
ap.push = function (this: any, ...items: any[]) {
  calls++;
  return orig.apply(this, items);
};
function fillFor(n: number): number[] {
  const xs: number[] = [];
  for (let i = 0; i < n; i++) xs.push(i);
  return xs;
}
function fillWhile(n: number): number[] {
  const xs: number[] = [];
  let i = 0;
  while (i < n) {
    xs.push(i * 2);
    i = i + 1;
  }
  return xs;
}
function codes(src: string): number[] {
  const out: number[] = [];
  let i = 0;
  while (i < src.length) {
    const c = src.charCodeAt(i);
    if (c !== 32) out.push(c);
    i = i + 1;
  }
  return out;
}
console.log(fillFor(3).join(","), calls);
console.log(fillWhile(4).join(","), calls);
console.log(codes("a b c").join(","), calls);
