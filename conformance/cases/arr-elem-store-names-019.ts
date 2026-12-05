// an any object with a fractional field stored by fill() into an annotated object array
const xs: { a: number }[] = [{ a: 1 }, { a: 2 }];
const v: any = JSON.parse('{"a": 1.5}');
xs.fill(v);
let s = 0;
for (const x of xs) s += x.a;
console.log(xs.length, s, xs.map((x) => x.a).join(","));
