// A top-level binding annotated with a concrete type and initialized
// with `JSON.parse(text)` parses into the global's own slot when a
// function body reads it: a number, a string, a class instance, an
// array of numbers, of class instances, of objects with an `any` field,
// an object with an `any` field and an `any[]`.

class P {
  x: number = 0;
  y: number = 0;
}

const num: number = JSON.parse("2.5");
const str: string = JSON.parse('"ab"');
const p: P = JSON.parse('{"x":1,"y":2}');
const xs: number[] = JSON.parse("[1,2,3]");
const ps: P[] = JSON.parse('[{"x":3,"y":4}]');
const ks: { k: any }[] = JSON.parse('[{"k":"z"}]');
const ko: { k: any } = JSON.parse('{"k":"w"}');
const anys: any[] = JSON.parse('["q", 1]');
const cfg: { k: string; n: number } = JSON.parse('{"k":"c","n":2}');

function read() {
  console.log(num + 1, str.length, p.x + p.y);
  console.log(xs.length + xs[2], ps[0].x + ps[0].y);
  console.log(ks[0].k, ko.k, anys[0], anys.length, cfg.k + cfg.n);
}

read();
console.log(num, str, p.y, xs, ps.length);
