// Awaiting a non-promise gives the value itself; a field named `value`
// on it says nothing about the receiver's type.

class Inner { each(cb: (s: string) => string): string { return cb("in"); } }
class Box {
  value: Inner = new Inner();
  each(cb: (n: number) => string): string { return cb(5); }
}
async function main(): Promise<void> {
  const b: Box = new Box();
  console.log((await b).each((x) => typeof x + ":" + x));
}
main();
