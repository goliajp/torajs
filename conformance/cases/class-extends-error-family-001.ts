const B: any = Error;
class E extends B {}
console.log("defined");
const e: any = new E("m");
console.log("constructed", e instanceof E, e instanceof Error, e.message);
