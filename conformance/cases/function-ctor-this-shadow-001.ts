// A sloppy dynamic function binds `this` from the global scope's
// `Object` and global object (§10.2.1.2), whatever its own parameters
// and declarations call `Object` or `globalThis`.
const o: any = { k: 1 };
const r1: any = Function("Object", "return this").call(o, 5);
console.log(r1 === o, r1.k);
const r2: any = Function("var Object; return this").call(o);
console.log(r2 === o);
const r3: any = Function("var globalThis = 0; return this")();
console.log(r3 === globalThis, typeof r3);
const r4: any = Function("Object", "return typeof this").call(5, 1);
console.log(r4);
const r5: any = Function("globalThis", "return this === undefined").call(undefined, 7);
console.log(r5);
console.log("done");
