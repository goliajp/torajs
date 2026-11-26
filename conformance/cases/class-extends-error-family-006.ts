const B: any = Error;
class E extends B { x = 1; }
const e: any = new E("m");
console.log(e instanceof E, e.x, e.message, (Error as any).isError(e), Object.prototype.toString.call(e), String(e), Object.keys(e).join(","));
