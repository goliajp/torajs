// crypto.getRandomValues refuses anything but an integer typed array.
// Web Crypto raises a DOMException; only the fact that the call threw
// is printed.
function threw(f: () => void): boolean {
  try {
    f();
    return false;
  } catch (e) {
    return true;
  }
}
const any = (v: any): any => crypto.getRandomValues(v);
console.log(threw(() => any(new Float16Array(4))));
console.log(threw(() => any(new DataView(new ArrayBuffer(8)))));
console.log(threw(() => any([1, 2, 3])));
console.log(threw(() => any(null)));
console.log(threw(() => any(42)));
console.log(threw(() => any(new ArrayBuffer(8))));
console.log(threw(() => any(new Uint8Array(4))));

// a plain array at its own static type is refused the same way
const xs: number[] = [1, 2, 3];
console.log(threw(() => crypto.getRandomValues(xs)));
console.log(xs.join(","));
