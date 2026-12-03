// §13.5.3.1: typeof of a top-level var read before its declaration is
// "undefined" (§16.1.7 binds it to undefined before the script runs),
// whatever other properties the global object carries
(globalThis as any)["__undef_slot__string"] = 5;
(globalThis as any)["__undef_slot__number"] = "s";
console.log(typeof z, typeof n);
var z: string = "zz";
var n: number = 1;
console.log(typeof z, typeof n, z, n);
