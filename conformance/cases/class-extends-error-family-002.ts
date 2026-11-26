const B: any = TypeError;
class E extends B {}
console.log("defined");
const e: any = new E("m");
console.log("constructed", e instanceof E, e instanceof TypeError, e.message, e.name);
