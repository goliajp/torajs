// a .json module: its default export is the parsed document, one
// object shared by every importer; `__proto__` is an own data property,
// numbers read as JSON.parse reads them, and an unpaired surrogate
// escape stays one code unit
import data from "./data.json";
import * as ns from "./data.json";
import { readCount, bump, same } from "./other";

console.log(data.name);
console.log(ns.default === data, same === data);
console.log(Object.keys(data).join(","));
console.log(Object.getPrototypeOf(data) === Object.prototype);
console.log(Object.prototype.hasOwnProperty.call(data, "__proto__"));
console.log(JSON.stringify(Object.getOwnPropertyDescriptor(data, "__proto__")));
console.log(Object.is(data.negZero, -0), 1 / data.negZero, data.neg[0], data.neg[1]);
console.log(data.big, data.big === Infinity, data.small);
console.log(data.lone.length, data.lone.charCodeAt(0));
console.log(data.pair.length, data.pair.codePointAt(0));
console.log(JSON.stringify(data.escapes));
console.log(JSON.stringify(data.nested));
console.log(data.nested.length);
console.log(readCount());
data.count = 5;
console.log(readCount(), ns.default.count);
bump();
console.log(data.count);
