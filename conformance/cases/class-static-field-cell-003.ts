// A class's static field reached through its class object, written through
// the any lane with a value its typed slot cannot hold: the writable data
// property takes it (§10.1.9.2), by assignment and by defineProperty.

class N {
  static n = 1;
  static items: number[] = [1, 2];
  static s = "a";
  static m: Map<string, number> = new Map();
  static f = 1.5;
}
const z: any = N;
z.n = "str";
console.log(z.n, typeof z.n, Object.getOwnPropertyDescriptor(N, "n")!.value);
z.n = 5;
console.log(z.n);
(N as any).items = [9];
console.log((N as any).items.length, (N as any).items[0]);
z.s = 42;
console.log(z.s);
z.m = { k: 1 };
console.log(z.m.k);
z.f = true;
console.log(z.f);
Object.defineProperty(N, "s", { value: [1, 2, 3] });
console.log(z.s.length, Object.getOwnPropertyDescriptor(N, "s")!.writable);

// a class object handed to defineProperty as the descriptor: its static
// fields are read for their values (§6.2.6.5 ToPropertyDescriptor)
class Desc {
  static value = 7;
  static writable = false;
  static enumerable = true;
}
const o: any = {};
Object.defineProperty(o, "p", Desc);
const d = Object.getOwnPropertyDescriptor(o, "p")!;
console.log(o.p, d.writable, d.enumerable, d.configurable);
Desc.value = 8;
console.log(o.p, (Desc as any).value);
