// A `let` that a generator writes is one some assignment writes: the
// awaited type does not type the arrows handed to it, whatever the
// generator stores.

class A { run(cb: (n: number) => string): string { return cb(1); } }
function mkA(): Promise<A> { return Promise.resolve(new A()); }
async function main(): Promise<void> {
  let x = await mkA();
  function* g() {
    x = new A();
    yield 0;
  }
  console.log([...g()].length);
  console.log(x.run((v) => typeof v + ":" + v));
}
main();
