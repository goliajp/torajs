// A parameter named `globalThis` is no global object.
function f(globalThis: any): string {
  return typeof (globalThis as any).Blob;
}
console.log(f({ Blob: 1 }), f({}));
