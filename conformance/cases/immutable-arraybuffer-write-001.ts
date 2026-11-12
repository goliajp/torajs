// Every way a program can write into an immutable ArrayBuffer is
// refused (TC39 proposal-immutable-arraybuffer): element [[Set]] and
// [[DefineOwnProperty]], the in-place %TypedArray% methods, species
// and from/of products, setFromBase64 / setFromHex, DataView set*, and
// the host writers crypto.getRandomValues and TextEncoder.encodeInto
// (no WebIDL clause yet; refused with TypeError). Reads, fresh copies
// and views stay available. bun does not implement the proposal; this
// file's .expected follows the proposal text.

function err(f: () => unknown): string {
  try {
    f();
    return "no throw";
  } catch (e) {
    return (e as Error).name;
  }
}

const iab = new Uint8Array([1, 2, 3, 4]).buffer.transferToImmutable();
const ta = new Uint8Array(iab);
const calls: string[] = [];
const v = {
  valueOf() {
    calls.push("v");
    return 9;
  },
};

// [[Set]] answers false before coercing; strict assignment throws
console.log(
  err(() => {
    ta[0] = 7;
  }),
  ta[0],
);
console.log(
  err(() => {
    (ta as any)["1"] = 7;
  }),
  ta[1],
);
console.log(
  err(() => {
    ta[9] = 7;
  }),
);
console.log(Reflect.set(ta, 0, v), calls.length, ta[0]);

// the element is a non-writable, non-configurable data property
const d = Object.getOwnPropertyDescriptor(ta, 0)!;
console.log(d.value, d.writable, d.enumerable, d.configurable);
console.log(Reflect.defineProperty(ta, 0, { value: 1 }), Reflect.defineProperty(ta, 0, { value: 2 }));
console.log(Reflect.defineProperty(ta, 0, { value: "1" }), Reflect.defineProperty(ta, 0, { writable: true }));
console.log(Reflect.defineProperty(ta, 0, { configurable: false, writable: false, enumerable: true }));
console.log(Reflect.defineProperty(ta, 9, { value: 1 }), err(() => Object.defineProperty(ta, 1, { value: 5 })));

// in-place methods refuse before reading their arguments
calls.length = 0;
console.log(err(() => ta.fill(v as any)), err(() => ta.copyWithin(0, 1)), err(() => ta.reverse()), err(() => ta.sort()));
console.log(err(() => ta.set([5], v as any)), calls.length);
console.log(err(() => ta.setFromHex("ff")), err(() => ta.setFromBase64("AA==")));
console.log(Array.from(ta).join(","));

// reads, fresh products and views keep working
console.log(ta.map((x) => x * 2).join(","), ta.filter((x) => x > 2).join(","), ta.slice(1).join(","));
console.log(ta.toSorted((a, b) => b - a).join(","), ta.toReversed().join(","), ta.with(0, 9).join(","));
console.log(ta.subarray(1, 3).buffer === iab, ta.subarray(1).join(","));

// a species product over an immutable buffer cannot be written into
const m: any = new Uint8Array(4);
const sp: any = {};
sp[Symbol.species] = function (n: number) {
  return new Uint8Array(new ArrayBuffer(n).transferToImmutable());
};
m.constructor = sp;
console.log(err(() => m.map((x: number) => x)), err(() => m.slice(0)), err(() => m.filter(() => true)));

// DataView set* refuses before ToIndex and before the value coerces
const dv = new DataView(iab);
calls.length = 0;
console.log(dv.getUint8(0), err(() => dv.setUint8(v as any, v as any)), err(() => dv.setFloat64(0, 1)), calls.length);
console.log(err(() => dv.setBigInt64(0, 1n)), dv.getUint32(0, true));

// freeze is accepted: every element already is what it asks for
console.log(Object.isFrozen(ta), err(() => Object.freeze(ta)), Object.isFrozen(ta));
console.log(err(() => Object.freeze(new Uint8Array(1))));

// host writers
console.log(err(() => crypto.getRandomValues(ta)), Array.from(ta).join(","));
console.log(err(() => new TextEncoder().encodeInto("hi", ta)), Array.from(ta).join(","));

// a mutable buffer is untouched by all of this
const w = new Uint8Array(2);
w[0] = 5;
console.log(w[0], Reflect.set(w, 1, 6), w[1], Object.getOwnPropertyDescriptor(w, 0)!.writable);
console.log(w.fill(3).join(","), new DataView(w.buffer).getUint8(1));
