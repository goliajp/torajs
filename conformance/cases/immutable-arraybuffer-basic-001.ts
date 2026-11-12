// Immutable ArrayBuffer (TC39 proposal-immutable-arraybuffer): the
// `immutable` getter, transferToImmutable / sliceToImmutable, and the
// buffer operations that refuse an immutable receiver, with the order
// in which each one reads its arguments. bun does not implement the
// proposal; this file's .expected follows the proposal text.

function err(f: () => unknown): string {
  try {
    f();
    return "no throw";
  } catch (e) {
    return (e as Error).name;
  }
}

const src = new ArrayBuffer(4);
new Uint8Array(src).set([1, 2, 3, 4]);
console.log(src.immutable, src.detached);

// transferToImmutable keeps the bytes and detaches the source
const iab = src.transferToImmutable();
console.log(iab.immutable, iab.resizable, iab.byteLength, iab.maxByteLength);
console.log(src.detached, src.byteLength, Array.from(new Uint8Array(iab)).join(","));

// a new length truncates or zero-fills, as transfer does
const longer = new Uint8Array([9, 8]).buffer.transferToImmutable(4);
console.log(longer.byteLength, Array.from(new Uint8Array(longer)).join(","));
const shorter = new Uint8Array([9, 8, 7]).buffer.transferToImmutable(1);
console.log(shorter.byteLength, Array.from(new Uint8Array(shorter)).join(","));

// a resizable source gives a fixed-length immutable buffer
const rab = new ArrayBuffer(2, { maxByteLength: 8 });
const fromRab = rab.transferToImmutable();
console.log(fromRab.resizable, fromRab.byteLength, fromRab.maxByteLength, rab.detached);

// sliceToImmutable copies a range and leaves the source alone
const base = new Uint8Array([10, 20, 30, 40, 50]).buffer;
const part = base.sliceToImmutable(1, -1);
console.log(part.immutable, part.byteLength, Array.from(new Uint8Array(part)).join(","));
console.log(base.detached, base.immutable, base.sliceToImmutable().byteLength);
console.log(iab.sliceToImmutable(2).immutable, base.slice(0, 2).immutable);
// an immutable buffer's own slice is an ordinary mutable buffer
const copy = iab.slice(1, 3);
console.log(copy.immutable, Array.from(new Uint8Array(copy)).join(","));

// transfer / transferToFixedLength / transferToImmutable read their
// length first, then refuse; resize refuses before it reads
const calls: string[] = [];
const len = {
  valueOf() {
    calls.push("valueOf");
    return 1;
  },
};
console.log(err(() => iab.transfer()), err(() => iab.transfer(len as unknown as number)));
console.log(err(() => iab.transferToFixedLength(len as unknown as number)));
console.log(err(() => iab.transferToImmutable(len as unknown as number)));
console.log(calls.length);
calls.length = 0;
console.log(err(() => iab.resize(len as unknown as number)), calls.length);
console.log(iab.immutable, iab.byteLength, Array.from(new Uint8Array(iab)).join(","));

// a detached source is refused by both, after their arguments run
console.log(err(() => src.transferToImmutable()), err(() => src.sliceToImmutable()));
const shrink = new ArrayBuffer(4, { maxByteLength: 4 });
const end = {
  valueOf() {
    shrink.resize(1);
    return 3;
  },
};
console.log(err(() => shrink.sliceToImmutable(0, end as unknown as number)));

// slice refuses a species constructor that answers an immutable buffer
const plain: any = new ArrayBuffer(8);
const species: any = {};
species[Symbol.species] = function (n: number) {
  calls.push("species " + n);
  return new ArrayBuffer(n).transferToImmutable();
};
plain.constructor = species;
calls.length = 0;
console.log(err(() => plain.slice(2, 5)), calls.join(","));

// the getter's receiver check and the property shape
const desc = Object.getOwnPropertyDescriptor(ArrayBuffer.prototype, "immutable")!;
console.log(typeof desc.get, desc.set, desc.enumerable, desc.configurable, desc.get!.name);
console.log(err(() => desc.get!.call({})), err(() => desc.get!.call(new DataView(base))));
console.log(ArrayBuffer.prototype.transferToImmutable.length, ArrayBuffer.prototype.sliceToImmutable.length);
console.log(ArrayBuffer.prototype.transferToImmutable.name, ArrayBuffer.prototype.sliceToImmutable.name);
