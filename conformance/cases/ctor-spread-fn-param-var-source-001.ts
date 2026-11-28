// A spread of a typed array variable into a function-typed parameter
// whose declared return type is wider than the element's.
class P {
  constructor(f: (n: number) => number | string) {
    const r = f(4);
    console.log(arguments.length, typeof r, r);
  }
}
const fs: ((n: number) => number)[] = [(n: number) => n * 10];
new P(...fs);
