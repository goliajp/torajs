// an any object with a fractional field stored by toSpliced() into the product of an annotated object array
const xs: { a: number }[] = [{ a: 1 }, { a: 2 }];
const v: any = JSON.parse('{"a": 1.5}');
const ys = xs.toSpliced(0, 0, v);
let s = 0;
for (const x of ys) s += x.a;
console.log(ys.length, s, ys.map((x) => x.a).join(","));
