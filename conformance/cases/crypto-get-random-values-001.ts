// crypto.getRandomValues fills an integer typed array in place and
// answers the same object; random bytes are never printed, only facts
// about them.
const u8 = new Uint8Array(16);
const r = crypto.getRandomValues(u8);
console.log(r === u8);
console.log(r.length);
const a = Array.from(crypto.getRandomValues(new Uint8Array(32)));
const b = Array.from(crypto.getRandomValues(new Uint8Array(32)));
console.log(a.join(",") === b.join(","));

const u32 = new Uint32Array(8);
console.log(crypto.getRandomValues(u32) === u32);
console.log(u32.some((x: number) => x !== 0));

const big = new BigUint64Array(4);
console.log(crypto.getRandomValues(big) === big);
console.log(big.some((x: bigint) => x !== 0n));

const i16 = new Int16Array(4);
console.log(crypto.getRandomValues(i16).length);

// the most a single call may fill: 65536 bytes
const full = new Uint8Array(65536);
crypto.getRandomValues(full);
console.log(full.some((x: number) => x !== 0));
// the fill reaches the last 256-byte chunk, not only the first
console.log(full.subarray(65280).some((x: number) => x !== 0));
console.log(full.subarray(32768, 33024).some((x: number) => x !== 0));

// a view fills only its own window of the buffer
const buf = new ArrayBuffer(8);
const head = new Uint8Array(buf, 0, 4);
const tail = new Uint8Array(buf, 4, 4);
crypto.getRandomValues(tail);
console.log(head.every((x: number) => x === 0));
console.log(tail.some((x: number) => x !== 0));
