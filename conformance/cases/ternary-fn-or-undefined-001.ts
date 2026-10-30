// a function joined with undefined is the function or undefined
type F = (n: number) => number;
function g(n: number): number { return n * 2; }
function id<T>(x: T): T { return x; }
function mk(k: number): F { return (n: number) => n + k; }
const fd = (b: boolean): F | undefined => b ? g : undefined;
function fz(b: boolean): F | undefined { return b ? undefined : g; }
function run(b: boolean, k: number) {
  const c = mk(k);
  const x = b ? c : undefined;
  const y = b ? undefined : c;
  console.log(x?.(1), y?.(1), x === undefined, y === undefined, typeof x, typeof y);
  const z = b ? g : undefined;
  console.log(z?.(3), z === undefined, z == null, typeof z, String(z === undefined));
  const w = id(b ? g : undefined);
  console.log(w?.(4), w === undefined);
  const arr = [b ? c : undefined, b ? g : undefined];
  console.log(arr.length, arr[0]?.(2), arr[1]?.(2));
  const boxed: any = b ? c : undefined;
  console.log(boxed === undefined, typeof boxed);
  let acc = 0;
  for (let i = 0; i < 1000; i++) {
    const f = (i & 1) === 0 ? c : undefined;
    acc += f ? f(i) : 0;
  }
  console.log(acc);
  const o = { f: b ? g : undefined };
  console.log(o.f?.(5), o.f === undefined);
  const s = b ? g : undefined;
  console.log(typeof (s ?? "none"), `${s === undefined}`);
  console.log(fd(b)?.(6), fd(b) === undefined, fz(b)?.(7), fz(b) === undefined);
}
run(true, 10);
run(false, 20);
