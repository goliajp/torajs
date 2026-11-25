// A `let` that is assigned again may hold another class's instance by
// the time its method runs, so the awaited type does not type the
// arrows handed to it.

class A { run(cb: (n: number) => string): string { return cb(1); } }
class B { run(cb: (s: string) => string): string { return cb("b"); } }
function mkA(): Promise<A> { return Promise.resolve(new A()); }
async function main(): Promise<void> {
  const other: any = new B();
  let x = await mkA();
  console.log(x.run((v) => typeof v + ":" + v));
  x = other;
  console.log(x.run((v) => typeof v + ":" + v));
}
main();
