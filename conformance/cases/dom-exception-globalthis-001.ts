// DOMException is a property of the global object: a parameter of the
// same name does not hide it from a read through globalThis, and the
// `in` operator and a computed read see it too.
function viaParam(DOMException: any): boolean {
  return globalThis.DOMException !== DOMException;
}
console.log(viaParam(1));
function readGlobal(DOMException: any): string {
  const C: any = globalThis.DOMException;
  return new C("m", "AbortError").code + " " + typeof C;
}
console.log(readGlobal(0));
console.log("DOMException" in globalThis);
console.log(typeof globalThis["DOMException"]);
const key: string = "DOMException";
const viaKey: any = (globalThis as any)[key];
console.log(new viaKey("x", "TimeoutError").name);
