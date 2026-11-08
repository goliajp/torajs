// a util.types check borrows a built-in accessor on its first call and
// answers the same on every later one; the registry symbols util
// carries are the registry's own
import { isUint8Array, isArrayBuffer, isSharedArrayBuffer, isDataView, isTypedArray } from "node:util/types";
import { inspect, promisify } from "node:util";

const u8 = new Uint8Array(4);
const buf = new ArrayBuffer(8);
const view = new DataView(buf);
console.log(isUint8Array(u8), isUint8Array(u8), isUint8Array(buf));
console.log(isTypedArray(u8), isTypedArray(view), isTypedArray([1]));
console.log(isArrayBuffer(buf), isArrayBuffer(u8), isArrayBuffer(buf));
console.log(isSharedArrayBuffer(buf), isSharedArrayBuffer({}));
console.log(isDataView(view), isDataView(u8));
console.log(inspect.custom === Symbol.for("nodejs.util.inspect.custom"));
console.log(promisify.custom === Symbol.for("nodejs.util.promisify.custom"));
console.log(Symbol.keyFor(inspect.custom));
