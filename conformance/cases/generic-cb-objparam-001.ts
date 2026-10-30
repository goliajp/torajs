// An unannotated arrow in an object literal argument whose declared
// field type is a function over the callee's type parameter: the field
// beside it that the type parameter types fixes the arrow's parameter.
function call<T>(o: { v: T; cb: (x: T) => void }): void {
  o.cb(o.v);
  o.cb(o.v);
}
call({
  v: 5,
  cb: (x) => {
    console.log(x + 1);
  },
});
const s: string = "hi";
call({
  v: s,
  cb: (x) => {
    console.log(x.length, x.toUpperCase());
  },
});
function make() {
  return 9;
}
call({
  v: make(),
  cb: (x) => {
    console.log("made", x);
  },
});
function mapOne<T, U>(o: { v: T; f: (x: T) => U }): U {
  return o.f(o.v);
}
const r = mapOne({
  v: 3,
  f: (x) => {
    return [x, x * 2];
  },
});
console.log(r.length, r[1]);
const t = mapOne({
  v: "ab",
  f: (x) => {
    return mapOne({
      v: x.length,
      f: (y) => {
        return x + y;
      },
    });
  },
});
console.log(t);
