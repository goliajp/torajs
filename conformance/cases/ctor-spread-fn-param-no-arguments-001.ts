// A spread into a constructor that does not read `arguments`: each
// function value runs by its own signature.
class P {
  constructor(f: (n: number) => number | string) {
    const r = f(4);
    console.log(typeof r, r);
  }
}
new P(...([(n: number) => n * 10] as [(n: number) => number | string]));
new P(...([(n: number) => "s" + n] as [(n: number) => number | string]));
