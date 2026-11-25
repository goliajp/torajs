// A `var` declared again in the same function holds the later value
// once that declaration runs, so the first one's awaited type does not
// type the arrows handed to it.

class A { run(cb: (n: number) => string): string { return cb(1); } }
class B { run(cb: (s: string) => string): string { return cb("b"); } }
function mkA(): Promise<A> { return Promise.resolve(new A()); }
async function mkB(): Promise<any> { return new B(); }
async function main(): Promise<void> {
  var x = await mkA();
  console.log(x.run((v) => typeof v + ":" + v));
  var x = await mkB();
  console.log(x.run((v) => typeof v + ":" + v));
}
main();
