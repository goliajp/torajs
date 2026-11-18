// A function member that the program also stores a value of any kind
// into holds any value, and an object literal written under the declared
// type still builds in that type's layout when it gives the member a
// closure: every other member is brought into its declared slot (a
// `number` member stored a value of any kind elsewhere reads the number
// the literal wrote), and the closure is called back through the slot.
type H = { g: () => number; n: number };
const src: any = { g: () => 7, n: 5.5 };
const arr: any[] = [src.g, src.n];

const h: H = { g: () => 1, n: 1 };
console.log("init", h.n, h.g(), typeof h.g);
h.g = arr[0];
h.n = arr[1];
console.log("stored", h.n, h.g(), h.n * 2);

const k: H = { g: () => 2, n: 3 };
console.log("second", k.n + 1, k.g());

function make(): H {
  return { g: () => 4, n: 6 };
}
const m = make();
console.log("returned", m.n, m.g());

type W = { f: { x: number }; g: () => number; s: string; n: number };
const raw: any = { x: 9 };
const w: W = { f: { x: 1 }, g: () => 5, s: "a", n: 2 };
w.g = raw.g === undefined ? () => 8 : raw.g;
w.n = JSON.parse("2.5");
console.log("wide", w.f.x, w.g(), w.s, w.n);
