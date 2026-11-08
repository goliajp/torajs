// Two functions with the same stack-passed parameters hand them back
// and forth in tail position, 200k rounds deep, entered through a
// function with one parameter that is itself called through a function
// value and through `any`, and directly. Their bodies are too large to
// fold one into the other.
const DEPTH = 200003;

function fore(
  n: number, a: string, b: string, c: string, d: string, e: string,
  f: string, g: string, h: string, i: string,
): string {
  if (n === 0) {
    let s = "fore:" + a + b + c + d + e + f + g + h + i;
    s += "|" + i + h + g + f + e + d + c + b + a;
    s += "|" + (a + c + e + g + i).length + (b + d + f + h).length;
    s += "|" + (a < b ? a : b) + (c < d ? c : d) + (e < f ? e : f);
    s += "|" + (g < h ? g : h) + (h < i ? h : i) + (a === i ? "=" : "!");
    return s;
  }
  return aft(n - 1, b, a, c, d, e, f, g, h, i);
}

function aft(
  n: number, a: string, b: string, c: string, d: string, e: string,
  f: string, g: string, h: string, i: string,
): string {
  if (n === 0) {
    let s = "aft:" + a + b + c + d + e + f + g + h + i;
    s += "|" + b + a + d + c + f + e + h + g + i;
    s += "|" + (a + b + c).length + (d + e + f).length + (g + h + i).length;
    s += "|" + (a > b ? a : b) + (c > d ? c : d) + (e > f ? e : f);
    s += "|" + (g > h ? g : h) + (h > i ? h : i) + (b === h ? "=" : "!");
    return s;
  }
  return fore(n - 1, a, b, c, d, e, f, g, i, h);
}

function enter(n: number): string {
  return fore(n, "a", "b", "c", "d", "e", "f", "g", "h", "i");
}

const viaValue: (n: number) => string = enter;
console.log(viaValue(DEPTH));
const viaAny: any = enter;
console.log(viaAny(DEPTH + 1));
console.log(enter(DEPTH + 2));
console.log(fore(5, "1", "2", "3", "4", "5", "6", "7", "8", "9"));
console.log(aft(6, "1", "2", "3", "4", "5", "6", "7", "8", "9"));
