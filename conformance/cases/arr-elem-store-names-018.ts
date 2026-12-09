// an any object with a fractional field stored by splice() into an annotated object array
const xs: { a: number }[] = [{ a: 1 }, { a: 2 }];
const v: any = JSON.parse('{"a": 1.5}');
xs.splice(0, 0, v);
let s = 0;
for (const x of xs) s += x.a;
console.log(xs.length, s, xs.map((x) => x.a).join(","));
