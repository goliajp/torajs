// the deferred namespace object: symbol keys, "then" and the prototype /
// extensibility operations do not evaluate the module; a string-keyed
// [[Get]] / [[HasProperty]] / [[GetOwnProperty]] / [[OwnPropertyKeys]] does
import { count } from "./count.ts";
import defer * as d1 from "./dep.ts";
import defer * as d2 from "./dep.ts";
import { again } from "./other.ts";

const runs = (): number => count.n;

console.log(typeof d1, d1 === d2, d1 === again(), runs());
console.log(Object.prototype.toString.call(d1), runs());
console.log(Reflect.getPrototypeOf(d1), Reflect.isExtensible(d1), runs());
console.log(Reflect.setPrototypeOf(d1, null), Reflect.setPrototypeOf(d1, {}), runs());
console.log((d1 as any)[Symbol.iterator], "then" in d1, (d1 as any).then, runs());
console.log(Reflect.set(d1, "a", 5), runs());
const tag: any = Reflect.getOwnPropertyDescriptor(d1, Symbol.toStringTag);
console.log(tag.value, tag.writable, tag.enumerable, tag.configurable, runs());
console.log("a" in d1, runs());
console.log(Reflect.ownKeys(d1).length, Object.keys(d1).join(","), runs());
const desc: any = Reflect.getOwnPropertyDescriptor(d1, "a");
console.log(desc.value, desc.writable, desc.enumerable, desc.configurable);
console.log(Reflect.getOwnPropertyDescriptor(d1, "missing"), d1.b, runs());
console.log(Reflect.deleteProperty(d1, "a"), Reflect.deleteProperty(d1, "missing"));
