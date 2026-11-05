// crypto.getRandomValues refuses a view whose element type is not an
// integer one with a TypeMismatchError DOMException (W3C Web Crypto
// §10.1.1 step 1): a float typed array or a DataView.
function report(f: () => void): void {
  try {
    f();
    console.log("no throw");
  } catch (e: any) {
    console.log(e.name, e.code, e instanceof DOMException, e instanceof Error);
    console.log(e.message);
  }
}
report(() => crypto.getRandomValues(new Float32Array(4)));
report(() => crypto.getRandomValues(new Float64Array(4)));
report(() => crypto.getRandomValues(new Float16Array(4)));
const view: any = new DataView(new ArrayBuffer(8));
report(() => crypto.getRandomValues(view));
report(() => crypto.getRandomValues(new Uint8Array(65536)));

try {
  crypto.getRandomValues(new Float32Array(2));
} catch (e: any) {
  console.log(Object.prototype.toString.call(e));
  console.log(String(e));
}
