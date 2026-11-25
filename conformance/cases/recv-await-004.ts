// An awaited `Promise<any>`, or a promise whose settled type the
// declarations do not give, leaves the binding untyped: the runtime
// receiver picks the method.

class A { run(cb: (n: number) => string): string { return cb(1); } }
class B { run(cb: (s: string) => string): string { return cb("b"); } }
async function pick(k: any): Promise<any> { return k; }
async function main(): Promise<void> {
  const o = await pick(new B());
  console.log(o.run((v) => typeof v + ":" + v));
  const [p] = await Promise.all([pick(new A())]);
  console.log(p.run((v) => typeof v + ":" + v));
}
main();
