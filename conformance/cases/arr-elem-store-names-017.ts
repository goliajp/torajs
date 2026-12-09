// a null field of an any object stored by toSpliced() into an optional number member
const xs: { a?: number }[] = [{ a: 1 }, {}];
const v: any = JSON.parse('{"a":null}');
const ys = xs.toSpliced(1, 0, v);
const e = ys[1];
console.log(ys.length, e.a === null, String(e.a), JSON.stringify(ys));
