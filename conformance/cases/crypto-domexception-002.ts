// crypto.getRandomValues: a view of more than 65536 bytes is a
// QuotaExceededError DOMException (W3C Web Crypto §10.1.1 step 2), and
// a value that is no ArrayBufferView fails the WebIDL conversion of the
// argument with a TypeError (WebIDL, ArrayBufferView conversion). bun fills the large view
// and answers a TypeMismatchError for the non-view, so the expected
// output is the specification's.
function report(f: () => void): void {
  try {
    f();
    console.log("no throw");
  } catch (e: any) {
    console.log(e.name, e.code, e instanceof DOMException, e instanceof Error);
  }
}
report(() => crypto.getRandomValues(new Uint8Array(65537)));
report(() => crypto.getRandomValues(new BigInt64Array(8193)));
report(() => crypto.getRandomValues(new Uint32Array(16384)));
const notAView: any = [1, 2, 3];
report(() => crypto.getRandomValues(notAView));
