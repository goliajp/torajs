// A spread into a constructor that reads `arguments`: each function
// value runs by its own signature, whatever its return type.
class P {
  constructor(f: (n: number) => number | string) {
    const r = f(4);
    console.log(arguments.length, typeof r, r);
  }
}
new P(...([(n: number) => n * 10] as [(n: number) => number | string]));
new P(...([(n: number) => "s" + n] as [(n: number) => number | string]));
new P(...([(n: number) => n / 8] as [(n: number) => number | string]));
