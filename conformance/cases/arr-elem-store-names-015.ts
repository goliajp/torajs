// a null field of an any object stored by splice() into an optional number member
const xs: { a?: number }[] = [{ a: 1 }, {}];
const v: any = JSON.parse('{"a":null}');
xs.splice(0, 0, v);
const e = xs[0];
console.log(xs.length, e.a === null, String(e.a), JSON.stringify(xs));
