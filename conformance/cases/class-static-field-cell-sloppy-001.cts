// A sloppy-mode script writing a class's static fields through the class
// object with values their typed slots cannot hold: the write is kept, not
// dropped (§10.1.9.2; sloppy only changes what a refused write does).

class N {
  static n = 1;
  static items: number[] = [1];
  static s = "a";
}
const z: any = N;
z.n = "str";
console.log(z.n, typeof z.n);
(N as any).items = [9, 8];
console.log((N as any).items.length, (N as any).items[0]);
z.s = 3;
console.log(z.s + 1);
