// `void e` is undefined whatever the enclosing scope binds under the
// name `undefined` (ES §13.5.2): a parameter, a local, a catch parameter,
// and a closure over one of them.
function byParam(undefined: any): any {
  return void 0;
}
function byLocal(): any {
  let undefined: any = 7;
  return [void 0, typeof void 0, void 0 === undefined];
}
function effect(undefined: any, log: any[]): any {
  return void log.push("ran");
}
function inClosure(undefined: any): any {
  return () => void 0;
}
function byCatch(): any {
  try {
    throw 9;
  } catch (undefined) {
    return [void 0, undefined];
  }
}
function compare(undefined: any, x: any): any {
  return [x === void 0, x == void 0, x !== void 0];
}
const log: any[] = [];
console.log("param", byParam(5));
console.log("local", JSON.stringify(byLocal()), String(byLocal()[0]));
console.log("effect", effect(5, log), log.length);
console.log("closure", inClosure(5)());
console.log("catch", String(byCatch()[0]), byCatch()[1]);
console.log("compare", JSON.stringify(compare(5, 5)), JSON.stringify(compare(5, undefined)));
