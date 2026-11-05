// crypto.getRandomValues fills every integer element type and answers
// the same view; random values are never printed, only facts about them.
const i8 = new Int8Array(64);
console.log(crypto.getRandomValues(i8) === i8);
console.log(i8.some((x: number) => x !== 0));

const clamped = new Uint8ClampedArray(64);
console.log(crypto.getRandomValues(clamped) === clamped);
console.log(clamped.some((x: number) => x !== 0));

const u16 = new Uint16Array(32);
console.log(crypto.getRandomValues(u16) === u16);
console.log(u16.some((x: number) => x !== 0));

const i32 = new Int32Array(16);
console.log(crypto.getRandomValues(i32) === i32);
console.log(i32.some((x: number) => x !== 0));
console.log(i32.some((x: number) => x < 0) || i32.some((x: number) => x > 0));

const b64 = new BigInt64Array(8);
console.log(crypto.getRandomValues(b64) === b64);
console.log(b64.some((x: bigint) => x !== 0n));
console.log(b64.length);
