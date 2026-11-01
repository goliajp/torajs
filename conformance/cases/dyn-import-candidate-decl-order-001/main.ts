// a module only import() reaches initializes its const when that
// import is evaluated, after the code that requested it
const p = import("./m.ts");
console.log("after-call");
p.then((m: any) => console.log(m.v));
