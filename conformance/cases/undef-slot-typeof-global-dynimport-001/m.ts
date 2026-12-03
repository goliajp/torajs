// §13.5.3.1: typeof of a var a module reads before its declaration is
// "undefined", in a module only import() loads, whatever other
// properties the global object carries
console.log("m", typeof z, typeof n);
export var z: string = "zz";
export var n: number = 1;
console.log("m", typeof z, typeof n, z, n);
