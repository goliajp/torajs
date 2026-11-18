// An `any` array written by name into a `number[]` field of an object
// whose fields are also read by name (the spreads below) lands in the
// field's own slot: by-name reads, the spread copy, a method's
// `this.a` and identity all see the written array.

type H = { n: number; a: number[] };
const src: any = { a: ["a", "b"], s: "zz", n: 5.5 };
const arr: any[] = [src.a, src.s, src.n];
const o: { h: H } = { h: { n: 1, a: [1] } };
o.h.n = arr[2];
o.h.a = arr[0];
try {
  console.log("A", o.h.a.length + "|" + o.h.a[0] + "|" + typeof o.h.a[0]);
} catch (e) {
  console.log("A THROW", (e as any).name);
}
try {
  const c = { ...o.h };
  console.log("S", c.n + "|" + c.a.length + "|" + c.a[0]);
} catch (e) {
  console.log("S THROW", (e as any).name);
}

type M = { s: string; n: number; a: number[]; ma(): string };
const o2: { m: M } = {
  m: {
    s: "a",
    n: 1,
    a: [1],
    ma() {
      return this.a.length + "|" + this.a[0] + "|" + typeof this.a[0];
    },
  },
};
o2.m.s = arr[1];
o2.m.n = arr[2];
o2.m.a = arr[0];
try {
  console.log("M", o2.m.ma());
} catch (e) {
  console.log("M THROW", (e as any).name);
}
try {
  const c = { ...o2.m };
  console.log("MS", c.s + "|" + c.a.length + "|" + c.a[0]);
} catch (e) {
  console.log("MS THROW", (e as any).name);
}

// a typed array that passed through `any` keeps its identity
type Q = { s: string; n: number; a: number[] };
const o3: { q: Q } = { q: { s: "a", n: 1, a: [1] } };
o3.q.s = arr[1];
o3.q.n = arr[2];
const q: number[] = [3, 4];
const v: any = q;
o3.q.a = v;
try {
  console.log("Q", o3.q.a.length + "|" + o3.q.a[0] + "|" + typeof o3.q.a[0]);
} catch (e) {
  console.log("Q THROW", (e as any).name);
}
try {
  const c = { ...o3.q };
  console.log("QS", c.s + "|" + c.a.length + "|" + c.a[0]);
} catch (e) {
  console.log("QS THROW", (e as any).name);
}
console.log("ID", o3.q.a === q);

// a later typed write replaces the any one
type T = { s: string; n: number; a: number[] };
const o4: { t: T } = { t: { s: "a", n: 1, a: [1] } };
o4.t.s = arr[1];
o4.t.n = arr[2];
o4.t.a = arr[0];
o4.t.a = [5, 6];
try {
  console.log("T", o4.t.a.length + "|" + o4.t.a[0] + "|" + typeof o4.t.a[0]);
} catch (e) {
  console.log("T THROW", (e as any).name);
}
try {
  const c = { ...o4.t };
  console.log("TS", c.s + "|" + c.a.length + "|" + c.a[0]);
} catch (e) {
  console.log("TS THROW", (e as any).name);
}
