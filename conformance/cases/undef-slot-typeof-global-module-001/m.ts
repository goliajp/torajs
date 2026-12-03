// §13.5.3.1: typeof of a var a module reads before its declaration is
// "undefined" (§16.2.1.6.4 binds it to undefined when the module is
// instantiated), whatever other properties the global object carries
export function peek(): string {
  return typeof z + " " + typeof n;
}
console.log("m head", typeof z, typeof n, peek());
export var z: string = "zz";
export var n: number = 1;
console.log("m tail", typeof z, typeof n, peek());
