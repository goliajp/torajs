// A closure literal handed to a `=> void` position enters through an
// entry that releases its value; every way the value can still be read
// answers it: a `=> any` binding, a `=> unknown` parameter, a `=> any`
// return, a cast to a valued face, and a read through the void face.
function takesUnknown(g: () => unknown) {
  console.log(g());
}
function exits(f: () => void): () => any {
  const a: () => any = f;
  console.log(a());
  takesUnknown(f);
  return f;
}
console.log(exits(() => [1, 2])());

const f: () => void = () => [3, 4];
const g = f as () => number[];
console.log(g());
const k = f as () => unknown;
console.log(k());

// a void callback that throws
function run(cb: () => void) {
  try {
    cb();
  } catch (e) {
    console.log("caught", (e as Error).message);
  }
}
let n = 0;
run(() => {
  if (n === 0) throw new Error("boom");
  return [n];
});
n = 1;
run(() => {
  if (n === 0) throw new Error("boom");
  return [n];
});

// async and generator literals in a void position
function each(cb: (x: number) => void) {
  for (let i = 0; i < 3; i++) cb(i);
}
each(async (x) => [x]);
each(function* (x) {
  yield x;
});
each((x) => `s${x}`);
console.log("done");
