// fill lanes while Object.setPrototypeOf stands every builtin method down
const bare: any = Object.setPrototypeOf({ k: 1 }, null);
function fillWhile(n: number): number[] {
  const xs: number[] = [];
  let i = 0;
  while (i < n) {
    xs.push(i + 0.5);
    i = i + 1;
  }
  return xs;
}
function codes(src: string): number[] {
  const out: number[] = [];
  let i = 0;
  while (i < src.length) {
    const c = src.charCodeAt(i);
    if (c === 44) {
      i = i + 1;
    } else {
      out.push(c - 48);
      i = i + 1;
    }
  }
  return out;
}
function fillFor(n: number): number[] {
  const xs: number[] = [];
  for (let i = 0; i < n; i++) xs.push(i * i);
  return xs;
}
console.log(fillWhile(4).join(","), codes("1,2,3,9").join(","), fillFor(5).join(","));
console.log(bare.k, Object.getPrototypeOf(bare));
