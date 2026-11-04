// The helpers a `with` statement brings in, and a direct eval's text,
// are parsed from text of their own; none of it may cut a byte out of
// the source text a function of the program answers (§20.2.3.5: the
// text the function was parsed from, here with its types erased; bun
// reprints a script's functions from its own syntax tree instead, so
// the expected output is declared).
function entry(n: number, label: string): string {
  let out: string = label;
  let i = 0;
  while (i < n) {
    const step: number = i * 3;
    out = out + ":" + step;
    i += 1;
  }
  const tail = out.length as number;
  if (tail > 40) {
    out = out.slice(0, 40);
  }
  return out;
}

var scope: any = { x: 2, y: 3 };
with (scope) {
  console.log(x * y);
  x = 10;
}
console.log(scope.x);
var k = eval("var a1: number = 1; var a2: number = 2; var a3: number = 3; var a4: number = 4; var a5: number = 5; var a6: number = 6; var a7: number = 7; var a8: number = 8; var a9: number = 9; var a10: number = 10; var a11: number = 11; var a12: number = 12; var a13: number = 13; var a14: number = 14; var a15: number = 15; var a16: number = 16; var a17: number = 17; var a18: number = 18; var a19: number = 19; var a20: number = 20; var a21: number = 21; var a22: number = 22; var a23: number = 23; var a24: number = 24; var a25: number = 25; var a26: number = 26; var a27: number = 27; var a28: number = 28; var a29: number = 29; var a30: number = 30; var a31: number = 31; var a32: number = 32; var a33: number = 33; var a34: number = 34; var a35: number = 35; var a36: number = 36; var a37: number = 37; var a38: number = 38; var a39: number = 39; var a40: number = 40; var s: number = 0; for (var j: number = 0; j < 4; j++) { s += j * a2; } (s + a40) as number");
console.log(k);
console.log(String(entry));
console.log(entry(5, "e"));
