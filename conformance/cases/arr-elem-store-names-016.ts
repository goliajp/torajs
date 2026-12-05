// a null field of an any object stored by fill() into an optional number member
const xs: { a?: number }[] = [{ a: 1 }, {}];
const v: any = JSON.parse('{"a":null}');
xs.fill(v, 1);
const e = xs[1];
console.log(xs.length, e.a === null, String(e.a), JSON.stringify(xs));
