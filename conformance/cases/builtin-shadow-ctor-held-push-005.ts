// fill lanes while Object.getPrototypeOf stands every builtin method down
const ap: any = Object.getPrototypeOf([]);
function fillWhile(n: number): number[] {
  const xs: number[] = [];
  let i = 0;
  while (i < n) {
    xs.push(i);
    i = i + 1;
  }
  return xs;
}
class Tok {
  kind: number;
  val: number;
  constructor(kind: number, val: number) {
    this.kind = kind;
    this.val = val;
  }
}
function tokens(src: string): Tok[] {
  const out: Tok[] = [];
  let i = 0;
  while (i < src.length) {
    const c = src.charCodeAt(i);
    if (c === 32) {
      i = i + 1;
    } else if (c >= 48 && c <= 57) {
      let v = 0;
      while (i < src.length) {
        const d = src.charCodeAt(i);
        if (d < 48 || d > 57) break;
        v = v * 10 + (d - 48);
        i = i + 1;
      }
      out.push(new Tok(1, v));
    } else {
      out.push(new Tok(2, c));
      i = i + 1;
    }
  }
  return out;
}
function codes(src: string): number[] {
  const out: number[] = [];
  let i = 0;
  while (i < src.length) {
    out.push(src.charCodeAt(i));
    i = i + 1;
  }
  return out;
}
const a = fillWhile(5);
console.log(a.length, a.join(","));
const t = tokens("12 + 345*6");
console.log(t.length, t.map((x) => x.kind + ":" + x.val).join(" "));
console.log(codes("abc").join(","));
console.log(typeof ap.push);
