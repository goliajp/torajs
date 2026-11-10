// an init whose @@iterator is undefined or null is not a sequence:
// GetMethod answers undefined and the object converts as a record.
// an enumerable own @@iterator is then a symbol key of the record,
// which has no string conversion; one that is not callable throws
const show = (tag: string, init: any) => {
  try {
    const p = new URLSearchParams(init);
    console.log(tag, p.toString(), p.size);
  } catch (e) {
    console.log(tag, "threw", e instanceof TypeError);
  }
};
const a: any = { x: "1", y: "2" };
Object.defineProperty(a, Symbol.iterator, { value: undefined, enumerable: false });
show("a", a);
const b: any = Object.create({ [Symbol.iterator]: null });
b.k = "v";
show("b", b);
const c: any = Object.create({ [Symbol.iterator]: undefined });
c.m = "n";
c.o = "p";
show("c", c);
const d: any = { q: "r" };
d[Symbol.iterator] = undefined;
show("d", d);
show("e", { [Symbol.iterator]: 5 });
