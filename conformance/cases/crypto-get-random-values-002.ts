// crypto.getRandomValues refuses a float view. Web Crypto raises a
// DOMException; only the fact that the call threw is printed. A view of
// exactly 65536 bytes is within the quota.
function threw(f: () => void): boolean {
  try {
    f();
    return false;
  } catch (e) {
    return true;
  }
}
console.log(threw(() => crypto.getRandomValues(new Float32Array(4))));
console.log(threw(() => crypto.getRandomValues(new Float64Array(4))));
const most = new Uint32Array(16384);
console.log(threw(() => crypto.getRandomValues(most)));
// filled to its last element
console.log(most.subarray(16320).some((x: number) => x !== 0));

// a rejection reaches the caller's own catch
try {
  crypto.getRandomValues(new Float32Array(2));
  console.log("no throw");
} catch (e) {
  console.log("caught");
}
console.log("after");
