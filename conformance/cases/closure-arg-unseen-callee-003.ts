// A `=> void` slot handed a function argument of another face: the
// callee calls it in statement position, out of an array, through a
// field, or reads its answer.
function pk() {
  return (n: number, f: (x: number) => void) => {
    f(n);
  };
}
pk()(1, (x) => console.log(x + 1));

function pk2() {
  return (n: number, f: (x: number) => void) => {
    f(n);
    return n * 10;
  };
}
console.log(pk2()(2, (x) => console.log(x + 1)));

function pk3() {
  return (n: number, f: (x: number) => void) => {
    const a = [f];
    a[0](n);
  };
}
pk3()(3, (x) => console.log(x + 1));

class K {
  g: (n: number, f: (x: number) => void) => void;
  constructor() {
    this.g = (n, f) => {
      f(n);
    };
  }
}
new K().g(4, (x) => console.log(x + 1));

pk()(5, (x: any) => console.log(x * 3, typeof x));

function pk4() {
  return (n: number, f: (x: number) => void) => f(n);
}
pk4()(6, (x) => console.log(x + 1));

const op = pk();
op(7, (x) => console.log(x + 1, typeof x));
