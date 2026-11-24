// A readable stream class read off globalThis through a cast is defined.
const R = (globalThis as any).ReadableStream;
console.log(typeof R, R.name, typeof R.prototype.getReader);
