// §13.5.3.1: typeof of a var read before its declaration is
// "undefined" (the var is bound to undefined on entry, §10.2.11), whatever
// properties the global object carries
(globalThis as any)["__undef_slot__string"] = 5;
(globalThis as any)["__undef_slot__number"] = "s";
function body(): string {
  const r = typeof z + " " + typeof n;
  var z: string = "zz";
  var n: number = 1;
  return r + " " + z + " " + n;
}
console.log(body());
