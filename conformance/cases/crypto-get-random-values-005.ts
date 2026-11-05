// A view whose buffer was transferred away has no bytes:
// crypto.getRandomValues leaves it alone and answers the same view.
const buf = new ArrayBuffer(8);
const view = new Uint8Array(buf);
const moved = buf.transfer();
console.log(buf.detached);
console.log(view.length);
console.log(crypto.getRandomValues(view) === view);
console.log(view.length);
console.log(moved.byteLength);
