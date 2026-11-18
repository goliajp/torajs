// `string[]` and nested array fields take an `any` array written by
// name the same way, when the object's fields are also read by name.

type H = { n: number; ss: string[]; nn: number[][] };
const src: any = { ss: [1, 2, 3], nn: ["x", ["y"]], n: 2.5 };
const arr: any[] = [src.ss, src.nn, src.n];
const o: { h: H } = { h: { n: 1, ss: ["a"], nn: [[1]] } };
o.h.n = arr[2];
o.h.ss = arr[0];
o.h.nn = arr[1];
try {
  console.log("SS", o.h.ss.length + "|" + o.h.ss[0] + "|" + typeof o.h.ss[0]);
} catch (e) {
  console.log("SS THROW", (e as any).name);
}
try {
  console.log("NN", o.h.nn.length + "|" + o.h.nn[0] + "|" + typeof o.h.nn[0]);
} catch (e) {
  console.log("NN THROW", (e as any).name);
}
try {
  const c = { ...o.h };
  console.log("S", c.n + "|" + c.ss.join(",") + "|" + JSON.stringify(c.nn));
} catch (e) {
  console.log("S THROW", (e as any).name);
}
