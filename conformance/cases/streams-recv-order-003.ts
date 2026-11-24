// pipeThrough in a program without the writable group: the receiver is still checked first
function noisy(label: string, key: string, value: any): any {
  const o: any = {};
  Object.defineProperty(o, key, {
    get(): any {
      console.log("read", label, key);
      return value;
    },
  });
  return o;
}

const rs = new ReadableStream();
try {
  Reflect.apply(ReadableStream.prototype.pipeThrough, {}, [noisy("foreign", "readable", rs)]);
  console.log("foreign returned");
} catch (e: any) {
  console.log("foreign sync", e instanceof TypeError);
}
