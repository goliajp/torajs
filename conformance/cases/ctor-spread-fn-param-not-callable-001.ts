// A spread of `any` values into a constructor that reads `arguments`
// and declares a function-typed parameter: a value that is not
// callable is a TypeError the caller can catch.
class P {
  constructor(f: (n: number) => number) {
    console.log(arguments.length, f(1));
  }
}
const vs: any[] = [5, true, "abcdefgh", { a: 1 }, 10n, 0.5];
for (const v of vs) {
  const xs: any[] = [v];
  try {
    new P(...xs);
    console.log("no throw");
  } catch (e) {
    console.log(e instanceof TypeError);
  }
}
new P(...([(n: number) => n * 2] as any[]));
